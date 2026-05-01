# TRD: MyTodo 데스크탑 앱 기술 설계서

> 참조 문서: PRD v2.1, MyTodo.jsx (UI 프로토타입 — 레이아웃·색상 참고용)
> 작성일: 2026-04-30 | 갱신: 2026-05-02 | 버전: v2.1 (구현 완료 반영)

---

## 1. 시스템 아키텍처

```
┌─────────────────────────────────────────────────────────┐
│           MyTodo (single Rust binary, native)           │
│                                                         │
│   ┌─────────────────────────────────────────────────┐   │
│   │              eframe / egui (UI)                 │   │
│   │  TopBar │ SidePanel │ CentralPanel │ Modal      │   │
│   └─────────────────────┬───────────────────────────┘   │
│                         │ direct fn call                │
│   ┌─────────────────────▼───────────────────────────┐   │
│   │            AppState (struct)                    │   │
│   │  todos · categories · filters · ui flags        │   │
│   └─────────────────────┬───────────────────────────┘   │
│                         │ direct fn call                │
│   ┌─────────────────────▼───────────────────────────┐   │
│   │       db::repo  (CRUD over rusqlite)            │   │
│   │  todos · categories · subtasks · tags           │   │
│   └─────────────────────┬───────────────────────────┘   │
│                         │                               │
│   ┌─────────────────────▼───────────────────────────┐   │
│   │  SQLite file  (~/AppData/.../mytodo.db, WAL)    │   │
│   └─────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────┘
```

> Tauri의 frontend↔backend IPC, React 가상 DOM, Zustand 상태 동기화 같은
> 중간 레이어가 전부 사라진다. UI → 상태 → DB 가 모두 같은 프로세스 내
> 일반 Rust 함수 호출.

### 1.1 데이터 흐름

```
[사용자 입력 (egui Response)]
    → [AppState 메서드 호출 (mut self)]
        → [db::repo::create_todo(&conn, ...) ]
            → [SQLite write (트랜잭션)]
        ← [Result<Todo, DbError>]
    ← [AppState.todos Vec 갱신]
[다음 프레임 ctx.request_repaint() → UI 자동 반영]
```

### 1.2 스레딩 모델

- **Phase 1**: DB I/O는 UI 스레드에서 동기 호출. 로컬 SQLite는 단건 쿼리가 1ms 미만이라 60fps 유지에 영향 없음.
- **Phase 2**: 무거운 작업(JSON export/import, 1k+ todos 일괄 마이그레이션)만 `std::thread::spawn` + `mpsc::channel` 패턴으로 분리. UI 측은 `tokio::sync::mpsc` 대신 `std::sync::mpsc::Receiver`를 매 프레임 `try_recv()` 폴링.
- 외부 비동기 런타임 (tokio/async-std) 도입하지 않는다. async가 없으면 `eframe::App` 인터페이스가 동기로 떨어지고, 코드가 단순해진다.

---

## 2. 프로젝트 구조

```
mytodo/
├── Cargo.toml
├── Cargo.lock
├── build.rs                       # Windows: winres로 .exe에 아이콘 임베드
├── INSTALL.md                     # 사용자 설치/실행 가이드
├── wix/
│   └── main.wxs                   # cargo-wix .msi 빌드 정의 (UTF-8, ko-kr)
├── scripts/
│   ├── dev/start-dev.{bat,sh}     # 디버그 실행 + 트레이싱
│   ├── build/build.{bat,sh}       # release 빌드
│   └── installer/build-installer.{bat,sh} + installer-config.md
├── assets/
│   ├── fonts/
│   │   └── Pretendard-Regular.otf # OFL-1.1, 1.5 MB, include_bytes! 임베드
│   └── icons/
│       ├── icon.ico               # Windows (16/32/48/256 멀티)
│       ├── icon.icns              # macOS
│       ├── icon-512.png · icon-1024.png
│       └── icon.svg               # 마스터
├── migrations/
│   └── 001_init.sql               # rusqlite_migration::M::up(include_str!())
├── src/
│   ├── main.rs                    # eframe::run_native + Pretendard 폰트 임베드
│   ├── lib.rs                     # 통합 테스트가 import 하는 진입점
│   ├── app.rs                     # MyTodoApp impl eframe::App + dispatch_*
│   ├── state.rs                   # AppState + Tab/SortBy/DueFilter/PriorityFilter/...
│   ├── theme.rs                   # Visuals + TextStyle 맵 + 패널 frame 헬퍼 + 토큰
│   ├── shortcuts.rs               # Ctrl+N / Ctrl+F / Ctrl+S / Esc
│   ├── tray.rs                    # tray-icon — Quick Add / Show / Quit
│   ├── db/
│   │   ├── mod.rs                 # DbError + Result 타입
│   │   ├── connection.rs          # open() + apply_pragmas() (WAL + FK)
│   │   ├── migrations.rs          # rusqlite_migration::Migrations
│   │   ├── todo_repo.rs           # todos CRUD + 토글 + recurrence 시드 + sort_order
│   │   ├── category_repo.rs       # categories CRUD
│   │   ├── subtask_repo.rs        # subtasks CRUD
│   │   ├── tag_repo.rs            # list_tags / ensure_tag / set_todo_tags
│   │   └── stats_repo.rs          # compute_stats — 단일 호출로 모든 집계
│   ├── models/
│   │   ├── mod.rs
│   │   ├── todo.rs                # Todo, Subtask, Priority, Status, Recurrence, TodoFormData
│   │   ├── category.rs
│   │   └── stats.rs
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── sidebar.rs · toolbar.rs · tabs.rs
│   │   ├── todo_list.rs · todo_card.rs · todo_modal.rs
│   │   ├── category_modal.rs · onboarding_modal.rs
│   │   ├── stats_panel.rs · empty_state.rs
│   │   └── widgets/
│   │       ├── badge.rs · progress_bar.rs · color_dot.rs
│   ├── services/
│   │   ├── mod.rs
│   │   ├── recurrence.rs          # next + default_occurrences + generate_occurrences + occurrence_label
│   │   ├── export_json.rs · export_csv.rs · import_json.rs
│   └── util/
│       ├── mod.rs · date.rs · id.rs · paths.rs
├── tests/                         # 모두 in-memory rusqlite 사용
│   ├── repo_smoke.rs              # CRUD + cascade + 서브태스크 시드 (17건)
│   ├── recurrence_smoke.rs        # next/generate/label (14건)
│   ├── stats_smoke.rs             # 집계 + streak (6건)
│   ├── export_smoke.rs            # JSON round-trip (1건)
│   └── integration_flow.rs        # 시나리오 통합 (1건)
└── examples/
    └── seed_1k.rs                 # 1k todos 시드 → 60fps 검증용
```

> 합계 6 카고 테스트 모듈 + 9 lib 단위 테스트 = **48 passing**.

---

## 3. 도메인 타입 정의 (Rust)

```rust
// src/models/todo.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority { High, Medium, Low, None }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status { Pending, Done }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recurrence { None, Daily, Weekly, Monthly }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subtask {
    pub id:         String,
    pub todo_id:    String,
    pub title:      String,
    pub done:       bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Todo {
    pub id:          String,           // UUID v4
    pub title:       String,
    pub note:        String,
    pub category_id: Option<String>,
    pub priority:    Priority,
    pub status:      Status,
    pub due_date:    Option<chrono::NaiveDate>,
    pub recurrence:  Recurrence,
    pub sort_order:  i32,
    pub subtasks:    Vec<Subtask>,
    pub tags:        Vec<String>,
    pub created_at:  chrono::DateTime<chrono::Utc>,
    pub updated_at:  chrono::DateTime<chrono::Utc>,
    pub done_at:     Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Default)]
pub struct TodoFormData {
    pub title:       String,
    pub note:        String,
    pub category_id: Option<String>,
    pub priority:    Priority,
    pub due_date:    Option<chrono::NaiveDate>,
    pub recurrence:  Recurrence,
    pub tags:        Vec<String>,    // 모달에서 입력된 태그 이름들
}
```

```rust
// src/models/category.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id:         String,
    pub name:       String,
    pub color:      String,            // "#RRGGBB"
    pub sort_order: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}
```

```rust
// src/models/stats.rs
#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub total:        u32,
    pub done:         u32,
    pub today_total:  u32,
    pub today_done:   u32,
    pub streak:       u32,
    pub by_category:  Vec<CategoryStat>,
}

#[derive(Debug, Clone)]
pub struct CategoryStat {
    pub category_id: String,
    pub total:       u32,
    pub done:        u32,
}
```

---

## 4. 데이터 레포지토리 API (db::repo)

> Tauri 커맨드(invoke) 같은 IPC 레이어는 없다. 모든 함수는 `Connection`을
> 인자로 받는 일반 Rust 함수이며, UI 측에서 직접 호출한다.

### 4.1 todo_repo.rs

```rust
pub fn list_todos(conn: &Connection) -> Result<Vec<Todo>>;
    // todos LEFT JOIN subtasks LEFT JOIN todo_tags JOIN tags
    // 단일 쿼리로 가져온 뒤 메모리에서 그룹핑 (TODO_SELECT 상수 공유)

pub fn create_todo(conn: &mut Connection, form: &TodoFormData) -> Result<Todo>;
    // UUID v4, created_at/updated_at = Utc::now()
    // 1) INSERT todos
    // 2) form.tags 있으면 set_todo_tags 호출 (tag_repo)
    // 3) recurrence ≠ None && due_date.is_some() 이면 seed_recurrence_subtasks
    //    (트랜잭션 안에서 발생 일자별 Subtask 일괄 INSERT)
    // 4) fetch_one 으로 join 결과 반환
    // `&mut Connection` — 내부에서 트랜잭션을 잡으므로 mut.

pub fn update_todo(conn: &mut Connection, id: &str, form: &TodoFormData) -> Result<Todo>;
    // updated_at 자동 갱신, 미존재 → Err(NotFound)
    // tags 는 매번 완전 교체. 기존 서브태스크가 0개일 때만 시드 (사용자 수정분 보존).

pub fn delete_todo(conn: &Connection, id: &str) -> Result<()>;
    // FK ON DELETE CASCADE 로 subtasks/todo_tags 자동 삭제

pub fn toggle_todo(conn: &mut Connection, id: &str) -> Result<Todo>;
    // pending↔done 토글 (양방향), done_at NULL/NOW 갱신
    // Pending → Done 전이 시 recurrence ≠ None 이고 due_date 있으면
    //   services::recurrence::next 로 다음 인스턴스를 같은 트랜잭션 안에 INSERT.
    //   원본은 완료 상태 그대로 남고 새 row 가 pending 으로 추가됨.

pub fn delete_done(conn: &Connection) -> Result<usize>;
pub fn update_sort_order(conn: &mut Connection, ordered_ids: &[String]) -> Result<()>;
    // 트랜잭션으로 sort_order 일괄 갱신 (드래그앤드롭).
```

### 4.2 subtask_repo.rs

```rust
pub fn add_subtask(conn: &Connection, todo_id: &str, title: &str) -> Result<Subtask>;
    // sort_order = MAX+1 자동 부여
pub fn toggle_subtask(conn: &Connection, subtask_id: &str) -> Result<()>;
pub fn delete_subtask(conn: &Connection, subtask_id: &str) -> Result<()>;
```

### 4.3 category_repo.rs

```rust
pub fn list_categories(conn: &Connection) -> Result<Vec<Category>>;
pub fn create_category(conn: &Connection, name: &str, color: &str) -> Result<Category>;
pub fn update_category(conn: &Connection, id: &str, name: &str, color: &str) -> Result<Category>;
pub fn delete_category(conn: &Connection, id: &str) -> Result<()>;
    // FK ON DELETE SET NULL → todos.category_id 자동 NULL 처리
```

### 4.4 tag_repo.rs

```rust
pub fn list_tags(conn: &Connection) -> Result<Vec<String>>;        // 자동완성용 전체 태그 이름
pub fn ensure_tag(conn: &Connection, name: &str) -> Result<String>; // upsert 후 tag_id 반환
pub fn set_todo_tags(conn: &mut Connection, todo_id: &str, names: &[String]) -> Result<()>;
    // 기존 todo_tags 전체 삭제 → 새 이름들 ensure → todo_tags 재삽입 (트랜잭션)
```

### 4.5 stats_repo.rs

```rust
pub fn compute_stats(conn: &Connection) -> Result<Stats>;
    // 단일 호출로 (total/done, today, by_category, streak) 모두 계산.
    // streak: done_at::date 의 연속성을 SQL 윈도우 서브쿼리로 계산.
```

### 4.6 에러 타입

```rust
// src/db/mod.rs
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("연결 실패: {0}")]
    Connection(#[from] rusqlite::Error),
    #[error("마이그레이션 실패: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("항목을 찾을 수 없습니다: id={0}")]
    NotFound(String),
    #[error("입력값이 잘못되었습니다: {0}")]
    Validation(String),
}

pub type Result<T> = std::result::Result<T, DbError>;
```

---

## 5. SQLite 스키마 (마이그레이션)

```sql
-- migrations/001_init.sql
-- rusqlite_migration::Migrations 가 build 시 include_str! 로 임베드

-- PRAGMAs는 마이그레이션이 아니라 connection.rs 의 open() 직후 적용
-- (PRAGMA journal_mode = WAL, PRAGMA foreign_keys = ON)

CREATE TABLE IF NOT EXISTS categories (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  color      TEXT NOT NULL DEFAULT '#6366f1',
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS todos (
  id          TEXT PRIMARY KEY,
  title       TEXT NOT NULL,
  note        TEXT NOT NULL DEFAULT '',
  category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
  priority    TEXT NOT NULL DEFAULT 'none'
                CHECK(priority IN ('high','medium','low','none')),
  status      TEXT NOT NULL DEFAULT 'pending'
                CHECK(status IN ('pending','done')),
  due_date    TEXT,
  recurrence  TEXT NOT NULL DEFAULT 'none'
                CHECK(recurrence IN ('none','daily','weekly','monthly')),
  sort_order  INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  done_at     TEXT
);

CREATE TABLE IF NOT EXISTS subtasks (
  id         TEXT PRIMARY KEY,
  todo_id    TEXT NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
  title      TEXT NOT NULL,
  done       INTEGER NOT NULL DEFAULT 0,
  sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
  id   TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS todo_tags (
  todo_id TEXT NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
  tag_id  TEXT NOT NULL REFERENCES tags(id)  ON DELETE CASCADE,
  PRIMARY KEY (todo_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_todos_status      ON todos(status);
CREATE INDEX IF NOT EXISTS idx_todos_category_id ON todos(category_id);
CREATE INDEX IF NOT EXISTS idx_todos_due_date    ON todos(due_date);
CREATE INDEX IF NOT EXISTS idx_subtasks_todo_id  ON subtasks(todo_id);
```

---

## 6. 애플리케이션 상태 (Zustand 대체)

immediate-mode UI에서는 store가 필요 없다. 모든 상태가 `MyTodoApp` 안의
`AppState` struct 한 곳에 모인다. egui의 `Context`는 매 프레임 자체적으로
`&mut AppState` 를 들고 다니며 위젯을 그린다.

```rust
// src/app.rs
pub struct MyTodoApp {
    conn:  rusqlite::Connection,    // 단일 연결 (단일 사용자 SQLite는 충분)
    state: AppState,
}

impl eframe::App for MyTodoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::shortcuts::handle(ctx, &mut self.state);
        crate::theme::apply(ctx, self.state.dark_mode);

        egui::TopBottomPanel::top("toolbar")
            .show(ctx, |ui| ui::toolbar::show(ui, &mut self.state, &self.conn));

        egui::SidePanel::left("sidebar")
            .show(ctx, |ui| ui::sidebar::show(ui, &mut self.state, &self.conn));

        egui::CentralPanel::default()
            .show(ctx, |ui| ui::todo_list::show(ui, &mut self.state, &self.conn));

        if self.state.modal.is_open() {
            ui::todo_modal::show(ctx, &mut self.state, &self.conn);
        }
    }
}
```

```rust
// src/state.rs
pub struct AppState {
    // 데이터 캐시 (DB의 in-memory mirror)
    pub todos:      Vec<Todo>,
    pub categories: Vec<Category>,
    pub stats:      Stats,
    pub all_tags:   Vec<String>,               // 자동완성용

    // 필터 / 정렬 / 검색
    pub active_tab:      Tab,                  // All | Pending | Done
    pub selected_cat_id: Option<String>,
    pub search:          String,
    pub sort_by:         SortBy,               // Created | DueDate | Priority | Title
    pub filter_priority: PriorityFilter,       // All | One(Priority)
    pub filter_due:      DueFilter,            // All | Today | ThisWeek | Overdue | NoDue | Future

    // UI flags
    pub dark_mode:        bool,
    pub focus_search:     bool,                // Ctrl+F 시 다음 프레임 포커스 부여
    pub expanded:         std::collections::HashSet<String>,  // 펼쳐진 todo id
    pub modal:            ModalState,          // Closed | Add | Edit(Todo)
    pub category_modal:   CategoryModalState,  // Closed | Add | Edit(Category)
    pub stats_panel_open: bool,
    pub toast:            Option<Toast>,       // Info | Success | Error + expires_at

    // export / import / 트레이 / 온보딩
    pub export_requested:      bool,           // Ctrl+S 또는 메뉴 → 다음 프레임에 rfd 다이얼로그
    pub export_csv_requested:  bool,
    pub import_requested:      bool,
    pub import_confirm:        ImportConfirmState,  // Hidden | Pending(path)
    pub onboarded:             bool,           // eframe persistence 로 보존
    pub onboarding_modal_open: bool,
    pub minimize_to_tray:      bool,           // 트레이 → 창 닫기 시 종료 vs 최소화
    pub force_quit:            bool,

    // 임시 폼 버퍼
    pub form_buffer:         TodoFormData,
    pub category_form_name:  String,
    pub category_form_color: String,
    pub tag_input:           String,           // 모달 안의 태그 입력 진행분
}
```

`Tab` / `SortBy` / `PriorityFilter` 는 단순 enum. `DueFilter` 는:

```rust
pub enum DueFilter { All, Today, ThisWeek, Overdue, NoDue, Future }
```

각 variant 는 `state.visible_todos()` 의 `.filter(...)` 안에서 `chrono::Local::now()` 와 `t.due_date` 를 비교해 적용된다.

### 6.1 필터/정렬 로직

```rust
// src/state.rs
impl AppState {
    /// 매 프레임 호출. todos 가 작으면 캐시 안 해도 60fps 유지됨.
    /// 1k 항목 이상이면 RefCell<Vec<usize>> 인덱스 캐시 + dirty flag 도입.
    pub fn visible_todos(&self) -> impl Iterator<Item = &Todo> + '_ {
        let q = self.search.trim().to_lowercase();
        self.todos.iter()
            .filter(move |t| match self.active_tab {
                Tab::All     => true,
                Tab::Pending => t.status == Status::Pending,
                Tab::Done    => t.status == Status::Done,
            })
            .filter(move |t| self.selected_cat_id
                .as_deref()
                .map_or(true, |c| t.category_id.as_deref() == Some(c)))
            .filter(move |t| match self.filter_priority {
                PriorityFilter::All     => true,
                PriorityFilter::One(p)  => t.priority == p,
            })
            .filter(move |t| q.is_empty()
                || t.title.to_lowercase().contains(&q)
                || t.note.to_lowercase().contains(&q))
    }
}
```

정렬은 `state.todos` 자체를 정렬하지 않고, 화면 그릴 때 `Vec<&Todo>`를
한 번 모은 뒤 `sort_by`에 따라 비교 함수를 바꿔 정렬한다. 원본 순서
(`sort_order`) 유지가 가능해진다.

---

## 7. 핵심 UI 위젯 명세

### 7.1 TodoCard (`ui/todo_card.rs`)

```rust
pub fn show(
    ui:        &mut egui::Ui,
    todo:      &Todo,
    category:  Option<&Category>,
    expanded:  bool,
) -> CardAction;

pub enum CardAction {
    None,
    Toggle,
    Edit,
    Delete,
    ToggleExpand,
    ToggleSubtask(String),
    AddSubtask(String),
    DeleteSubtask(String),
}
```

`CardAction`을 반환하면 호출자가 `AppState` + `db::repo`를 통해 처리한다.
위젯 자체는 DB도 mut 상태도 모른다 → 테스트하기 쉽고 재사용성 높다.

> **카드 본체는 항상 vertical.** 호출 측 (todo_list) 이 드래그 핸들 ⋮⋮ 옆에
> 카드를 두기 위해 `ui.horizontal` 안에서 `show()` 를 호출하므로, 프레임
> 내부에서 `ui.vertical(|ui| { ... })` 로 명시 래핑해야 펼쳐진 서브태스크
> 행이 옆으로 흘러나가지 않는다. egui Frame 자식 ui 가 부모 레이아웃을
> 상속받기 때문.

D-day 표시 색상(util/date.rs):
- 오늘: `Color32::from_rgb(245, 158, 11)`
- 미래 (D-N): theme.text_muted
- 초과: `Color32::from_rgb(239, 68, 68)` + `⚠️`

### 7.2 TodoModal (`ui/todo_modal.rs`)

- `egui::Window::new()` + `.collapsible(false).resizable(false)` 로 모달처럼 동작
- 배경 어둡게: `ctx.layer_painter(LayerId::background())` 로 반투명 사각형
- `ui.text_edit_singleline(&mut state.form_buffer.title)` 가 빈 문자열일 때 저장 버튼 disabled
- `egui_extras::DatePickerButton` 으로 마감일 선택
- `Enter` → 저장, `Escape` → 닫기 (shortcuts.rs 가 처리)

### 7.3 Sidebar (`ui/sidebar.rs`)

- 상단: 전체/진행중/완료 네비 (선택 상태 = `Tab::All` 등 비교)
- 중단: 카테고리 목록. 각 행은 `ui.horizontal` 안에 ColorDot + 이름 + 카운트 Badge.
  카테고리 클릭 → `state.selected_cat_id = Some(cat.id)`
- 하단: 오늘 진행률 ProgressBar + Streak 🔥 N일

---

## 8. 낙관적 업데이트 전략

immediate-mode 환경에서는 "낙관적"의 의미가 살짝 다르다:

```rust
// 토글 처리 (todo_list.rs 안)
if let CardAction::Toggle = action {
    // 1. 메모리 즉시 반영
    if let Some(t) = state.todos.iter_mut().find(|t| t.id == todo_id) {
        let prev_status = t.status;
        t.status  = match t.status { Status::Pending => Status::Done, _ => Status::Pending };
        t.done_at = if t.status == Status::Done { Some(Utc::now()) } else { None };

        // 2. DB 동기 호출
        match db::repo::toggle_todo(conn, &todo_id) {
            Ok(updated) => *t = updated,                     // 서버 응답으로 확정
            Err(e) => {
                t.status  = prev_status;                     // 롤백
                t.done_at = None;
                state.toast = Some(Toast::error(e.to_string()));
            }
        }
    }
}
```

추가/수정/삭제는 DB 호출 후 결과로 메모리 갱신 (낙관 안 함). 사용자
체감상 DB 쓰기 1ms 미만이라 차이를 느끼지 못한다.

---

## 9. 데이터 영속성 및 안전성

| 항목 | 구현 |
|------|------|
| WAL 모드 | `conn.pragma_update(None, "journal_mode", "WAL")` (앱 시작 시) |
| 외래키 | `conn.pragma_update(None, "foreign_keys", "ON")` |
| 트랜잭션 | 다중 쓰기는 `conn.transaction()` 후 `tx.commit()` |
| DB 파일 경로 | `directories::ProjectDirs::from("dev", "mytodo", "MyTodo").data_dir().join("mytodo.db")` |
| 초기 마이그레이션 | `rusqlite_migration::Migrations::new(vec![M::up(include_str!("../migrations/001_init.sql"))])` |
| 백업 | JSON export 수동 백업, `mytodo.db` 파일 자체 복사도 가능 |
| 충돌 복구 | WAL 모드 → 비정상 종료 시 자동 복구 |

---

## 10. 테마 시스템

```rust
// src/theme.rs
pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };

    // 브랜드 색상 + 라운딩 8px (위젯 5종 + window/menu)
    visuals.selection.bg_fill = tokens::ACCENT;       // indigo-500 (99,102,241)
    visuals.hyperlink_color   = tokens::ACCENT;
    visuals.window_rounding   = egui::Rounding::same(8.0);

    if dark {
        visuals.panel_fill       = egui::Color32::from_rgb(17, 24, 39);  // gray-900
        visuals.window_fill      = egui::Color32::from_rgb(31, 41, 55);  // gray-800
        visuals.extreme_bg_color = egui::Color32::from_rgb(15, 23, 42);  // slate-900
        visuals.window_stroke    = Stroke::new(1.0, Color32::from_rgb(48, 54, 61));
    } else {
        visuals.panel_fill       = Color32::WHITE;
        visuals.window_fill      = Color32::WHITE;
        visuals.extreme_bg_color = Color32::from_rgb(248, 250, 252);
        visuals.window_stroke    = Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
    }
    ctx.set_visuals(visuals);

    // TextStyle 맵 — egui 기본 (Body 14 / Button 14 / Heading 18 / Mono 14 / Small 10)
    // 에서 +2 pt 일괄 상향. 라벨·버튼·기본 텍스트 자동 적용.
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading,   FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Body,      FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(16.0, FontFamily::Monospace)),
        (TextStyle::Button,    FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Small,     FontId::new(12.0, FontFamily::Proportional)),
    ].into();
    ctx.set_style(style);
}

// 패널 inner_margin 의 단일 진실 소스 — 한 곳만 바꾸면 전체 화면이 같은 비율로 숨 쉰다.
pub fn sidebar_frame(ctx: &Context) -> Frame; // 좌우 18 / 상하 16
pub fn toolbar_frame(ctx: &Context) -> Frame; // 좌우 24 / 상하 12
pub fn tabs_frame(ctx: &Context)    -> Frame; // 좌우 24 / 상하 8
pub fn central_frame(ctx: &Context) -> Frame; // 좌우 28 / 상하 18
pub const CARD_GAP_Y: f32 = 10.0;             // 카드 사이 세로 간격

pub mod tokens {
    pub const ACCENT:       Color32 = Color32::from_rgb(99, 102, 241);  // indigo-500
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(129, 140, 248); // indigo-400
    pub const DUE_TODAY:    Color32 = Color32::from_rgb(245, 158, 11);  // amber-500
    pub const DUE_OVERDUE:  Color32 = Color32::from_rgb(248, 113, 113); // red-400
    pub fn priority_dot(p: Priority) -> Color32;
    pub fn priority_fg(p: Priority)  -> Color32;
    pub fn priority_bg(p: Priority)  -> Color32; // 반투명 뱃지 배경
    pub fn priority_label(p: Priority) -> &'static str;
}
```

시스템 다크모드 감지 (앱 시작 시 1회):

```rust
// main.rs
let initial_dark = matches!(dark_light::detect(), dark_light::Mode::Dark);
```

폰트 (한글) — **Pretendard-Regular.otf (OFL-1.1)** 컴파일 타임 임베드:

```rust
// main.rs::install_korean_font()
const KOREAN_FONT: &[u8] =
    include_bytes!("../assets/fonts/Pretendard-Regular.otf");

let mut fonts = egui::FontDefinitions::default();
fonts.font_data.insert(
    "kr".into(),
    egui::FontData::from_static(KOREAN_FONT),
);
fonts.families
    .entry(egui::FontFamily::Proportional).or_default()
    .insert(0, "kr".into());
fonts.families
    .entry(egui::FontFamily::Monospace).or_default()
    .push("kr".into());
ctx.set_fonts(fonts);
```

`include_bytes!` 가 컴파일 타임에 평가되므로 폰트 파일이 누락되면 `cargo build` 가 즉시 실패 — 의도적 fail-fast.

---

## 11. 시스템 트레이 (Phase 2)

```rust
// src/tray.rs (cfg(any(target_os="windows", target_os="macos", target_os="linux")))
use tray_icon::{TrayIconBuilder, menu::{Menu, MenuItem}};

pub fn install() -> tray_icon::Result<tray_icon::TrayIcon> {
    let menu = Menu::new();
    menu.append(&MenuItem::new("빠른 할일 추가", true, None))?;
    menu.append(&MenuItem::new("열기",          true, None))?;
    menu.append(&MenuItem::new("종료",          true, None))?;

    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("MyTodo")
        .with_icon(load_icon())
        .build()
}
```

트레이 메뉴 이벤트는 별도 채널로 들어오므로, `App::update`에서 매 프레임
`MenuEvent::receiver().try_iter()` 로 폴링한다.

---

## 12. 키보드 단축키

```rust
// src/shortcuts.rs
pub fn handle(ctx: &egui::Context, state: &mut AppState) {
    use egui::{Key, Modifiers};

    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::CTRL, Key::N) { state.modal = ModalState::Add; }
        if i.consume_key(Modifiers::CTRL, Key::F) { state.focus_search = true; }
        if i.consume_key(Modifiers::CTRL, Key::S) { /* services::export_json */ }
        if i.consume_key(Modifiers::NONE, Key::Escape) {
            if state.modal.is_open() { state.modal = ModalState::Closed; }
        }
    });
}
```

---

## 13. 빌드 및 배포

### 13.1 Cargo.toml

```toml
[package]
name    = "mytodo"
version = "0.1.0"
edition = "2021"

[dependencies]
eframe              = { version = "0.28", default-features = false, features = ["default_fonts", "glow", "persistence"] }
egui                = "0.28"
egui_extras         = { version = "0.28", features = ["datepicker"] }
egui_plot           = "0.28"                                # Phase 2 통계 차트
rusqlite            = { version = "0.32", features = ["bundled", "chrono"] }
rusqlite_migration  = "1.2"
serde               = { version = "1", features = ["derive"] }
serde_json          = "1"
csv                 = "1"
uuid                = { version = "1", features = ["v4"] }
chrono              = { version = "0.4", features = ["serde"] }
rfd                 = "0.15"
directories         = "5"
dark-light          = "1"
anyhow              = "1"
thiserror           = "1"
tracing             = "0.1"
tracing-subscriber  = { version = "0.3", features = ["env-filter"] }

[target.'cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))'.dependencies]
tray-icon           = "0.19"

[target.'cfg(windows)'.build-dependencies]
winres              = "0.1"

[profile.release]
opt-level     = "z"          # 크기 우선
lto           = true
codegen-units = 1
strip         = true         # 디버그 심볼 제거
panic         = "abort"      # unwinding 코드 제거
```

### 13.2 build.rs (Windows 아이콘 임베드)

```rust
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icons/icon.ico");
        res.compile().unwrap();
    }
}
```

### 13.3 빌드 명령

```bash
# 개발 (네이티브 윈도우 즉시 실행, 핫 리로드는 없음)
cargo run

# 릴리즈 빌드 (단일 실행 파일)
cargo build --release
# → target/release/mytodo(.exe)

# Windows 인스톨러 (.msi)
cargo install cargo-wix
cargo wix init
cargo wix

# macOS .app + .dmg
cargo install cargo-bundle
cargo bundle --release

# Linux AppImage
# cargo-bundle 또는 linuxdeploy + appimagetool 조합
```

### 13.4 번들 크기 (실측)

| 플랫폼 | 단일 바이너리 | 인스톨러 | 한도 (PRD §4) |
|--------|--------------|---------|----------------|
| Windows | **6.48 MiB** mytodo.exe | **3.91 MiB** .msi | 25 / 30 MiB |
| macOS  | (cargo-bundle) | (.dmg)  | 25 / 30 MiB |
| Linux  | (cargo-bundle) | (.deb / AppImage) | 25 / 30 MiB |

> SQLite bundled (~1.2 MiB) + eframe/glow (~3 MiB) + Pretendard (1.5 MiB) + 앱 코드 (~0.8 MiB) = 약 6.5 MiB.
> Pretendard-Regular.otf 는 한글·라틴·기호를 모두 커버하는 단일 OTF (서브셋 불필요). 추가 감소 여지가 있을 경우 hangul 만 서브셋 (`pyftsubset`) 으로 ~0.5 MiB 회수 가능하지만 현재 한도의 26% 만 사용 중이라 보류.

---

## 14. 테스트 전략 (실측)

| 레이어 | 파일 | 건수 | 범위 |
|--------|------|------|------|
| `db::repo` | `tests/repo_smoke.rs` | 17 | CRUD, FK cascade, 서브태스크 자동 시드, sort_order 트랜잭션 |
| `services::recurrence` (lib unit + integration) | `services/recurrence.rs` + `tests/recurrence_smoke.rs` | 9 + 14 | next/generate/label, 월말 클램프, drift 동작 |
| `services::export_*` | `tests/export_smoke.rs` | 1 | JSON round-trip 무손실 |
| `db::stats_repo` | `tests/stats_smoke.rs` | 6 | 집계 + streak SQL 정확성 |
| 통합 | `tests/integration_flow.rs` | 1 | create→tag→subtask→toggle→stats 시나리오 |
| **합계** | — | **48** | 모두 in-memory rusqlite, < 100 ms |
| UI | (수동) | — | egui 자동 스냅샷 도구가 빈약해 시각 회귀는 수동 |

```rust
// tests/repo_smoke.rs (예)
#[test]
fn create_recurring_todo_seeds_subtasks_for_each_occurrence() {
    let mut conn = mytodo::db::connection::open_in_memory().unwrap();
    mytodo::db::migrations::run(&mut conn).unwrap();
    let form = TodoFormData {
        title: "운동".into(),
        due_date: Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()),
        recurrence: Recurrence::Daily,
        ..Default::default()
    };
    let created = mytodo::db::todo_repo::create_todo(&mut conn, &form).unwrap();
    assert_eq!(created.subtasks.len(), 7);                // Daily 기본 7개
    assert_eq!(created.subtasks[0].title, "2026-05-01 (금)");
}
```

검증 게이트:

```powershell
cargo clippy --all-targets -- -D warnings   # 린트 0 warning
cargo test                                  # 48 passing
cargo build --release                       # 6.48 MiB
```

---

*버전: v2.1 | 작성일: 2026-04-30 / 갱신: 2026-05-02*
*변경 사유: Phase 1~3 구현 완료 — 실제 구조·시그니처·번들 사이즈 반영, 서브태스크 자동 시드 / DueFilter / tag_repo / Pretendard 폰트 추가*
