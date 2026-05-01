//! `rusqlite_migration` 통합. 마이그레이션 SQL 은 빌드 시점에 임베드된다.

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

use super::Result;

/// 모든 마이그레이션을 정의한 `Migrations` 인스턴스를 반환한다.
fn migrations() -> Migrations<'static> {
    Migrations::new(vec![M::up(include_str!("../../migrations/001_init.sql"))])
}

/// 주어진 연결에 대해 최신 스키마까지 마이그레이션을 적용한다.
pub fn run(conn: &mut Connection) -> Result<()> {
    migrations().to_latest(conn)?;
    Ok(())
}
