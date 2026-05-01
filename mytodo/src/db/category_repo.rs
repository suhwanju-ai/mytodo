//! 카테고리 CRUD (TRD §4.2).

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use super::{DbError, Result};
use crate::models::Category;
use crate::util::id::new_id;

/// 카테고리 목록을 sort_order, created_at 오름차순으로 반환.
pub fn list_categories(conn: &Connection) -> Result<Vec<Category>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, color, sort_order, created_at
           FROM categories
           ORDER BY sort_order ASC, created_at ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Category {
            id: row.get(0)?,
            name: row.get(1)?,
            color: row.get(2)?,
            sort_order: row.get(3)?,
            created_at: row.get::<_, DateTime<Utc>>(4)?,
        })
    })?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// 새 카테고리 생성.
pub fn create_category(conn: &Connection, name: &str, color: &str) -> Result<Category> {
    let name = name.trim();
    if name.is_empty() {
        return Err(DbError::Validation("카테고리 이름은 필수입니다".to_string()));
    }
    let id = new_id();
    let now = Utc::now();

    let next_order: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order) + 1, 0) FROM categories",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    conn.execute(
        "INSERT INTO categories (id, name, color, sort_order, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, name, color, next_order, now],
    )?;
    Ok(Category {
        id,
        name: name.to_string(),
        color: color.to_string(),
        sort_order: next_order,
        created_at: now,
    })
}

/// 카테고리 갱신.
pub fn update_category(
    conn: &Connection,
    id: &str,
    name: &str,
    color: &str,
) -> Result<Category> {
    let name = name.trim();
    if name.is_empty() {
        return Err(DbError::Validation("카테고리 이름은 필수입니다".to_string()));
    }
    let affected = conn.execute(
        "UPDATE categories SET name = ?2, color = ?3 WHERE id = ?1",
        params![id, name, color],
    )?;
    if affected == 0 {
        return Err(DbError::NotFound(id.to_string()));
    }
    let row: Category = conn.query_row(
        "SELECT id, name, color, sort_order, created_at FROM categories WHERE id = ?1",
        params![id],
        |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get(2)?,
                sort_order: row.get(3)?,
                created_at: row.get::<_, DateTime<Utc>>(4)?,
            })
        },
    )?;
    Ok(row)
}

/// 카테고리 삭제. FK ON DELETE SET NULL 로 연결된 todos.category_id 가 NULL.
pub fn delete_category(conn: &Connection, id: &str) -> Result<()> {
    let affected = conn.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(DbError::NotFound(id.to_string()));
    }
    Ok(())
}
