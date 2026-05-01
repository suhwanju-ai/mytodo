//! 서브태스크 CRUD (TRD §4.1).

use rusqlite::{params, Connection};

use super::{DbError, Result};
use crate::models::Subtask;
use crate::util::id::new_id;

/// 새 서브태스크 추가. 부모 todo 가 없으면 FK 위반으로 실패한다.
pub fn add_subtask(conn: &Connection, todo_id: &str, title: &str) -> Result<Subtask> {
    let title = title.trim();
    if title.is_empty() {
        return Err(DbError::Validation("서브태스크 제목은 필수입니다".to_string()));
    }
    // 다음 sort_order = max+1
    let next_order: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order) + 1, 0) FROM subtasks WHERE todo_id = ?1",
            params![todo_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let id = new_id();
    conn.execute(
        "INSERT INTO subtasks (id, todo_id, title, done, sort_order)
         VALUES (?1, ?2, ?3, 0, ?4)",
        params![id, todo_id, title, next_order],
    )?;
    Ok(Subtask {
        id,
        todo_id: todo_id.to_string(),
        title: title.to_string(),
        done: false,
        sort_order: next_order,
    })
}

/// done 0↔1 토글.
pub fn toggle_subtask(conn: &Connection, subtask_id: &str) -> Result<()> {
    let affected = conn.execute(
        "UPDATE subtasks SET done = 1 - done WHERE id = ?1",
        params![subtask_id],
    )?;
    if affected == 0 {
        return Err(DbError::NotFound(subtask_id.to_string()));
    }
    Ok(())
}

/// 서브태스크 삭제.
pub fn delete_subtask(conn: &Connection, subtask_id: &str) -> Result<()> {
    let affected = conn.execute("DELETE FROM subtasks WHERE id = ?1", params![subtask_id])?;
    if affected == 0 {
        return Err(DbError::NotFound(subtask_id.to_string()));
    }
    Ok(())
}
