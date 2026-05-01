//! JSON 내보내기 (TASK-043).
//!
//! `build()` 가 DB 에서 모든 카테고리/할일을 읽어 직렬화 가능한 페이로드를
//! 만들고, `to_pretty_json()` 이 사람이 읽기 좋은 JSON 문자열로 바꾼다.
//! 실제 파일 다이얼로그·디스크 쓰기는 `app.rs` 가 담당해 서비스 자체는
//! I/O 비결정성에서 분리된다 (테스트 가능성).

use rusqlite::Connection;
use serde::Serialize;

use crate::db::{self, Result};

/// 페이로드 스키마 버전. 향후 import 가 호환성 검사용으로 사용한다.
pub const VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub struct ExportPayload {
    pub version: u32,
    pub exported_at: chrono::DateTime<chrono::Utc>,
    pub categories: Vec<crate::models::Category>,
    pub todos: Vec<crate::models::Todo>,
}

/// DB 에서 페이로드를 빌드. 카테고리/할일을 한 번씩 읽고 묶는다.
pub fn build(conn: &Connection) -> Result<ExportPayload> {
    let categories = db::category_repo::list_categories(conn)?;
    let todos = db::todo_repo::list_todos(conn)?;
    Ok(ExportPayload {
        version: VERSION,
        exported_at: chrono::Utc::now(),
        categories,
        todos,
    })
}

/// 페이로드를 들여쓰기 포함 JSON 문자열로 직렬화.
pub fn to_pretty_json(payload: &ExportPayload) -> serde_json::Result<String> {
    serde_json::to_string_pretty(payload)
}
