# MyTodo API 설계 문서

> 본 프로젝트는 **순수 Rust 데스크탑 앱(eframe/egui)** 으로 HTTP API 가 없습니다.
> "API" = `mytodo::db::*_repo` 모듈이 노출하는 **공개 Rust 함수 표면**.
> 모든 호출은 동일 프로세스 내 동기 함수 호출이며 IPC 가 없습니다.

대상 독자: MyTodo 코드베이스를 확장하는 개발자.

---

## 1. 공통 사항

| 항목 | 내용 |
|------|------|
| 모듈 경로 | `mytodo::db` (라이브러리 크레이트 `mytodo`) |
| 트랜잭션 | 다중 쓰기는 모두 `Connection::transaction()` + `tx.commit()` |
| 에러 타입 | `mytodo::db::DbError` (`#[derive(thiserror::Error)]`) |
| 결과 타입 | `mytodo::db::Result<T>` = `std::result::Result<T, DbError>` |
| 동시성 | 단일 사용자 SQLite, 단일 `Connection`. 멀티스레드 사용 시 호출자가 `Mutex` 책임 |
| 시각 | 모든 `DateTime<Utc>` (UTC). 로컬 표시는 호출자가 `with_timezone(&Local)` |
| 식별자 | `String` 형식의 UUID v4 (`uuid::Uuid::new_v4().to_string()`) |

### 1.1 인증/인가
없음. 단일 사용자 로컬 앱이며, OS 사용자 계정의 `directories::ProjectDirs::data_dir()` 권한이 곧 인가.

### 1.2 에러 분류
```rust
pub enum DbError {
    Connection(rusqlite::Error),         // SQLite I/O 실패
    Migration(rusqlite_migration::Error), // 스키마 적용 실패
    NotFound(String),                     // 주어진 id 가 없음
    Validation(String),                   // 입력값 부적합
}
```

---

## 2. `db::todo_repo`

`mytodo/src/db/todo_repo.rs`. 할일 + 서브태스크 라이프사이클.

### 2.1 `list_todos`
```rust
pub fn list_todos(conn: &Connection) -> Result<Vec<Todo>>;
```
- todos LEFT JOIN subtasks LEFT JOIN todo_tags JOIN tags 단일 쿼리.
- 결과 정렬: `ORDER BY t.sort_order ASC, t.created_at ASC, s.sort_order ASC`.
- 각 `Todo` 의 `subtasks: Vec<Subtask>`, `tags: Vec<String>` 채워짐.
- 빈 DB → `Ok(vec![])`.

### 2.2 `fetch_one`
```rust
pub fn fetch_one(conn: &Connection, id: &str) -> Result<Todo>;
```
- 단일 todo 재조회. 미존재 시 `Err(DbError::NotFound(id.into()))`.

### 2.3 `create_todo`
```rust
pub fn create_todo(conn: &mut Connection, form: &TodoFormData) -> Result<Todo>;
```
- 새 UUID v4 발급. `created_at = updated_at = Utc::now()`.
- 트랜잭션 안에서 `INSERT INTO todos`, `set_todo_tags(...)`.
- 반환: 재조회한 `Todo` (서브태스크는 없음).

### 2.4 `update_todo`
```rust
pub fn update_todo(conn: &mut Connection, id: &str, form: &TodoFormData) -> Result<Todo>;
```
- `updated_at` 자동 갱신, 영향 row 0 → `Err(NotFound)`.
- `form.tags` 로 `todo_tags` 동기화 (DELETE + INSERT).

### 2.5 `delete_todo`
```rust
pub fn delete_todo(conn: &Connection, id: &str) -> Result<()>;
```
- `subtasks` / `todo_tags` 는 FK CASCADE 로 자동 삭제.

### 2.6 `toggle_todo`
```rust
pub fn toggle_todo(conn: &mut Connection, id: &str) -> Result<Todo>;
```
- `pending → done`: `done_at = NOW()`, `status = 'done'`. 반복일정이 None 이 아니면 `services::recurrence::next` 로 다음 due_date 계산 후 새 todo 트랜잭션 INSERT.
- `done → pending`: `done_at = NULL`, `status = 'pending'`.
- 반환: 재조회한 `Todo` (원본 행).

### 2.7 `delete_done`
```rust
pub fn delete_done(conn: &Connection) -> Result<usize>;
```
- `DELETE FROM todos WHERE status = 'done'`. 영향 row 수 반환.

### 2.8 정렬 일괄 갱신
```rust
pub fn update_sort_order(conn: &mut Connection, ordered_ids: &[String]) -> Result<()>;
```
- 단일 트랜잭션으로 `sort_order = idx` 일괄 UPDATE. 드래그앤드롭 결과 반영.

---

## 3. `db::subtask_repo`

```rust
pub fn add_subtask(conn: &Connection, todo_id: &str, title: &str) -> Result<Subtask>;
pub fn toggle_subtask(conn: &Connection, subtask_id: &str) -> Result<()>;
pub fn delete_subtask(conn: &Connection, subtask_id: &str) -> Result<()>;
```
- `add_subtask`: 새 UUID, `done=false`, `sort_order` 는 같은 todo 내 max+1.
- `toggle_subtask`: `done` 컬럼 0/1 토글.
- `delete_subtask`: 단순 DELETE.

---

## 4. `db::category_repo`

```rust
pub fn list_categories(conn: &Connection) -> Result<Vec<Category>>;
pub fn create_category(conn: &Connection, name: &str, color: &str) -> Result<Category>;
pub fn update_category(conn: &Connection, id: &str, name: &str, color: &str) -> Result<Category>;
pub fn delete_category(conn: &Connection, id: &str) -> Result<()>;
```
- `color` 형식: `"#RRGGBB"` 6자리 헥사. 검증 안 함 (UI 에서만 8색 팔레트로 제한).
- `delete_category`: FK SET NULL 로 연결된 todos 의 `category_id` 가 NULL 처리됨 (todos 자체는 보존).

---

## 5. `db::tag_repo`

```rust
pub fn list_tags(conn: &Connection) -> Result<Vec<String>>;
pub fn ensure_tag(conn: &Connection, name: &str) -> Result<String>;
pub fn set_todo_tags(conn: &Connection, todo_id: &str, tags: &[String]) -> Result<()>;
```
- `ensure_tag`: `INSERT OR IGNORE` 후 id 반환. 중복 방지는 `tags.name UNIQUE` 제약.
- `set_todo_tags`: 트랜잭션 — `DELETE FROM todo_tags WHERE todo_id=?` → 각 태그 `ensure_tag` → `INSERT INTO todo_tags`.
- 태그 이름 정규화는 호출자(`todo_modal.rs`) 책임 (lowercase + trim).

---

## 6. `db::stats_repo`

```rust
pub fn compute_stats(conn: &Connection) -> Result<Stats>;
```
- 단일 호출로 `total / done / today_total / today_done / streak / by_category` 모두 계산.
- 기준 날짜: `chrono::Local::now().date_naive()` (사용자 로컬 캘린더).
- streak: `done_at::date` 의 distinct 행을 내림차순으로 가져와 Rust 측에서 today 부터 거꾸로 walk. today 가 비었으면 yesterday 부터 시작.
- `by_category`: `category_id` 가 NULL 인 todos 는 집계에서 제외.

---

## 7. `services` 레이어 (도메인 로직)

### 7.1 `services::recurrence`
```rust
pub fn next(due: NaiveDate, recurrence: Recurrence) -> Option<NaiveDate>;
```
- `None` → `None`. `Daily` → `due+1day`. `Weekly` → `due+7days`. `Monthly` → 같은 day-of-month, 짧은 달이면 마지막 날로 클램프 (Jan 31 → Feb 28/29).

### 7.2 `services::export_json`
```rust
pub const VERSION: u32 = 1;

pub fn build(conn: &Connection) -> Result<ExportPayload>;
pub fn to_pretty_json(payload: &ExportPayload) -> serde_json::Result<String>;
```
- `ExportPayload { version, exported_at, categories, todos }`.

### 7.3 `services::import_json`
```rust
pub enum ImportMode { Merge, Overwrite }
pub fn import(conn: &mut Connection, json: &str, mode: ImportMode) -> Result<ImportSummary>;
```
- `payload.version != 1` → `Err(Validation)`.
- `Merge`: id upsert.  `Overwrite`: 트랜잭션 내 `DELETE FROM todos; DELETE FROM categories;` 후 신규 INSERT (FK CASCADE 가 children 청소).

### 7.4 `services::export_csv`
```rust
pub const HEADER: &[&str] = &[/* 12 columns */];
pub fn build(conn: &Connection) -> Result<Vec<u8>>;  // UTF-8 BOM 포함
```
- 컬럼: id, title, note, category(name), priority, status, due_date, recurrence, tags(파이프 join), created_at, updated_at, done_at.

---

## 8. UI 액션 enum 표면

UI 위젯은 DB·mut state 에 직접 접근하지 않고 액션 enum 을 반환합니다. 호출 측(`app.rs::dispatch_*`) 이 라우팅 책임을 가집니다.

| 발신 위젯 | 액션 enum | 주요 variant |
|-----------|-----------|--------------|
| `ui::toolbar` | `ToolbarAction` | `SearchChanged(String)`, `SortChanged(SortBy)`, `PriorityFilterChanged`, `DueFilterChanged`, `ToggleDark`, `ExportRequested`, `ExportCsvRequested`, `ImportRequested`, `OpenAddModal` |
| `ui::sidebar` | `SidebarAction` | `SwitchTab(Tab)`, `SelectCategory(Option<String>)`, `OpenAddCategory`, `EditCategory(Category)`, `DeleteCategory(String)`, `ToggleStatsPanel` |
| `ui::tabs` | `TabsAction` | `SwitchTab(Tab)`, `ClearCategory`, `DeleteDone` |
| `ui::todo_card` | `CardAction` | `Toggle`, `Edit`, `Delete`, `ToggleExpand`, `ToggleSubtask(String)`, `AddSubtask(String)`, `DeleteSubtask(String)` |
| `ui::todo_list` | `ListResult` | `actions: Vec<(id, CardAction)>`, `reorder: Option<Vec<String>>` |
| `ui::todo_modal` | `ModalAction` | `Save(TodoFormData)`, `Cancel` |
| `ui::category_modal` | `CategoryModalAction` | `Save{name, color}`, `Delete`, `Cancel` |
| `ui::onboarding_modal` | `OnboardingAction` | `Dismiss` |
| `tray` | `TrayEvent` | `ShowWindow`, `QuickAdd`, `Quit` |

---

## 9. 도메인 타입 요약

```rust
pub enum Priority   { High, Medium, Low, None }
pub enum Status     { Pending, Done }
pub enum Recurrence { None, Daily, Weekly, Monthly }

pub struct Todo {
    pub id: String, pub title: String, pub note: String,
    pub category_id: Option<String>,
    pub priority: Priority, pub status: Status,
    pub due_date: Option<NaiveDate>,
    pub recurrence: Recurrence,
    pub sort_order: i32,
    pub subtasks: Vec<Subtask>, pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub done_at: Option<DateTime<Utc>>,
}

pub struct Subtask { pub id, todo_id, title: String, pub done: bool, pub sort_order: i32 }
pub struct Category { pub id, name, color: String, pub sort_order: i32, pub created_at }
pub struct TodoFormData { /* 입력용 부분집합 */ }
```

세부 정의: `mytodo::models::{todo, category, stats}` 모듈.

---

## 10. 페이지네이션 / 레이트리밋

**없음**. 단일 사용자 / 로컬 / 1k todos 가 PRD §4 의 상한이며, 현재 모든 쿼리가 in-memory 정렬·필터로 서브-1ms. 페이지네이션은 의도적으로 추가하지 않았습니다.

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
