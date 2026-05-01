# MyTodo UML 시퀀스 다이어그램

순수 Rust 데스크탑 앱이라 HTTP 서버가 없습니다. 따라서 시퀀스는 **사용자 인터랙션 → egui 위젯 → 액션 enum → app.rs 디스패처 → repo / services → SQLite** 흐름으로 표현합니다.

---

## 1. 앱 시작 + 초기 데이터 적재

최초 실행 시 마이그레이션 → 시드 → 트레이 설치 → 메인 루프 진입.

```mermaid
sequenceDiagram
    participant U as 사용자
    participant M as main()
    participant CC as eframe::CreationContext
    participant App as MyTodoApp
    participant DB as SQLite (mytodo.db)
    participant T as Tray (tray-icon)

    U->>M: 실행 (.exe 더블클릭)
    M->>M: tracing init / 한글 폰트(Pretendard) 임베드
    M->>DB: connection::open(path) + WAL/FK PRAGMA
    M->>CC: eframe::run_native(..., Box::new(|cc| { ... }))
    CC->>App: MyTodoApp::new(cc, conn)
    App->>DB: migrations::run() (to_latest)
    App->>DB: list_categories()
    DB-->>App: [] (첫 실행)
    App->>DB: create_category("업무", "#6366f1") × 3
    App->>DB: list_todos()
    App->>DB: compute_stats()
    App->>App: storage.read("onboarded") → false → seed 6 sample todos
    App->>T: tray::install() (실패해도 warn 후 계속)
    T-->>App: TrayHandle
    M->>App: update() loop @ 60fps
    App-->>U: 윈도우 표시 + 온보딩 모달
```

---

## 2. 새 할일 추가 (모달 → repo)

위젯이 액션 enum 만 반환하고 `dispatch_modal` 이 라우팅하는 패턴 강조.

```mermaid
sequenceDiagram
    participant U as 사용자
    participant TB as Toolbar widget
    participant A as MyTodoApp::update
    participant ST as AppState
    participant TM as todo_modal widget
    participant TR as todo_repo
    participant DB as SQLite

    U->>TB: "+ 새 할일" 클릭
    TB-->>A: ToolbarAction::OpenAddModal
    A->>ST: form_buffer = default(); modal.enter_add()
    A->>TM: show(ctx, &mut state)
    TM-->>U: 모달 렌더 (제목 input 자동 포커스)
    U->>TM: 제목 / 메모 / 카테고리 / 우선순위 / 마감일 / 태그 입력
    U->>TM: "추가" 버튼 클릭 (Enter 키 동등)
    TM-->>A: ModalAction::Save(form_buffer.clone())
    A->>TR: create_todo(&mut conn, &form)
    TR->>DB: BEGIN TRANSACTION
    TR->>DB: INSERT INTO todos (...)
    TR->>DB: ensure_tag(name) × N + INSERT INTO todo_tags
    TR->>DB: COMMIT
    TR->>DB: SELECT 재조회
    DB-->>TR: Todo row
    TR-->>A: Ok(Todo)
    A->>ST: reload_todos() / reload_stats()
    A->>ST: modal.close(); toast = success("추가됨")
    A-->>U: 다음 프레임에 카드 표시 + 토스트
```

---

## 3. 완료 토글 (낙관적 업데이트 + 반복 일정 재생성)

가장 빈번한 인터랙션. 메모리 즉시 반영 후 DB 동기 호출, 실패 시 롤백.

```mermaid
sequenceDiagram
    participant U as 사용자
    participant Card as todo_card widget
    participant A as MyTodoApp
    participant ST as AppState
    participant TR as todo_repo
    participant Rec as services::recurrence
    participant DB as SQLite

    U->>Card: 체크박스 ● 클릭 (또는 ○)
    Card-->>A: CardAction::Toggle
    Note over A,ST: prev_status, prev_done_at 캡처 (롤백용)
    A->>ST: state.todos[i].status 즉시 토글, done_at 갱신
    A->>TR: toggle_todo(&mut conn, id)
    TR->>DB: BEGIN TRANSACTION
    TR->>DB: SELECT 현재 row
    DB-->>TR: (status, recurrence, due_date, ...)
    TR->>DB: UPDATE todos SET status, done_at, updated_at
    alt status = pending → done AND recurrence ≠ None AND due_date 있음
        TR->>Rec: next(due_date, recurrence)
        Rec-->>TR: 다음 due_date (월말 클램프)
        TR->>DB: INSERT INTO todos (status='pending', due_date=next, ...)
    end
    TR->>DB: COMMIT
    TR-->>A: Ok(updated)
    A->>ST: reload_todos() / reload_stats()
    A->>ST: toast = "완료 처리됨" or "진행중으로 되돌렸습니다"
    A-->>U: 다음 프레임 갱신
    Note right of A: 실패 시 prev_status / prev_done_at 으로 롤백 + 에러 토스트
```

---

## 4. 카테고리 삭제 (FK SET NULL 동작)

```mermaid
sequenceDiagram
    participant U as 사용자
    participant SB as Sidebar widget
    participant A as MyTodoApp
    participant CR as category_repo
    participant DB as SQLite

    U->>SB: 카테고리 행 ✎ → 모달 → "삭제"
    SB-->>A: SidebarAction::DeleteCategory(id)
    A->>CR: delete_category(&conn, id)
    CR->>DB: DELETE FROM categories WHERE id=?
    Note right of DB: ON DELETE SET NULL 로 todos.category_id NULL 처리
    DB-->>CR: ok
    CR-->>A: Ok(())
    A->>A: state.reload_categories() / state.reload_todos()
    A->>A: toast = success("카테고리 삭제됨 (연결된 할일은 미분류로 이동)")
    A-->>U: 사이드바에서 카테고리 사라짐, 할일들은 카테고리 dot 만 사라진 채로 유지
```

---

## 5. JSON 가져오기 (병합 vs 덮어쓰기 분기)

```mermaid
sequenceDiagram
    participant U as 사용자
    participant TB as Toolbar
    participant A as MyTodoApp
    participant FD as rfd::FileDialog
    participant Conf as ImportConfirm modal
    participant Imp as services::import_json
    participant DB as SQLite

    U->>TB: "📥 가져오기" 클릭
    TB-->>A: ToolbarAction::ImportRequested
    A->>FD: pick_file(JSON)
    FD-->>A: Some(path)
    A->>A: std::fs::read_to_string(path)
    A->>Conf: show "기존 데이터를 어떻게 처리할까요?"
    U->>Conf: "병합" 선택
    Conf-->>A: ImportMode::Merge
    A->>Imp: import(&mut conn, json, Merge)
    Imp->>DB: BEGIN TRANSACTION
    Imp->>DB: validate payload.version == 1
    alt Merge
        Imp->>DB: INSERT OR REPLACE categories × N
        Imp->>DB: INSERT OR REPLACE todos × M
    else Overwrite
        Imp->>DB: DELETE FROM todos
        Imp->>DB: DELETE FROM categories (FK CASCADE)
        Imp->>DB: INSERT 신규 데이터
    end
    Imp->>DB: COMMIT
    Imp-->>A: Ok(ImportSummary { categories_imported, todos_imported, ... })
    A->>A: reload_*; toast = success("...개 항목 복원")
    A-->>U: 사이드바·todo 목록 즉시 갱신
```

---

## 6. 에러 처리 (DB 쓰기 실패 시 낙관적 업데이트 롤백)

```mermaid
sequenceDiagram
    participant U as 사용자
    participant Card as todo_card
    participant A as MyTodoApp::handle_toggle
    participant ST as AppState
    participant TR as todo_repo
    participant DB as SQLite

    U->>Card: 체크박스 클릭
    Card-->>A: CardAction::Toggle
    A->>ST: prev = (status, done_at) 캡처
    A->>ST: state.todos[i] 즉시 토글
    A->>TR: toggle_todo(&mut conn, id)
    TR->>DB: BEGIN TRANSACTION
    TR->>DB: UPDATE todos ...
    DB-->>TR: ❌ Err (예: 디스크 풀, 디비 락)
    Note over TR,DB: TX rollback (Drop)
    TR-->>A: Err(DbError::Connection(...))
    A->>ST: state.todos[i] = prev (상태/완료시각 둘 다 복원)
    A->>ST: toast = error("토글 실패: ...")
    A-->>U: UI 가 토글 전 상태로 되돌아감 + 빨간 토스트 표시
```

---

## 7. 트레이 메뉴 → 빠른 할일 추가

```mermaid
sequenceDiagram
    participant U as 사용자
    participant Tray as tray-icon menu
    participant Glob as MenuEvent::receiver()
    participant A as MyTodoApp::dispatch_tray_events
    participant ST as AppState
    participant W as eframe Viewport

    U->>Tray: 트레이 아이콘 우클릭 → "빠른 할일 추가"
    Tray->>Glob: MenuEvent push
    Note over A: 매 프레임 try_iter() 폴링
    A->>Glob: try_iter()
    Glob-->>A: TrayEvent::QuickAdd
    A->>W: ViewportCommand::Visible(true) + Focus
    A->>ST: form_buffer = default(); modal.enter_add()
    A-->>U: 윈도우 활성화 + 모달 자동 오픈
```

---

## 시각 정보의 흐름 (참고)

- **저장**: `chrono::Utc::now()` 로 DB 저장 (ISO 8601)
- **표시**: `created_at.with_timezone(&Local).date_naive()` 로 사용자 시각으로 변환
- **통계 기준 날짜**: `chrono::Local::now().date_naive()` — 사용자 자정에 자동 회전

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
