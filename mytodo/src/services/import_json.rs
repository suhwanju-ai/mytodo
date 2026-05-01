//! JSON 가져오기 (TASK-052).
//!
//! `services::export_json` 이 만든 `ExportPayload` 스키마를 단일 트랜잭션
//! 안에서 다시 DB 로 적재한다. 두 가지 모드:
//! - **Merge**: 기존 데이터 유지. id 충돌 시 UPSERT (UPDATE OR INSERT) 로 갱신.
//! - **Overwrite**: 기존 todos / categories 전체 삭제 후 페이로드 그대로 INSERT.
//!   FK CASCADE 가 subtasks/todo_tags/todos.category_id 까지 자동 정리.
//!
//! 모든 작업은 `conn.transaction()` 안에서 이뤄지며, 어느 단계든 실패하면
//! 트랜잭션 전체가 롤백된다.

use rusqlite::{params, Connection};
use serde::Deserialize;

use crate::db::{DbError, Result};
use crate::models::{Category, Todo};

/// 가져오기 모드 — UI 모달에서 사용자가 선택한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Merge,
    Overwrite,
}

#[derive(Debug, Deserialize)]
pub struct ImportPayload {
    pub version: u32,
    #[allow(dead_code)] // exported_at 은 메타용 — 적재에는 사용하지 않는다.
    pub exported_at: Option<chrono::DateTime<chrono::Utc>>,
    pub categories: Vec<Category>,
    pub todos: Vec<Todo>,
}

#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub categories_imported: usize,
    pub todos_imported: usize,
    pub subtasks_imported: usize,
    pub tags_imported: usize,
}

/// JSON 문자열을 받아 DB 에 적재한다.
pub fn import(conn: &mut Connection, json: &str, mode: ImportMode) -> Result<ImportSummary> {
    let payload: ImportPayload = serde_json::from_str(json)
        .map_err(|e| DbError::Validation(format!("JSON 파싱 실패: {e}")))?;
    if payload.version != 1 {
        return Err(DbError::Validation(format!(
            "지원하지 않는 페이로드 버전: {}",
            payload.version
        )));
    }

    let tx = conn.transaction()?;
    let mut summary = ImportSummary::default();

    if mode == ImportMode::Overwrite {
        // FK CASCADE 가 subtasks / todo_tags 도 정리, FK SET NULL 이
        // todos.category_id 도 처리.
        tx.execute("DELETE FROM todos", [])?;
        tx.execute("DELETE FROM categories", [])?;
        tx.execute("DELETE FROM tags", [])?;
    }

    // 카테고리 먼저 (todos 의 FK 제약).
    for cat in &payload.categories {
        let n = tx.execute(
            "INSERT INTO categories (id, name, color, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                 name       = excluded.name,
                 color      = excluded.color,
                 sort_order = excluded.sort_order",
            params![cat.id, cat.name, cat.color, cat.sort_order, cat.created_at],
        )?;
        if n > 0 {
            summary.categories_imported += 1;
        }
    }

    for todo in &payload.todos {
        // todos UPSERT.
        let n = tx.execute(
            "INSERT INTO todos
                (id, title, note, category_id, priority, status,
                 due_date, recurrence, sort_order,
                 created_at, updated_at, done_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                 title       = excluded.title,
                 note        = excluded.note,
                 category_id = excluded.category_id,
                 priority    = excluded.priority,
                 status      = excluded.status,
                 due_date    = excluded.due_date,
                 recurrence  = excluded.recurrence,
                 sort_order  = excluded.sort_order,
                 updated_at  = excluded.updated_at,
                 done_at     = excluded.done_at",
            params![
                todo.id,
                todo.title,
                todo.note,
                todo.category_id,
                todo.priority.as_db_str(),
                todo.status.as_db_str(),
                todo.due_date,
                todo.recurrence.as_db_str(),
                todo.sort_order,
                todo.created_at,
                todo.updated_at,
                todo.done_at,
            ],
        )?;
        if n > 0 {
            summary.todos_imported += 1;
        }

        // 서브태스크 — Merge 모드에서도 todo 단위로 완전 교체.
        tx.execute(
            "DELETE FROM subtasks WHERE todo_id = ?1",
            params![todo.id],
        )?;
        for sub in &todo.subtasks {
            tx.execute(
                "INSERT INTO subtasks (id, todo_id, title, done, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    sub.id,
                    todo.id,
                    sub.title,
                    sub.done as i64,
                    sub.sort_order
                ],
            )?;
            summary.subtasks_imported += 1;
        }

        // 태그 — todo_tags 로 매핑 + tags 정규화.
        tx.execute(
            "DELETE FROM todo_tags WHERE todo_id = ?1",
            params![todo.id],
        )?;
        for tag_name in &todo.tags {
            let normalized = tag_name.trim().to_lowercase();
            if normalized.is_empty() {
                continue;
            }
            // tags 에 없으면 새 id 부여.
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
                    let id = crate::util::id::new_id();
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
                params![todo.id, tag_id],
            )?;
            summary.tags_imported += 1;
        }
    }

    tx.commit()?;
    Ok(summary)
}
