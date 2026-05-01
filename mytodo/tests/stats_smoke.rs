//! `db::stats_repo::compute_stats` 시나리오 테스트 (TASK-049).

use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use rusqlite::{params, Connection};

use mytodo::db::{self, stats_repo, todo_repo};
use mytodo::models::TodoFormData;

fn fresh_conn() -> Connection {
    let mut conn = Connection::open_in_memory().expect("open in-memory");
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::run(&mut conn).expect("migrations");
    conn
}

#[test]
fn empty_db_returns_zeros() {
    let conn = fresh_conn();
    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.total, 0);
    assert_eq!(s.done, 0);
    assert_eq!(s.today_total, 0);
    assert_eq!(s.today_done, 0);
    assert_eq!(s.streak, 0);
    assert!(s.by_category.is_empty());
}

#[test]
fn three_done_today_two_pending_today() {
    let mut conn = fresh_conn();
    let today: NaiveDate = Local::now().date_naive();

    // 3 done today + 2 pending today.
    for i in 0..5 {
        let t = todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("오늘 #{i}"),
                due_date: Some(today),
                ..Default::default()
            },
        )
        .unwrap();
        if i < 3 {
            todo_repo::toggle_todo(&mut conn, &t.id).unwrap();
        }
    }

    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.total, 5);
    assert_eq!(s.done, 3);
    assert_eq!(s.today_total, 5);
    assert_eq!(s.today_done, 3);
    // streak 는 오늘 done 이 있으므로 1.
    assert_eq!(s.streak, 1);
}

/// 직전 7일 모두 done 이면 streak = 7.
/// `done_at` 을 직접 SQL 로 세팅해 시간 의존성을 제거한다.
#[test]
fn full_seven_day_streak() {
    let mut conn = fresh_conn();
    let today = Local::now().date_naive();

    for i in 0..7 {
        let day = today - chrono::Duration::days(i);
        let t = todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("D-{i}"),
                due_date: Some(day),
                ..Default::default()
            },
        )
        .unwrap();
        // 해당 날짜 정오에 done 처리.
        let local_noon = Local
            .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
            .single()
            .expect("valid local datetime");
        let utc: DateTime<Utc> = local_noon.with_timezone(&Utc);
        conn.execute(
            "UPDATE todos SET status = 'done', done_at = ?2 WHERE id = ?1",
            params![t.id, utc],
        )
        .unwrap();
    }

    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.streak, 7, "오늘 포함 7일 연속이면 streak=7");
}

#[test]
fn gap_breaks_streak() {
    let mut conn = fresh_conn();
    let today = Local::now().date_naive();
    // 오늘, 어제, [그제 빠짐], 4일 전 → streak 는 2.
    for offset in [0i64, 1, 3] {
        let day = today - chrono::Duration::days(offset);
        let t = todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("D-{offset}"),
                due_date: Some(day),
                ..Default::default()
            },
        )
        .unwrap();
        let local_noon = Local
            .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
            .single()
            .expect("valid local datetime");
        let utc: DateTime<Utc> = local_noon.with_timezone(&Utc);
        conn.execute(
            "UPDATE todos SET status = 'done', done_at = ?2 WHERE id = ?1",
            params![t.id, utc],
        )
        .unwrap();
    }

    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.streak, 2, "오늘+어제 = 2 일, 그 이후 끊김");
}

#[test]
fn streak_starts_yesterday_if_today_empty() {
    let mut conn = fresh_conn();
    let today = Local::now().date_naive();
    // 어제, 그제만 done.
    for offset in [1i64, 2] {
        let day = today - chrono::Duration::days(offset);
        let t = todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("D-{offset}"),
                ..Default::default()
            },
        )
        .unwrap();
        let local_noon = Local
            .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
            .single()
            .expect("valid local datetime");
        let utc: DateTime<Utc> = local_noon.with_timezone(&Utc);
        conn.execute(
            "UPDATE todos SET status = 'done', done_at = ?2 WHERE id = ?1",
            params![t.id, utc],
        )
        .unwrap();
    }
    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.streak, 2, "오늘 비어 있어도 어제부터 2일 연속");
}

#[test]
fn by_category_groups_correctly() {
    let mut conn = fresh_conn();
    let cat = db::category_repo::create_category(&conn, "업무", "#6366f1").unwrap();
    let mut ids = Vec::new();
    for i in 0..3 {
        let t = todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("업무 #{i}"),
                category_id: Some(cat.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        ids.push(t.id);
    }
    // 미분류 1건.
    todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "미분류".to_string(),
            ..Default::default()
        },
    )
    .unwrap();
    // 첫 두 개 done.
    todo_repo::toggle_todo(&mut conn, &ids[0]).unwrap();
    todo_repo::toggle_todo(&mut conn, &ids[1]).unwrap();

    let s = stats_repo::compute_stats(&conn).unwrap();
    assert_eq!(s.total, 4);
    assert_eq!(s.done, 2);
    // by_category 는 미분류 제외.
    assert_eq!(s.by_category.len(), 1);
    let stat = &s.by_category[0];
    assert_eq!(stat.category_id, cat.id);
    assert_eq!(stat.total, 3);
    assert_eq!(stat.done, 2);
}
