//! 데이터 레포지토리 통합 스모크 테스트 (TASK-006/011..020).
//!
//! `Connection::open_in_memory()` + `db::migrations::run` 으로 격리된 SQLite
//! 인스턴스를 만들어 todo / category / subtask 라이프사이클을 검증한다.

use mytodo::db::{self, category_repo, subtask_repo, todo_repo, DbError};
use mytodo::models::{Priority, Recurrence, Status, TodoFormData};

fn fresh_conn() -> rusqlite::Connection {
    let mut conn = rusqlite::Connection::open_in_memory().expect("open in-memory");
    // 인메모리에서도 FK 제약 동작하도록 PRAGMA 적용.
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::run(&mut conn).expect("migrations");
    conn
}

fn form(title: &str) -> TodoFormData {
    TodoFormData {
        title: title.to_string(),
        ..Default::default()
    }
}

#[test]
fn empty_db_returns_empty_list() {
    let conn = fresh_conn();
    let list = todo_repo::list_todos(&conn).unwrap();
    assert!(list.is_empty());
    let cats = category_repo::list_categories(&conn).unwrap();
    assert!(cats.is_empty());
}

#[test]
fn create_then_list_returns_todo() {
    let mut conn = fresh_conn();
    let created = todo_repo::create_todo(&mut conn, &form("테스트 항목")).unwrap();
    let list = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, created.id);
    assert_eq!(list[0].title, "테스트 항목");
    assert_eq!(list[0].status, Status::Pending);
    assert_eq!(list[0].priority, Priority::None);
    assert_eq!(list[0].recurrence, Recurrence::None);
}

#[test]
fn create_with_blank_title_rejected() {
    let mut conn = fresh_conn();
    let err = todo_repo::create_todo(&mut conn, &form("   ")).unwrap_err();
    assert!(matches!(err, DbError::Validation(_)));
}

#[test]
fn update_existing_returns_updated() {
    let mut conn = fresh_conn();
    let t = todo_repo::create_todo(&mut conn, &form("원본")).unwrap();
    let updated = todo_repo::update_todo(
        &mut conn,
        &t.id,
        &TodoFormData {
            title: "수정됨".to_string(),
            note: "메모".to_string(),
            priority: Priority::High,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(updated.title, "수정됨");
    assert_eq!(updated.note, "메모");
    assert_eq!(updated.priority, Priority::High);
}

#[test]
fn update_missing_returns_not_found() {
    let mut conn = fresh_conn();
    let err = todo_repo::update_todo(&mut conn, "does-not-exist", &form("nope")).unwrap_err();
    assert!(matches!(err, DbError::NotFound(_)));
}

#[test]
fn delete_cascades_subtasks() {
    let mut conn = fresh_conn();
    let t = todo_repo::create_todo(&mut conn, &form("부모")).unwrap();
    let s1 = subtask_repo::add_subtask(&conn, &t.id, "자식1").unwrap();
    let _s2 = subtask_repo::add_subtask(&conn, &t.id, "자식2").unwrap();

    // 삭제 전 서브태스크 행 수 확인
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM subtasks WHERE todo_id = ?1", [&t.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);

    todo_repo::delete_todo(&conn, &t.id).unwrap();

    let count_after: i64 = conn
        .query_row("SELECT COUNT(*) FROM subtasks WHERE todo_id = ?1", [&t.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count_after, 0, "FK CASCADE 로 subtasks 가 자동 삭제되어야 함");

    // 단독 sanity: s1 이 더 이상 토글되지 않아야 함
    let err = subtask_repo::toggle_subtask(&conn, &s1.id).unwrap_err();
    assert!(matches!(err, DbError::NotFound(_)));
}

#[test]
fn toggle_round_trip() {
    let mut conn = fresh_conn();
    let t = todo_repo::create_todo(&mut conn, &form("토글 대상")).unwrap();
    assert_eq!(t.status, Status::Pending);
    assert!(t.done_at.is_none());

    let toggled = todo_repo::toggle_todo(&mut conn, &t.id).unwrap();
    assert_eq!(toggled.status, Status::Done);
    assert!(toggled.done_at.is_some());

    let back = todo_repo::toggle_todo(&mut conn, &t.id).unwrap();
    assert_eq!(back.status, Status::Pending);
    assert!(back.done_at.is_none());
}

#[test]
fn delete_done_returns_count() {
    let mut conn = fresh_conn();
    let a = todo_repo::create_todo(&mut conn, &form("A")).unwrap();
    let b = todo_repo::create_todo(&mut conn, &form("B")).unwrap();
    let _c = todo_repo::create_todo(&mut conn, &form("C")).unwrap();

    todo_repo::toggle_todo(&mut conn, &a.id).unwrap();
    todo_repo::toggle_todo(&mut conn, &b.id).unwrap();

    let n = todo_repo::delete_done(&conn).unwrap();
    assert_eq!(n, 2);
    assert_eq!(todo_repo::list_todos(&conn).unwrap().len(), 1);
}

#[test]
fn category_set_null_on_delete() {
    let mut conn = fresh_conn();
    let cat = category_repo::create_category(&conn, "업무", "#6366f1").unwrap();

    let t = todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "할일".to_string(),
            category_id: Some(cat.id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(t.category_id.as_deref(), Some(cat.id.as_str()));

    category_repo::delete_category(&conn, &cat.id).unwrap();

    let after = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(after.len(), 1);
    assert!(
        after[0].category_id.is_none(),
        "FK ON DELETE SET NULL 로 category_id 가 NULL 이어야 함"
    );
}

#[test]
fn category_lifecycle_round_trip() {
    let conn = fresh_conn();
    let c = category_repo::create_category(&conn, "개인", "#22c55e").unwrap();
    let updated =
        category_repo::update_category(&conn, &c.id, "개인 (수정)", "#16a34a").unwrap();
    assert_eq!(updated.name, "개인 (수정)");
    assert_eq!(updated.color, "#16a34a");

    let list = category_repo::list_categories(&conn).unwrap();
    assert_eq!(list.len(), 1);

    category_repo::delete_category(&conn, &c.id).unwrap();
    assert!(category_repo::list_categories(&conn).unwrap().is_empty());

    let err = category_repo::update_category(&conn, &c.id, "없음", "#000000").unwrap_err();
    assert!(matches!(err, DbError::NotFound(_)));
}

#[test]
fn subtask_toggle_persists() {
    let mut conn = fresh_conn();
    let t = todo_repo::create_todo(&mut conn, &form("부모2")).unwrap();
    let s = subtask_repo::add_subtask(&conn, &t.id, "체크 대상").unwrap();
    assert!(!s.done);

    subtask_repo::toggle_subtask(&conn, &s.id).unwrap();
    let list = todo_repo::list_todos(&conn).unwrap();
    let parent = list.iter().find(|x| x.id == t.id).unwrap();
    let stored = parent.subtasks.iter().find(|x| x.id == s.id).unwrap();
    assert!(stored.done);

    subtask_repo::delete_subtask(&conn, &s.id).unwrap();
    let list2 = todo_repo::list_todos(&conn).unwrap();
    let parent2 = list2.iter().find(|x| x.id == t.id).unwrap();
    assert!(parent2.subtasks.is_empty());
}

#[test]
fn update_sort_order_persists_new_order() {
    let mut conn = fresh_conn();
    let a = todo_repo::create_todo(&mut conn, &form("A")).unwrap();
    let b = todo_repo::create_todo(&mut conn, &form("B")).unwrap();
    let c = todo_repo::create_todo(&mut conn, &form("C")).unwrap();

    // 새 순서: C, A, B
    let new_order = vec![c.id.clone(), a.id.clone(), b.id.clone()];
    todo_repo::update_sort_order(&mut conn, &new_order).unwrap();

    let list = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].id, c.id);
    assert_eq!(list[1].id, a.id);
    assert_eq!(list[2].id, b.id);
    assert_eq!(list[0].sort_order, 0);
    assert_eq!(list[1].sort_order, 1);
    assert_eq!(list[2].sort_order, 2);
}

#[test]
fn create_recurring_todo_seeds_subtasks_for_each_occurrence() {
    let mut conn = fresh_conn();
    let due = chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(); // 금
    let form = TodoFormData {
        title: "운동 매일".into(),
        due_date: Some(due),
        recurrence: Recurrence::Daily,
        ..Default::default()
    };
    let _t = todo_repo::create_todo(&mut conn, &form).unwrap();

    let list = todo_repo::list_todos(&conn).unwrap();
    let parent = &list[0];
    assert_eq!(parent.subtasks.len(), 7); // Daily 기본 7회
    assert_eq!(parent.subtasks[0].title, "2026-05-01 (금)");
    assert_eq!(parent.subtasks[6].title, "2026-05-07 (목)");
    // 모두 미완료 상태로 생성됨
    assert!(parent.subtasks.iter().all(|s| !s.done));
}

#[test]
fn create_non_recurring_todo_does_not_seed_subtasks() {
    let mut conn = fresh_conn();
    let form = TodoFormData {
        title: "단발성 작업".into(),
        due_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()),
        recurrence: Recurrence::None,
        ..Default::default()
    };
    let _t = todo_repo::create_todo(&mut conn, &form).unwrap();
    let list = todo_repo::list_todos(&conn).unwrap();
    assert!(list[0].subtasks.is_empty());
}

#[test]
fn create_recurring_without_due_date_does_not_seed() {
    let mut conn = fresh_conn();
    let form = TodoFormData {
        title: "마감일 미설정 weekly".into(),
        due_date: None,
        recurrence: Recurrence::Weekly,
        ..Default::default()
    };
    let _t = todo_repo::create_todo(&mut conn, &form).unwrap();
    let list = todo_repo::list_todos(&conn).unwrap();
    assert!(list[0].subtasks.is_empty());
}

#[test]
fn update_recurring_seeds_subtasks_when_none_existed() {
    let mut conn = fresh_conn();
    // 1. 일반 todo 생성 (subtask 없음)
    let t = todo_repo::create_todo(&mut conn, &form("T")).unwrap();
    assert!(t.subtasks.is_empty());

    // 2. monthly 로 update — subtask 시드되어야 함
    let updated_form = TodoFormData {
        title: "T".into(),
        due_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 5, 15).unwrap()),
        recurrence: Recurrence::Monthly,
        ..Default::default()
    };
    todo_repo::update_todo(&mut conn, &t.id, &updated_form).unwrap();

    let list = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(list[0].subtasks.len(), 6); // Monthly 기본 6회
}

#[test]
fn update_does_not_clobber_existing_user_subtasks() {
    let mut conn = fresh_conn();
    let t = todo_repo::create_todo(&mut conn, &form("T")).unwrap();
    // 사용자가 직접 서브태스크 추가
    subtask_repo::add_subtask(&conn, &t.id, "수동 서브1").unwrap();
    subtask_repo::add_subtask(&conn, &t.id, "수동 서브2").unwrap();

    // 이후 weekly 로 update — 시드하면 안 됨 (이미 사용자 서브태스크 존재)
    let updated_form = TodoFormData {
        title: "T".into(),
        due_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()),
        recurrence: Recurrence::Weekly,
        ..Default::default()
    };
    todo_repo::update_todo(&mut conn, &t.id, &updated_form).unwrap();

    let list = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(list[0].subtasks.len(), 2); // 자동 시드 4회 추가되지 않음
    assert_eq!(list[0].subtasks[0].title, "수동 서브1");
    assert_eq!(list[0].subtasks[1].title, "수동 서브2");
}
