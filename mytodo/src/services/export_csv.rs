//! CSV 내보내기 (TASK-054).
//!
//! `build()` 가 DB 에서 카테고리/할일을 읽어 단일 CSV 바이트열을 만든다.
//! - 첫 줄은 UTF-8 BOM (`EF BB BF`) — Excel 에서 한글이 깨지지 않도록.
//! - `category` 컬럼은 카테고리 이름 (id 가 아니라). 이름은 `list_categories`
//!   결과를 한 번 받아 id→name 으로 lookup 한다. 카테고리가 없는 todo 는 "".
//! - `tags` 컬럼은 파이프(`|`) 로 join — CSV 의 콤마와 충돌 방지.
//! - 파일 다이얼로그·디스크 쓰기는 `app.rs` 에서 처리 (테스트 가능성 격리).

use std::collections::HashMap;

use rusqlite::Connection;

use crate::db::{self, DbError, Result};

/// CSV 헤더 (사양 고정).
pub const HEADER: &[&str] = &[
    "id",
    "title",
    "note",
    "category",
    "priority",
    "status",
    "due_date",
    "recurrence",
    "tags",
    "created_at",
    "updated_at",
    "done_at",
];

/// UTF-8 BOM. Excel 이 UTF-8 CSV 의 한글을 정상 표시하려면 필요.
const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// DB → CSV 바이트열 (UTF-8 BOM 포함). 실패 시 `DbError` 매핑.
pub fn build(conn: &Connection) -> Result<Vec<u8>> {
    let categories = db::category_repo::list_categories(conn)?;
    let cat_name_by_id: HashMap<String, String> = categories
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();
    let todos = db::todo_repo::list_todos(conn)?;

    let mut out: Vec<u8> = Vec::with_capacity(BOM.len() + 256 * todos.len());
    out.extend_from_slice(BOM);

    {
        let mut wtr = csv::Writer::from_writer(&mut out);
        wtr.write_record(HEADER).map_err(map_csv_err)?;

        for t in &todos {
            let category_name = t
                .category_id
                .as_deref()
                .and_then(|id| cat_name_by_id.get(id))
                .cloned()
                .unwrap_or_default();
            let due = t.due_date.map(|d| d.to_string()).unwrap_or_default();
            let done_at = t
                .done_at
                .map(|d| d.to_rfc3339())
                .unwrap_or_default();
            let tags = t.tags.join("|");

            wtr.write_record([
                t.id.as_str(),
                t.title.as_str(),
                t.note.as_str(),
                category_name.as_str(),
                t.priority.as_db_str(),
                t.status.as_db_str(),
                due.as_str(),
                t.recurrence.as_db_str(),
                tags.as_str(),
                t.created_at.to_rfc3339().as_str(),
                t.updated_at.to_rfc3339().as_str(),
                done_at.as_str(),
            ])
            .map_err(map_csv_err)?;
        }

        wtr.flush().map_err(|e| DbError::Validation(format!("CSV flush 실패: {e}")))?;
    }

    Ok(out)
}

/// `csv::Error` 를 `DbError::Validation` 으로 단순 매핑. 라이브러리 문자열을
/// 그대로 노출해도 사용자가 디버깅 가능한 수준.
fn map_csv_err(e: csv::Error) -> DbError {
    DbError::Validation(format!("CSV 직렬화 실패: {e}"))
}
