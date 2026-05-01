//! todos / subtasks / tags CRUD (TRD §4.1).

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection};

use super::{DbError, Result};
use crate::models::{Priority, Recurrence, Status, Subtask, Todo, TodoFormData};
use crate::util::id::new_id;

/// 공용 SELECT (`list_todos` / `fetch_one` 가 같이 쓰는) — 한 곳에서만 관리.
const TODO_SELECT: &str = "SELECT
         t.id, t.title, t.note, t.category_id, t.priority, t.status,
         t.due_date, t.recurrence, t.sort_order,
         t.created_at, t.updated_at, t.done_at,
         s.id, s.title, s.done, s.sort_order,
         tg.name
     FROM todos t
     LEFT JOIN subtasks s ON s.todo_id = t.id
     LEFT JOIN todo_tags tt ON tt.todo_id = t.id
     LEFT JOIN tags tg ON tg.id = tt.tag_id";

/// 단일 SELECT 결과 row 들을 (id 순서 보존) `Vec<Todo>` 로 그룹핑한다.
fn rows_to_todos(rows: &mut rusqlite::Rows<'_>) -> Result<Vec<Todo>> {
    let mut map: HashMap<
        String,
        (Todo, std::collections::HashSet<String>, std::collections::HashSet<String>),
    > = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;

        if let std::collections::hash_map::Entry::Vacant(e) = map.entry(id.clone()) {
            let title: String = row.get(1)?;
            let note: String = row.get(2)?;
            let category_id: Option<String> = row.get(3)?;
            let priority_str: String = row.get(4)?;
            let status_str: String = row.get(5)?;
            let due_date: Option<NaiveDate> = row.get(6)?;
            let recurrence_str: String = row.get(7)?;
            let sort_order: i32 = row.get(8)?;
            let created_at: DateTime<Utc> = row.get(9)?;
            let updated_at: DateTime<Utc> = row.get(10)?;
            let done_at: Option<DateTime<Utc>> = row.get(11)?;

            let todo = Todo {
                id: id.clone(),
                title,
                note,
                category_id,
                priority: Priority::from_db_str(&priority_str),
                status: Status::from_db_str(&status_str),
                due_date,
                recurrence: Recurrence::from_db_str(&recurrence_str),
                sort_order,
                subtasks: Vec::new(),
                tags: Vec::new(),
                created_at,
                updated_at,
                done_at,
            };
            order.push(id.clone());
            e.insert((todo, Default::default(), Default::default()));
        }

        let entry = map.get_mut(&id).expect("todo present");

        if let Some(sub_id) = row.get::<_, Option<String>>(12)? {
            if !entry.1.contains(&sub_id) {
                let sub = Subtask {
                    id: sub_id.clone(),
                    todo_id: id.clone(),
                    title: row.get(13)?,
                    done: row.get::<_, i64>(14)? != 0,
                    sort_order: row.get(15)?,
                };
                entry.1.insert(sub_id);
                entry.0.subtasks.push(sub);
            }
        }

        if let Some(tag_name) = row.get::<_, Option<String>>(16)? {
            if !entry.2.contains(&tag_name) {
                entry.2.insert(tag_name.clone());
                entry.0.tags.push(tag_name);
            }
        }
    }

    Ok(order
        .into_iter()
        .map(|id| map.remove(&id).expect("ordered id present").0)
        .collect())
}

/// `todos LEFT JOIN subtasks LEFT JOIN todo_tags JOIN tags` 단일 쿼리로
/// 가져온 뒤 메모리에서 그룹핑한다 (TRD §4.1).
pub fn list_todos(conn: &Connection) -> Result<Vec<Todo>> {
    let sql = format!(
        "{TODO_SELECT}\n         ORDER BY t.sort_order ASC, t.created_at ASC, s.sort_order ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    rows_to_todos(&mut rows)
}

/// 단일 todo 재조회 — `list_todos` 와 같은 SELECT 를 WHERE 만 더해 호출.
fn fetch_one(conn: &Connection, id: &str) -> Result<Todo> {
    let sql = format!("{TODO_SELECT}\n         WHERE t.id = ?1\n         ORDER BY s.sort_order ASC");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    let mut list = rows_to_todos(&mut rows)?;
    list.pop().ok_or_else(|| DbError::NotFound(id.to_string()))
}

/// 새 todo 생성. UUID v4 + created_at/updated_at = now.
/// 태그가 있으면 같이 동기화 (TASK-048). 트랜잭션을 잡아야 하므로 `&mut`.
pub fn create_todo(conn: &mut Connection, form: &TodoFormData) -> Result<Todo> {
    let title = form.title.trim();
    if title.is_empty() {
        return Err(DbError::Validation("제목은 필수입니다".to_string()));
    }

    let id = new_id();
    let now = Utc::now();
    conn.execute(
        "INSERT INTO todos
            (id, title, note, category_id, priority, status,
             due_date, recurrence, sort_order, created_at, updated_at, done_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6, ?7, 0, ?8, ?8, NULL)",
        params![
            id,
            title,
            form.note,
            form.category_id,
            form.priority.as_db_str(),
            form.due_date,
            form.recurrence.as_db_str(),
            now,
        ],
    )?;
    if !form.tags.is_empty() {
        super::tag_repo::set_todo_tags(conn, &id, &form.tags)?;
    }
    // 반복 일정 + 마감일이 있으면 발생 일자별 서브태스크 자동 시드.
    seed_recurrence_subtasks(conn, &id, form.due_date, form.recurrence)?;
    fetch_one(conn, &id)
}

/// 기존 todo 갱신. 미존재 시 `NotFound`.
/// 태그도 매번 완전 교체된다 (TASK-048).
pub fn update_todo(conn: &mut Connection, id: &str, form: &TodoFormData) -> Result<Todo> {
    let title = form.title.trim();
    if title.is_empty() {
        return Err(DbError::Validation("제목은 필수입니다".to_string()));
    }

    let now = Utc::now();
    let affected = conn.execute(
        "UPDATE todos
            SET title       = ?2,
                note        = ?3,
                category_id = ?4,
                priority    = ?5,
                due_date    = ?6,
                recurrence  = ?7,
                updated_at  = ?8
          WHERE id = ?1",
        params![
            id,
            title,
            form.note,
            form.category_id,
            form.priority.as_db_str(),
            form.due_date,
            form.recurrence.as_db_str(),
            now,
        ],
    )?;
    if affected == 0 {
        return Err(DbError::NotFound(id.to_string()));
    }
    super::tag_repo::set_todo_tags(conn, id, &form.tags)?;
    // 반복 일정이 켜졌고 사용자가 만든 서브태스크가 아직 없으면 시드.
    // 이미 서브태스크가 있다면 사용자 커스터마이즈를 존중해 건드리지 않는다.
    let has_subtasks: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM subtasks WHERE todo_id = ?1)",
            params![id],
            |row| row.get::<_, i64>(0),
        )
        .map(|n| n != 0)
        .unwrap_or(false);
    if !has_subtasks {
        seed_recurrence_subtasks(conn, id, form.due_date, form.recurrence)?;
    }
    fetch_one(conn, id)
}

/// FK CASCADE 로 subtasks/todo_tags 자동 정리.
pub fn delete_todo(conn: &Connection, id: &str) -> Result<()> {
    let affected = conn.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(DbError::NotFound(id.to_string()));
    }
    Ok(())
}

/// pending↔done 토글. 트랜잭션 안에서 처리.
///
/// Pending → Done 전이 시 원본 todo 의 `recurrence` 가 None 이 아니고
/// `due_date` 가 있으면 같은 트랜잭션 안에 다음 인스턴스를 새 row 로 INSERT
/// 한다 (TASK-047). 원본은 완료 상태 그대로 남는다.
pub fn toggle_todo(conn: &mut Connection, id: &str) -> Result<Todo> {
    let tx = conn.transaction()?;

    // 원본 todo 의 status/recurrence/due_date 등을 한 번에 읽는다.
    let row = tx.query_row(
        "SELECT status, recurrence, due_date, title, note, category_id, priority, sort_order
           FROM todos WHERE id = ?1",
        params![id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<NaiveDate>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i32>(7)?,
            ))
        },
    );
    let (
        current_status,
        recurrence_str,
        original_due,
        title,
        note,
        category_id,
        priority_str,
        sort_order,
    ) = match row {
        Ok(t) => t,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(DbError::NotFound(id.to_string()));
        }
        Err(e) => return Err(e.into()),
    };

    let now = Utc::now();
    let (new_status, new_done_at): (&str, Option<DateTime<Utc>>) = match current_status.as_str() {
        "done" => ("pending", None),
        _ => ("done", Some(now)),
    };

    tx.execute(
        "UPDATE todos
            SET status     = ?2,
                done_at    = ?3,
                updated_at = ?4
          WHERE id = ?1",
        params![id, new_status, new_done_at, now],
    )?;

    // Pending → Done 전이일 때만 recurrence 처리.
    if new_status == "done" {
        let recurrence = Recurrence::from_db_str(&recurrence_str);
        if recurrence != Recurrence::None {
            if let Some(orig_due) = original_due {
                if let Some(next_due) = crate::services::recurrence::next(orig_due, recurrence) {
                    let new_id_str = new_id();
                    tx.execute(
                        "INSERT INTO todos
                            (id, title, note, category_id, priority, status,
                             due_date, recurrence, sort_order,
                             created_at, updated_at, done_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, 'pending',
                                 ?6, ?7, ?8, ?9, ?9, NULL)",
                        params![
                            new_id_str,
                            title,
                            note,
                            category_id,
                            priority_str,
                            next_due,
                            recurrence_str,
                            sort_order,
                            now,
                        ],
                    )?;
                }
            }
        }
    }

    tx.commit()?;
    fetch_one(conn, id)
}

/// 완료된 todos 일괄 삭제. 영향 row 수 반환.
pub fn delete_done(conn: &Connection) -> Result<usize> {
    let n = conn.execute("DELETE FROM todos WHERE status = 'done'", [])?;
    Ok(n)
}

// --- 정렬 순서 일괄 갱신 ----------------------------------------------------

/// 드래그앤드롭 등 일괄 정렬 갱신. 단일 트랜잭션.
pub fn update_sort_order(conn: &mut Connection, ordered_ids: &[String]) -> Result<()> {
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare("UPDATE todos SET sort_order = ?2 WHERE id = ?1")?;
        for (idx, id) in ordered_ids.iter().enumerate() {
            stmt.execute(params![id, idx as i64])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// 반복 일정이 설정된 todo 의 발생 일자별 서브태스크를 자동 시드.
///
/// - `recurrence == None` 또는 `due_date is None` 이면 아무 것도 하지 않는다.
/// - 첫 항목은 `due_date` 자기 자신, 이후는 `services::recurrence::generate_occurrences`.
/// - 한 트랜잭션 안에 모든 INSERT — 중간 실패 시 자동 rollback.
/// - 호출자는 새로 만들거나 (create_todo) / 서브태스크가 없는 경우 (update_todo) 만 호출해야 한다.
fn seed_recurrence_subtasks(
    conn: &mut Connection,
    todo_id: &str,
    due: Option<NaiveDate>,
    recurrence: Recurrence,
) -> Result<()> {
    let due = match due {
        Some(d) => d,
        None => return Ok(()),
    };
    let count = crate::services::recurrence::default_occurrences(recurrence);
    if count == 0 {
        return Ok(());
    }
    let dates = crate::services::recurrence::generate_occurrences(due, recurrence, count);
    if dates.is_empty() {
        return Ok(());
    }

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO subtasks (id, todo_id, title, done, sort_order)
             VALUES (?1, ?2, ?3, 0, ?4)",
        )?;
        for (idx, date) in dates.iter().enumerate() {
            let sub_id = new_id();
            let label = crate::services::recurrence::occurrence_label(*date);
            stmt.execute(params![sub_id, todo_id, label, idx as i64])?;
        }
    }
    tx.commit()?;
    Ok(())
}
