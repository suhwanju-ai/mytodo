# MyTodo 클래스 다이어그램

Rust 의 `struct` + `impl` 블록을 UML 클래스로 매핑. 트레이트는 인터페이스로, 모듈 그룹은 네임스페이스로 표현.

---

## 1. 도메인 모델 (`mytodo::models`)

순수 데이터 구조. `serde::Serialize/Deserialize` + `Clone`.

```mermaid
classDiagram
    class Todo {
        +String id
        +String title
        +String note
        +Option~String~ category_id
        +Priority priority
        +Status status
        +Option~NaiveDate~ due_date
        +Recurrence recurrence
        +i32 sort_order
        +Vec~Subtask~ subtasks
        +Vec~String~ tags
        +DateTime~Utc~ created_at
        +DateTime~Utc~ updated_at
        +Option~DateTime~Utc~~ done_at
    }

    class Subtask {
        +String id
        +String todo_id
        +String title
        +bool done
        +i32 sort_order
    }

    class Category {
        +String id
        +String name
        +String color
        +i32 sort_order
        +DateTime~Utc~ created_at
    }

    class TodoFormData {
        +String title
        +String note
        +Option~String~ category_id
        +Priority priority
        +Option~NaiveDate~ due_date
        +Recurrence recurrence
        +Vec~String~ tags
        +Default
    }

    class Stats {
        +u32 total
        +u32 done
        +u32 today_total
        +u32 today_done
        +u32 streak
        +Vec~CategoryStat~ by_category
    }

    class CategoryStat {
        +String category_id
        +u32 total
        +u32 done
    }

    class Priority {
        <<enum>>
        High
        Medium
        Low
        None
        +from_db_str(s) Priority
        +as_db_str() str
    }
    class Status {
        <<enum>>
        Pending
        Done
        +from_db_str(s) Status
        +as_db_str() str
    }
    class Recurrence {
        <<enum>>
        None
        Daily
        Weekly
        Monthly
        +from_db_str(s) Recurrence
        +as_db_str() str
    }

    Todo "1" o-- "0..*" Subtask : contains
    Todo "0..*" --> "0..1" Category : belongs_to
    Stats "1" *-- "0..*" CategoryStat : aggregates
    Todo --> Priority
    Todo --> Status
    Todo --> Recurrence
    TodoFormData --> Priority
    TodoFormData --> Recurrence
```

---

## 2. 데이터 레포지토리 (`mytodo::db`)

함수 모듈을 UML 의 정적 클래스(stereotype `<<module>>`)로 표현. 각 함수가 `&Connection` 을 첫 인자로 받습니다.

```mermaid
classDiagram
    class todo_repo {
        <<module>>
        +list_todos(conn) Vec~Todo~
        +fetch_one(conn, id) Todo
        +create_todo(conn, form) Todo
        +update_todo(conn, id, form) Todo
        +delete_todo(conn, id) ()
        +toggle_todo(conn, id) Todo
        +delete_done(conn) usize
        +update_sort_order(conn, ids) ()
    }

    class subtask_repo {
        <<module>>
        +add_subtask(conn, todo_id, title) Subtask
        +toggle_subtask(conn, id) ()
        +delete_subtask(conn, id) ()
    }

    class category_repo {
        <<module>>
        +list_categories(conn) Vec~Category~
        +create_category(conn, name, color) Category
        +update_category(conn, id, name, color) Category
        +delete_category(conn, id) ()
    }

    class tag_repo {
        <<module>>
        +list_tags(conn) Vec~String~
        +ensure_tag(conn, name) String
        +set_todo_tags(conn, todo_id, tags) ()
    }

    class stats_repo {
        <<module>>
        +compute_stats(conn) Stats
    }

    class connection {
        <<module>>
        +open(path) Connection
    }

    class migrations {
        <<module>>
        +run(conn) ()
    }

    class DbError {
        <<enum>>
        Connection(rusqlite::Error)
        Migration(rusqlite_migration::Error)
        NotFound(String)
        Validation(String)
        +Display
    }

    todo_repo ..> DbError : returns
    subtask_repo ..> DbError : returns
    category_repo ..> DbError : returns
    tag_repo ..> DbError : returns
    stats_repo ..> DbError : returns
    connection ..> DbError
    migrations ..> DbError
    todo_repo --> Todo
    todo_repo --> TodoFormData
    subtask_repo --> Subtask
    category_repo --> Category
    stats_repo --> Stats
    todo_repo --> services_recurrence : calls in toggle_todo
```

---

## 3. 서비스 레이어 (`mytodo::services`)

도메인 로직 — DB 호출과 무관한 순수 함수 + payload 변환.

```mermaid
classDiagram
    class services_recurrence {
        <<module>>
        +next(due: NaiveDate, r: Recurrence) Option~NaiveDate~
    }

    class services_export_json {
        <<module>>
        +const VERSION u32
        +build(conn) ExportPayload
        +to_pretty_json(payload) String
    }

    class services_export_csv {
        <<module>>
        +const HEADER &[&str]
        +build(conn) Vec~u8~
    }

    class services_import_json {
        <<module>>
        +import(conn, json, mode) ImportSummary
    }

    class ExportPayload {
        +u32 version
        +DateTime~Utc~ exported_at
        +Vec~Category~ categories
        +Vec~Todo~ todos
    }

    class ImportMode {
        <<enum>>
        Merge
        Overwrite
    }

    class ImportSummary {
        +usize categories_imported
        +usize todos_imported
        +usize subtasks_imported
        +usize tags_imported
    }

    services_recurrence --> Recurrence
    services_export_json --> ExportPayload
    services_export_json --> Todo
    services_export_json --> Category
    services_import_json --> ImportMode
    services_import_json --> ImportSummary
```

---

## 4. 애플리케이션 레이어 (`mytodo::app` / `state`)

```mermaid
classDiagram
    class MyTodoApp {
        -Connection conn
        -AppState state
        -Option~TrayHandle~ tray
        +new(cc, conn) MyTodoApp
        +update(ctx, frame)
        +save(storage)
        -dispatch_sidebar(action)
        -dispatch_toolbar(action)
        -dispatch_tabs(action)
        -dispatch_list(result)
        -dispatch_modal(action)
        -dispatch_category_modal(action)
        -dispatch_tray_events(ctx)
        -handle_toggle(id)
        -handle_edit(id)
        -handle_delete(id)
        -handle_export()
        -handle_export_csv()
        -handle_import_request()
        -render_toast(ctx)
        -render_import_confirm(ctx)
    }

    class AppState {
        +Vec~Todo~ todos
        +Vec~Category~ categories
        +Stats stats
        +Tab active_tab
        +Option~String~ selected_cat_id
        +String search
        +SortBy sort_by
        +PriorityFilter filter_priority
        +DueFilter filter_due
        +bool dark_mode
        +bool focus_search
        +HashSet~String~ expanded
        +ModalState modal
        +CategoryModalState category_modal
        +Option~Toast~ toast
        +bool export_requested
        +bool export_csv_requested
        +bool import_requested
        +ImportConfirmState import_confirm
        +bool stats_panel_open
        +bool onboarded
        +bool onboarding_modal_open
        +bool minimize_to_tray
        +bool force_quit
        +TodoFormData form_buffer
        +String tag_input
        +Vec~String~ all_tags
        +reload_todos(conn)
        +reload_categories(conn)
        +reload_stats(conn)
        +visible_todos() Iterator~Todo~
    }

    class ModalState {
        <<enum>>
        Closed
        Add
        Edit(Todo)
        +is_open() bool
        +enter_add()
        +enter_edit(todo)
        +close()
    }

    class CategoryModalState {
        <<enum>>
        Closed
        Add
        Edit(Category)
    }

    class Toast {
        +ToastKind kind
        +String message
        +DateTime~Utc~ expires_at
        +info(msg) Toast
        +success(msg) Toast
        +error(msg) Toast
    }

    class Tab {
        <<enum>>
        All
        Pending
        Done
    }
    class SortBy {
        <<enum>>
        Created
        DueDate
        Priority
        Title
    }
    class PriorityFilter {
        <<enum>>
        All
        One(Priority)
    }
    class DueFilter {
        <<enum>>
        All
        Today
        ThisWeek
        Overdue
        NoDue
        Future
        +label() str
    }

    MyTodoApp *-- AppState : owns
    MyTodoApp ..|> eframe_App : implements
    AppState *-- ModalState
    AppState *-- CategoryModalState
    AppState *-- Toast
    AppState --> Tab
    AppState --> SortBy
    AppState --> PriorityFilter
    AppState --> DueFilter
    AppState --> TodoFormData
    AppState --> Todo
    AppState --> Category
    AppState --> Stats
```

---

## 5. UI 위젯 액션 (`mytodo::ui`)

위젯 함수는 `(ui, &state) -> *Action` 시그니처. DB 도 mut state 도 직접 만지지 않습니다.

```mermaid
classDiagram
    class ToolbarAction {
        <<enum>>
        None
        SearchChanged(String)
        ClearSearch
        SortChanged(SortBy)
        PriorityFilterChanged(PriorityFilter)
        DueFilterChanged(DueFilter)
        ToggleDark
        ExportRequested
        ExportCsvRequested
        ImportRequested
        OpenAddModal
    }

    class SidebarAction {
        <<enum>>
        None
        SwitchTab(Tab)
        SelectCategory(Option~String~)
        OpenAddCategory
        EditCategory(Category)
        DeleteCategory(String)
        ToggleStatsPanel
    }

    class TabsAction {
        <<enum>>
        None
        SwitchTab(Tab)
        ClearCategory
        DeleteDone
    }

    class CardAction {
        <<enum>>
        None
        Toggle
        Edit
        Delete
        ToggleExpand
        ToggleSubtask(String)
        AddSubtask(String)
        DeleteSubtask(String)
    }

    class ListResult {
        +Vec~(String, CardAction)~ actions
        +Option~Vec~String~~ reorder
    }

    class ModalAction {
        <<enum>>
        None
        Save(TodoFormData)
        Cancel
    }

    class CategoryModalAction {
        <<enum>>
        None
        Save_name_color
        Delete
        Cancel
    }

    class TrayEvent {
        <<enum>>
        ShowWindow
        QuickAdd
        Quit
    }

    MyTodoApp --> ToolbarAction : dispatch
    MyTodoApp --> SidebarAction : dispatch
    MyTodoApp --> TabsAction : dispatch
    MyTodoApp --> ListResult : dispatch
    MyTodoApp --> ModalAction : dispatch
    MyTodoApp --> CategoryModalAction : dispatch
    MyTodoApp --> TrayEvent : dispatch
    ListResult o-- CardAction
```

---

## 6. 레이어 의존 방향

```
[ui]   ──→  [state] ──→  [models]
  │              │            ↑
  │              ↓            │
  └────→  [app] ──→ [services] ──→ [db::*_repo] ──→ [rusqlite]
                       │                   ↓
                       └─────────────→ [models]
```

원칙:
- `models` 는 다른 모듈에 의존하지 않음 (순수 데이터)
- `db::*_repo` 는 `models` + `services::recurrence` (toggle 안에서) + `rusqlite`
- `services` 는 `db` + `models`
- `state` 는 `models` + `db` (reload helpers)
- `ui` 는 `state` + `models` + `theme`. **DB 직접 접근 금지** (CLAUDE.md invariant)
- `app` 는 모두 통합 + dispatch 라우팅

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
