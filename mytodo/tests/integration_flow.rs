//! End-to-end repo 플로우 (TASK-045).
//!
//! UI 없이 db::*_repo 만으로 시나리오를 돌린다:
//!  1. 카테고리 생성
//!  2. 그 카테고리로 할일 생성
//!  3. 서브태스크 2개 추가
//!  4. 할일 토글 → done
//!  5. list_todos 로 상태 검증
//!  6. 카테고리 삭제 → FK SET NULL 검증
//!  7. delete_done 호출 → 0 row 가 아닌 1 (done 인 할일 삭제) 후 list 비어있는지 확인

use mytodo::db::{self, category_repo, subtask_repo, todo_repo};
use mytodo::models::{Status, TodoFormData};

fn fresh_conn() -> rusqlite::Connection {
    let mut conn = rusqlite::Connection::open_in_memory().expect("open in-memory");
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::run(&mut conn).expect("migrations");
    conn
}

#[test]
fn full_lifecycle_through_repos() {
    let mut conn = fresh_conn();

    // 1. 카테고리 생성
    let cat = category_repo::create_category(&conn, "업무", "#6366f1").unwrap();

    // 2. 카테고리에 속한 할일 생성
    let todo = todo_repo::create_todo(
        &mut conn,
        &TodoFormData {
            title: "통합 시나리오".to_string(),
            category_id: Some(cat.id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(todo.category_id.as_deref(), Some(cat.id.as_str()));

    // 3. 서브태스크 2개
    let _s1 = subtask_repo::add_subtask(&conn, &todo.id, "단계 1").unwrap();
    let _s2 = subtask_repo::add_subtask(&conn, &todo.id, "단계 2").unwrap();
    let after_subs = todo_repo::list_todos(&conn).unwrap();
    let parent = after_subs.iter().find(|t| t.id == todo.id).unwrap();
    assert_eq!(parent.subtasks.len(), 2);

    // 4. done 으로 토글
    let toggled = todo_repo::toggle_todo(&mut conn, &todo.id).unwrap();
    assert_eq!(toggled.status, Status::Done);
    assert!(toggled.done_at.is_some());

    // 5. list 로 상태 검증
    let listed = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].status, Status::Done);
    assert_eq!(listed[0].subtasks.len(), 2);

    // 6. 카테고리 삭제 → FK SET NULL 동작
    category_repo::delete_category(&conn, &cat.id).unwrap();
    let after_cat_del = todo_repo::list_todos(&conn).unwrap();
    assert_eq!(after_cat_del.len(), 1);
    assert!(
        after_cat_del[0].category_id.is_none(),
        "FK ON DELETE SET NULL 가 동작해야 함"
    );

    // 7. delete_done 으로 정리
    let removed = todo_repo::delete_done(&conn).unwrap();
    assert_eq!(removed, 1);
    assert!(todo_repo::list_todos(&conn).unwrap().is_empty());
}
