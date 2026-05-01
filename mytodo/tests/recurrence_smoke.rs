//! 반복 일정 다음 마감일 계산 단위/통합 테스트 (TASK-047).

use chrono::{Duration, NaiveDate};

use mytodo::db::{self, todo_repo};
use mytodo::models::{Recurrence, Status, TodoFormData};
use mytodo::services::recurrence;

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid ymd")
}

fn fresh_conn() -> rusqlite::Connection {
    let mut conn = rusqlite::Connection::open_in_memory().expect("open in-memory");
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::run(&mut conn).expect("migrations");
    conn
}

#[test]
fn none_returns_none() {
    assert_eq!(recurrence::next(ymd(2026, 4, 30), Recurrence::None), None);
}

#[test]
fn daily_advances_one_day() {
    assert_eq!(
        recurrence::next(ymd(2026, 4, 30), Recurrence::Daily).unwrap(),
        ymd(2026, 5, 1)
    );
}

#[test]
fn daily_year_rollover() {
    assert_eq!(
        recurrence::next(ymd(2026, 12, 31), Recurrence::Daily).unwrap(),
        ymd(2027, 1, 1)
    );
}

#[test]
fn weekly_advances_seven_days() {
    assert_eq!(
        recurrence::next(ymd(2026, 4, 28), Recurrence::Weekly).unwrap(),
        ymd(2026, 5, 5)
    );
}

#[test]
fn weekly_month_rollover() {
    // 4월 30 + 7 = 5월 7
    assert_eq!(
        recurrence::next(ymd(2026, 4, 30), Recurrence::Weekly).unwrap(),
        ymd(2026, 5, 7)
    );
}

#[test]
fn monthly_simple_case() {
    assert_eq!(
        recurrence::next(ymd(2026, 4, 15), Recurrence::Monthly).unwrap(),
        ymd(2026, 5, 15)
    );
}

#[test]
fn monthly_jan31_to_feb_non_leap() {
    // 2025 는 평년 → Jan 31 → Feb 28
    assert_eq!(
        recurrence::next(ymd(2025, 1, 31), Recurrence::Monthly).unwrap(),
        ymd(2025, 2, 28)
    );
}

#[test]
fn monthly_jan31_to_feb_leap() {
    // 2024 는 윤년 → Jan 31 → Feb 29
    assert_eq!(
        recurrence::next(ymd(2024, 1, 31), Recurrence::Monthly).unwrap(),
        ymd(2024, 2, 29)
    );
}

#[test]
fn monthly_mar31_to_apr30() {
    assert_eq!(
        recurrence::next(ymd(2026, 3, 31), Recurrence::Monthly).unwrap(),
        ymd(2026, 4, 30)
    );
}

#[test]
fn monthly_dec_to_jan_year_rollover() {
    assert_eq!(
        recurrence::next(ymd(2026, 12, 15), Recurrence::Monthly).unwrap(),
        ymd(2027, 1, 15)
    );
}

#[test]
fn monthly_dec31_to_jan31() {
    assert_eq!(
        recurrence::next(ymd(2026, 12, 31), Recurrence::Monthly).unwrap(),
        ymd(2027, 1, 31)
    );
}

/// 통합 시나리오: weekly 반복 todo 를 done 으로 토글하면 같은 트랜잭션 안에
/// `due_date += 7` 인 새 todo 가 pending 으로 INSERT 된다.
#[test]
fn weekly_toggle_creates_next_instance() {
    let mut conn = fresh_conn();
    let due = ymd(2026, 4, 28);
    let created = todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "주간 보고".to_string(),
            recurrence: Recurrence::Weekly,
            due_date: Some(due),
            ..Default::default()
        },
    )
    .unwrap();

    // 토글 → done.
    let toggled = todo_repo::toggle_todo(&mut conn, &created.id).unwrap();
    assert_eq!(toggled.status, Status::Done);

    // 두 개여야 한다: 원본(done) + 새 인스턴스(pending, due+7).
    let list = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(list.len(), 2, "원본 + 다음 주간 인스턴스 = 2");

    let original = list.iter().find(|t| t.id == created.id).unwrap();
    assert_eq!(original.status, Status::Done);

    let next_instance = list.iter().find(|t| t.id != created.id).unwrap();
    assert_eq!(next_instance.status, Status::Pending);
    assert_eq!(next_instance.recurrence, Recurrence::Weekly);
    assert_eq!(next_instance.due_date, Some(due + Duration::days(7)));
    assert_eq!(next_instance.title, "주간 보고");
}

/// 반복이 None 이거나 due_date 가 없으면 새 인스턴스를 만들지 않는다.
#[test]
fn no_recurrence_no_clone() {
    let mut conn = fresh_conn();
    let created = todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "한 번 뿐".to_string(),
            recurrence: Recurrence::None,
            due_date: Some(ymd(2026, 4, 30)),
            ..Default::default()
        },
    )
    .unwrap();
    todo_repo::toggle_todo(&mut conn, &created.id).unwrap();
    assert_eq!(todo_repo::list_todos(&conn).unwrap().len(), 1);
}

#[test]
fn recurring_without_due_date_no_clone() {
    let mut conn = fresh_conn();
    let created = todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "마감 없음".to_string(),
            recurrence: Recurrence::Daily,
            due_date: None,
            ..Default::default()
        },
    )
    .unwrap();
    todo_repo::toggle_todo(&mut conn, &created.id).unwrap();
    assert_eq!(todo_repo::list_todos(&conn).unwrap().len(), 1);
}
