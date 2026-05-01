//! 데이터 레포지토리 모듈.
//!
//! Tauri 식 IPC 레이어 없이 모든 함수가 `&Connection` 을 받아
//! UI 측에서 직접 호출한다 (TRD §1, §4).

pub mod category_repo;
pub mod connection;
pub mod migrations;
pub mod stats_repo;
pub mod subtask_repo;
pub mod tag_repo;
pub mod todo_repo;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("연결 실패: {0}")]
    Connection(#[from] rusqlite::Error),
    #[error("마이그레이션 실패: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("항목을 찾을 수 없습니다: id={0}")]
    NotFound(String),
    #[error("입력값이 잘못되었습니다: {0}")]
    Validation(String),
}

pub type Result<T> = std::result::Result<T, DbError>;
