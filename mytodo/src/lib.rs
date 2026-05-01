//! MyTodo 라이브러리 크레이트.
//!
//! `main.rs` 와 통합 테스트(`tests/`) 양쪽에서 동일 모듈을 공유하기 위해
//! 라이브러리 형태로도 노출한다.

pub mod app;
pub mod db;
pub mod models;
pub mod services;
pub mod shortcuts;
pub mod state;
pub mod theme;
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
pub mod tray;
pub mod ui;
pub mod util;
