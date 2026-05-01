# MyTodo 내부 API 사용자 가이드

> 본 문서는 MyTodo 코드베이스를 확장하거나 mytodo 라이브러리 크레이트를 임베드하려는 **개발자**를 대상으로 합니다.
> 최종 사용자용 가이드는 [`user-guide.md`](user-guide.md) 참고.

---

## 1. 시작하기

### 1.1 라이브러리 크레이트로 임베드

```toml
# 다른 프로젝트의 Cargo.toml
[dependencies]
mytodo = { path = "../MyToDo/mytodo" }
rusqlite = { version = "0.32", features = ["bundled", "chrono"] }
chrono = "0.4"
```

### 1.2 첫 호출 — 빈 DB 에 todo 만들기

```rust
use mytodo::db::{self, todo_repo, category_repo};
use mytodo::models::{Priority, Recurrence, TodoFormData};

fn main() -> mytodo::db::Result<()> {
    // 1. 메모리 DB + 마이그레이션
    let mut conn = rusqlite::Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    db::migrations::run(&mut conn)?;

    // 2. 카테고리 시드
    let work = category_repo::create_category(&conn, "업무", "#6366f1")?;

    // 3. 새 todo
    let form = TodoFormData {
        title: "프로젝트 A 기획서 작성".into(),
        note: "1분기 목표 포함".into(),
        category_id: Some(work.id.clone()),
        priority: Priority::High,
        due_date: Some(chrono::Local::now().date_naive() + chrono::Duration::days(2)),
        recurrence: Recurrence::None,
        tags: vec!["기획".into()],
    };
    let created = todo_repo::create_todo(&mut conn, &form)?;
    println!("생성: {} ({})", created.title, created.id);

    // 4. 전체 조회
    let all = todo_repo::list_todos(&conn)?;
    assert_eq!(all.len(), 1);
    Ok(())
}
```

### 1.3 프로덕션 DB 경로 열기

```rust
use mytodo::{db, util};

let path = util::paths::db_path();   // ~/AppData/.../mytodo.db (OS 별 자동)
let mut conn = db::connection::open(&path)?;     // WAL + foreign_keys 자동
db::migrations::run(&mut conn)?;
```

---

## 2. 전형 시나리오

### 2.1 할일 라이프사이클 (생성 → 완료 → 통계)

```rust
use mytodo::{db::*, models::*};

let form = TodoFormData { title: "운동하기".into(), ..Default::default() };
let t = todo_repo::create_todo(&mut conn, &form)?;

// 완료 처리
todo_repo::toggle_todo(&mut conn, &t.id)?;

// 다시 진행중으로 되돌리기 (양방향 토글)
todo_repo::toggle_todo(&mut conn, &t.id)?;

let stats = stats_repo::compute_stats(&conn)?;
println!("today_done={}, streak={}", stats.today_done, stats.streak);
```

### 2.2 반복 일정 자동 재생성

```rust
let form = TodoFormData {
    title: "주간 보고".into(),
    due_date: Some(chrono::Local::now().date_naive()),
    recurrence: Recurrence::Weekly,
    ..Default::default()
};
let t = todo_repo::create_todo(&mut conn, &form)?;

todo_repo::toggle_todo(&mut conn, &t.id)?;     // 완료
let all = todo_repo::list_todos(&conn)?;
// all.len() == 2 — 원본(done) + 다음주 due_date 의 새 인스턴스(pending)
```

### 2.3 카테고리 삭제 시 todos 보존

```rust
let cat = category_repo::create_category(&conn, "임시", "#999999")?;
let t = todo_repo::create_todo(&mut conn, &TodoFormData {
    title: "X".into(),
    category_id: Some(cat.id.clone()),
    ..Default::default()
})?;

category_repo::delete_category(&conn, &cat.id)?;
let after = todo_repo::fetch_one(&conn, &t.id)?;
assert!(after.category_id.is_none());          // FK SET NULL 작동
```

### 2.4 JSON 백업 / 복원

```rust
use mytodo::services::{export_json, import_json};
use import_json::ImportMode;

// 백업
let payload = export_json::build(&conn)?;
let json = export_json::to_pretty_json(&payload).unwrap();
std::fs::write("backup.json", &json)?;

// 복원 (덮어쓰기)
let json = std::fs::read_to_string("backup.json")?;
let summary = import_json::import(&mut conn, &json, ImportMode::Overwrite)?;
println!("복원 완료: 카테고리 {}, 할일 {}", summary.categories_imported, summary.todos_imported);
```

### 2.5 드래그앤드롭 결과 반영

```rust
// UI 측 ListResult.reorder = Some(vec![id_C, id_A, id_B])
todo_repo::update_sort_order(&mut conn, &order)?;
// list_todos() 가 다음번부터 새 sort_order 반영해 정렬
```

---

## 3. 에러 처리

| `DbError` variant | 의미 | 권장 대처 |
|-------------------|------|-----------|
| `Connection(_)` | SQLite I/O 실패 (디스크 풀, 권한, 락) | UI 토스트 표시 + 재시도 / 백업 안내 |
| `Migration(_)` | 마이그레이션 적용 실패 | 앱 시작 실패로 처리, DB 파일 백업 후 재설치 권장 |
| `NotFound(id)` | 주어진 id 가 DB 에 없음 | 화면 새로고침 (`reload_todos`) — UI 가 stale 한 상태 |
| `Validation(msg)` | 입력값/JSON payload 부적합 | UI 측에서 사전 검증 강화. JSON import 시 사용자에게 메시지 노출 |

```rust
match todo_repo::update_todo(&mut conn, &id, &form) {
    Ok(t) => state.todos = todo_repo::list_todos(&conn)?, 
    Err(DbError::NotFound(_)) => state.toast = Some(Toast::error("이미 삭제된 항목입니다")),
    Err(e) => state.toast = Some(Toast::error(e.to_string())),
}
```

모든 메시지는 한국어이므로 `Display` 구현을 그대로 사용자에게 노출해도 안전합니다.

---

## 4. UI 위젯에서 호출하지 마세요

CLAUDE.md 의 invariant 로 명시된 사항: **위젯 함수(`ui::*::show`)는 `Connection` 을 받지 않습니다.** 액션 enum 을 반환하고 호출 측(`app.rs::dispatch_*`)이 repo 함수를 호출합니다.

이유:
- 위젯이 단위 테스트 가능 (egui 의 `egui_kittest` 등으로 mock 없이)
- 다중 모달이 동시에 같은 todo 를 갱신하는 race 를 발생시키지 않음
- 낙관적 업데이트 ↔ DB 결과 동기화를 한 곳(`handle_toggle`)에서만 관리

---

## 5. 자주 묻는 질문

**Q. async/await 가 없는데 UI 가 멈추지 않나요?**
A. 모든 SQLite 쿼리가 1ms 미만이라 60fps 유지에 영향 없습니다. JSON import/export 등 무거운 작업만 `std::thread::spawn` + `mpsc::channel` 분리를 권장합니다 (현재 코드는 동기 — Phase 1 의도적 단순화).

**Q. 멀티스레드에서 호출 가능한가요?**
A. SQLite 자체는 thread-safe 빌드(`bundled`)지만, `Connection` 은 `!Send`. 워커 스레드 사용 시 워커 별 `Connection` 을 새로 열거나 호출자가 `Mutex<Connection>` 으로 보호하세요.

**Q. 트랜잭션 격리를 직접 제어할 수 있나요?**
A. `rusqlite::Connection` 을 노출하므로 `conn.transaction_with_behavior(TransactionBehavior::Immediate)` 등 자유롭게 사용 가능. 단 repo 함수가 내부적으로 transaction 을 시작/종료하므로 외부 트랜잭션과 중첩하면 nested transaction 에러가 납니다.

**Q. 한국어 외 다른 언어로 에러 메시지를 받을 수 있나요?**
A. 현재 `DbError::Display` 가 한국어로 하드코딩. 다국어가 필요하면 `Display` 구현 대신 variant 자체를 매칭해 호출 측에서 i18n 적용을 권장.

**Q. 시각 정보의 타임존은요?**
A. DB 저장은 UTC, UI 렌더링은 `chrono::Local`. `Stats::compute_stats` 의 today/streak 도 로컬 캘린더 기준이라 사용자 자정에 정확히 회전합니다.

---

## 6. 참고

- 도메인 타입 / 함수 시그니처 전체: [`api-design.md`](api-design.md)
- DB 스키마: [`database-design.md`](database-design.md)
- 시스템 흐름: [`sequence-diagrams.md`](sequence-diagrams.md), [`system-architecture.md`](system-architecture.md)
- 스킬 / 단축키 등 최종 사용자 안내: [`user-guide.md`](user-guide.md)
