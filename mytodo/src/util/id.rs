//! UUID v4 헬퍼.

/// 새 UUID v4 문자열 (소문자 hyphenated).
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
