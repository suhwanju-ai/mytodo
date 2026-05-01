//! 1,000 todo 시드 예제 (TASK-045).
//!
//! `cargo run --example seed_1k --release` 로 실행하면 프로덕션 DB 경로에
//! 마이그레이션을 적용하고, 기본 카테고리 3개를 보장한 뒤 1,000개의 할일을
//! 임의의 우선순위·마감일과 함께 채워 넣는다. 동일한 DB 에 이미 1,000개
//! 이상의 todo 가 있으면 시드를 건너뛴다.
//!
//! 이 예제는 성능 측정용 (`cargo run --release` 로 1k 항목 60fps 유지 확인).

use std::time::SystemTime;

use chrono::{Duration, NaiveDate};
use mytodo::db::{self, category_repo, todo_repo};
use mytodo::models::{Priority, Recurrence, TodoFormData};

const TARGET: usize = 1000;
const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("업무", "#6366f1"),
    ("개인", "#22c55e"),
    ("학습", "#f59e0b"),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = mytodo::util::paths::db_path();
    println!("DB path: {}", db_path.display());

    let mut conn = db::connection::open(&db_path)?;
    db::migrations::run(&mut conn)?;

    // idempotent: 이미 충분히 채워져 있으면 종료.
    let existing = todo_repo::list_todos(&conn)?;
    if existing.len() >= TARGET {
        println!(
            "이미 {} 개 (>= {TARGET}) 의 할일이 존재합니다. 시드를 건너뜁니다.",
            existing.len()
        );
        return Ok(());
    }

    // 기본 카테고리 시드.
    let cats = category_repo::list_categories(&conn)?;
    let cats = if cats.is_empty() {
        let mut created = Vec::with_capacity(DEFAULT_CATEGORIES.len());
        for (name, color) in DEFAULT_CATEGORIES {
            created.push(category_repo::create_category(&conn, name, color)?);
        }
        created
    } else {
        cats
    };

    let priorities = [Priority::High, Priority::Medium, Priority::Low, Priority::None];
    let recurrences = [
        Recurrence::None,
        Recurrence::Daily,
        Recurrence::Weekly,
        Recurrence::Monthly,
    ];

    let needed = TARGET - existing.len();
    let today = chrono::Local::now().date_naive();
    let seed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);

    for i in 0..needed {
        let pseudo = pseudo_random(seed.wrapping_add(i as u64));
        let p = priorities[(pseudo as usize) % priorities.len()];
        let r = recurrences[((pseudo >> 8) as usize) % recurrences.len()];
        let cat = &cats[(i) % cats.len()];

        // 마감일은 -7일 ~ +30일 사이로 분산.
        let offset = ((pseudo >> 16) as i64).rem_euclid(38) - 7;
        let due: Option<NaiveDate> = if (pseudo >> 24).is_multiple_of(4) {
            None
        } else {
            Some(today + Duration::days(offset))
        };

        let form = TodoFormData {
            title: format!("벤치마크 할일 #{:04}", existing.len() + i + 1),
            note: String::new(),
            category_id: Some(cat.id.clone()),
            priority: p,
            due_date: due,
            recurrence: r,
            tags: Vec::new(),
        };
        todo_repo::create_todo(&mut conn, &form)?;
    }

    let final_count = todo_repo::list_todos(&conn)?.len();
    println!("Seeded {final_count} todos at {}", db_path.display());
    Ok(())
}

/// 외부 의존 없이 작은 PRNG (xorshift). 시드 데이터 분포만 만들면 충분.
fn pseudo_random(mut x: u64) -> u64 {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}
