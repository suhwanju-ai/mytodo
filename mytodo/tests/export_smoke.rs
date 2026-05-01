//! `services::export_json` 스모크 테스트 (TASK-043).
//!
//! 인메모리 SQLite 에 카테고리 3개 + 할일 5개를 시드하고 페이로드 빌드.
//! 디스크 쓰기는 하지 않는다.

use mytodo::db::{self, category_repo, todo_repo};
use mytodo::models::TodoFormData;
use mytodo::services::export_json;

fn fresh_conn() -> rusqlite::Connection {
    let mut conn = rusqlite::Connection::open_in_memory().expect("open in-memory");
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::run(&mut conn).expect("migrations");
    conn
}

#[test]
fn build_returns_versioned_payload_with_seeded_data() {
    let mut conn = fresh_conn();

    // 3 카테고리.
    let cats = [
        ("업무", "#6366f1"),
        ("개인", "#22c55e"),
        ("학습", "#f59e0b"),
    ];
    let mut cat_ids = Vec::new();
    for (name, color) in &cats {
        cat_ids.push(category_repo::create_category(&conn, name, color).unwrap().id);
    }

    // 5 할일 (라운드로빈으로 카테고리 부여).
    for i in 0..5 {
        todo_repo::create_todo(
            &mut conn,
            &TodoFormData {
                title: format!("할일 {i}"),
                category_id: Some(cat_ids[i % cat_ids.len()].clone()),
                ..Default::default()
            },
        )
        .unwrap();
    }

    let payload = export_json::build(&conn).expect("build payload");
    assert_eq!(payload.version, 1);
    assert_eq!(payload.todos.len(), 5);
    assert_eq!(payload.categories.len(), 3);

    // pretty JSON 직렬화도 함께 확인.
    let json = export_json::to_pretty_json(&payload).expect("serialize");
    assert!(json.contains("\"version\": 1"));
    assert!(json.contains("\"todos\""));
    assert!(json.contains("\"categories\""));
}
