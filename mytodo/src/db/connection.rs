//! `rusqlite::Connection` 초기화 + 권장 PRAGMA 적용 (TRD §9).

use std::path::Path;

use rusqlite::Connection;

use super::Result;

/// 디스크 경로 기반 연결을 열고 WAL/foreign_keys 를 켠 뒤 반환한다.
pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    apply_pragmas(&conn)?;
    Ok(conn)
}

/// 인메모리 연결 (테스트용).
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    apply_pragmas(&conn)?;
    Ok(conn)
}

/// 동일한 연결에 PRAGMA 를 다시 적용. 외부에서도 호출 가능.
pub fn apply_pragmas(conn: &Connection) -> Result<()> {
    // journal_mode=WAL 은 query_row 형태로 지정 (PRAGMA 가 결과 row 를 반환).
    let _: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}
