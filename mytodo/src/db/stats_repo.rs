//! 통계 집계 (TASK-049, TRD §4.3).
//!
//! `compute_stats` 가 4개의 단순 SELECT 로 `Stats` 를 채운다. SQLite 로컬
//! 파일에서 read 트랜잭션은 거의 무료에 가까워 매 CRUD/토글 직후 호출해도
//! 문제 없다.
//!
//! "오늘" 의 정의: `chrono::Local::now().date_naive()` (현재 로컬 캘린더 날짜).
//! `today_total` / `today_done` 은 **due_date = 오늘** 인 todo 만 센다.
//! UI 라벨이 "오늘 완료율" 인 점을 그대로 따랐다.
//!
//! Streak 알고리즘:
//! - `done_at` 의 distinct 로컬 날짜를 내림차순으로 가져온 뒤
//! - 오늘부터 거꾸로 `n` 일째 날짜와 일치하면 streak += 1.
//! - 단, 오늘 완료 항목이 없어도 어제부터 시작하는 연속도 인정한다
//!   (앱을 어제까지 열심히 쓰고 오늘 아직 아무것도 안 한 사용자 보호).

use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use rusqlite::Connection;

use super::Result;
use crate::models::{CategoryStat, Stats};

/// 통계 한 번에 집계. 모든 쿼리가 단순 read 라 트랜잭션을 따로 잡지 않는다.
pub fn compute_stats(conn: &Connection) -> Result<Stats> {
    let today = Local::now().date_naive();

    let total: u32 = conn
        .query_row("SELECT COUNT(*) FROM todos", [], |r| r.get::<_, i64>(0))?
        as u32;

    let done: u32 = conn
        .query_row(
            "SELECT COUNT(*) FROM todos WHERE status = 'done'",
            [],
            |r| r.get::<_, i64>(0),
        )? as u32;

    let today_total: u32 = conn
        .query_row(
            "SELECT COUNT(*) FROM todos WHERE due_date = ?1",
            rusqlite::params![today],
            |r| r.get::<_, i64>(0),
        )? as u32;

    let today_done: u32 = conn
        .query_row(
            "SELECT COUNT(*) FROM todos WHERE due_date = ?1 AND status = 'done'",
            rusqlite::params![today],
            |r| r.get::<_, i64>(0),
        )? as u32;

    let by_category = compute_by_category(conn)?;

    let streak = compute_streak(conn, today)?;

    Ok(Stats {
        total,
        done,
        today_total,
        today_done,
        streak,
        by_category,
    })
}

fn compute_by_category(conn: &Connection) -> Result<Vec<CategoryStat>> {
    // NULL category_id 는 미분류로 UI 가 표시하지 않으므로 제외.
    let mut stmt = conn.prepare(
        "SELECT category_id,
                COUNT(*),
                SUM(CASE WHEN status = 'done' THEN 1 ELSE 0 END)
           FROM todos
          WHERE category_id IS NOT NULL
          GROUP BY category_id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CategoryStat {
            category_id: r.get::<_, String>(0)?,
            total: r.get::<_, i64>(1)? as u32,
            done: r.get::<_, Option<i64>>(2)?.unwrap_or(0) as u32,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// 연속 완료 일수 계산. 오늘부터 거꾸로 1일씩 체크한다.
/// 완료 시각은 UTC 로 저장되어 있으므로 로컬 캘린더 날짜로 변환해서 비교.
fn compute_streak(conn: &Connection, today: NaiveDate) -> Result<u32> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT done_at
           FROM todos
          WHERE done_at IS NOT NULL
          ORDER BY done_at DESC",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, DateTime<Utc>>(0))?;

    let mut local_days: std::collections::BTreeSet<NaiveDate> = std::collections::BTreeSet::new();
    for r in rows {
        let utc = r?;
        let local: DateTime<Local> = Local.from_utc_datetime(&utc.naive_utc());
        local_days.insert(local.date_naive());
    }
    if local_days.is_empty() {
        return Ok(0);
    }

    // 오늘 완료가 있으면 오늘부터, 없고 어제 완료가 있으면 어제부터 시작.
    let mut cursor = if local_days.contains(&today) {
        today
    } else {
        let yesterday = today.pred_opt().expect("today.pred valid");
        if local_days.contains(&yesterday) {
            yesterday
        } else {
            return Ok(0);
        }
    };

    let mut streak: u32 = 0;
    loop {
        if local_days.contains(&cursor) {
            streak += 1;
            cursor = match cursor.pred_opt() {
                Some(d) => d,
                None => break,
            };
        } else {
            break;
        }
    }
    Ok(streak)
}
