//! 태그 CRUD (TASK-048, TRD §5).
//!
//! 태그는 정규화된 별도 테이블 `tags(id, name UNIQUE)` 로 저장하고,
//! `todo_tags(todo_id, tag_id)` 매핑 테이블이 다대다 관계를 표현한다.
//! UI 는 이름(`String`) 만 다루고, 내부에서 id 로 매핑된다.

use rusqlite::{params, Connection};

use super::Result;
use crate::util::id::new_id;

/// 모든 태그 이름을 알파벳/사전순으로 반환.
pub fn list_tags(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM tags ORDER BY name ASC")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// 이름으로 태그를 조회하고 없으면 생성한다. 정규화된 태그 id 를 반환.
/// 호출자가 이미 트랜잭션 안에 있을 수도 있고 아닐 수도 있어, 단일
/// `Connection` 에 동작하도록 작성했다 (`set_todo_tags` 가 트랜잭션을 연다).
pub fn ensure_tag(conn: &Connection, name: &str) -> Result<String> {
    let trimmed = name.trim();
    let normalized = trimmed.to_lowercase();
    if let Ok(id) = conn.query_row(
        "SELECT id FROM tags WHERE name = ?1",
        params![normalized],
        |r| r.get::<_, String>(0),
    ) {
        return Ok(id);
    }
    let id = new_id();
    // 동시성 (현재는 단일 사용자) 또는 race 대비 INSERT OR IGNORE.
    conn.execute(
        "INSERT OR IGNORE INTO tags (id, name) VALUES (?1, ?2)",
        params![id, normalized],
    )?;
    // INSERT OR IGNORE 후 다시 조회해서 실제 row id (이미 있던 경우 그것) 를 가져온다.
    let final_id: String = conn.query_row(
        "SELECT id FROM tags WHERE name = ?1",
        params![normalized],
        |r| r.get(0),
    )?;
    Ok(final_id)
}

/// 주어진 todo 의 태그 매핑을 `tags` 슬라이스 내용으로 완전 교체한다.
/// 트랜잭션 안에서 동작.
pub fn set_todo_tags(conn: &mut Connection, todo_id: &str, tags: &[String]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM todo_tags WHERE todo_id = ?1",
        params![todo_id],
    )?;
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let normalized = trimmed.to_lowercase();
        // ensure_tag 와 동일 로직을 트랜잭션 내에서 수동 수행.
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM tags WHERE name = ?1",
                params![normalized],
                |r| r.get::<_, String>(0),
            )
            .ok();
        let tag_id = match existing {
            Some(id) => id,
            None => {
                let id = new_id();
                tx.execute(
                    "INSERT OR IGNORE INTO tags (id, name) VALUES (?1, ?2)",
                    params![id, normalized],
                )?;
                tx.query_row(
                    "SELECT id FROM tags WHERE name = ?1",
                    params![normalized],
                    |r| r.get::<_, String>(0),
                )?
            }
        };
        tx.execute(
            "INSERT OR IGNORE INTO todo_tags (todo_id, tag_id) VALUES (?1, ?2)",
            params![todo_id, tag_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}
