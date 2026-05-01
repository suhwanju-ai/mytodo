//! 애플리케이션 상태 (TRD §6).
//!
//! Zustand 같은 별도 스토어 없이 `AppState` 한 곳에 모든 상태가 모인다.
//! egui는 매 프레임 `&mut AppState` 를 들고 위젯을 그린다.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use rusqlite::Connection;

use crate::db;
use crate::models::{Category, Priority, Stats, Status, Todo, TodoFormData};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    All,
    Pending,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Created,
    DueDate,
    Priority,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriorityFilter {
    #[default]
    All,
    One(Priority),
}

/// 마감일 기준 필터.
///
/// 기준 날짜는 호출 시점의 `chrono::Local::now().date_naive()` (사용자 로컬
/// 캘린더 기준). 주(week) 경계는 ISO 8601 (월요일 시작).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DueFilter {
    #[default]
    All,
    /// `due_date == today`
    Today,
    /// `due_date <= today + 6` (오늘 포함 7일 윈도우, 지난 항목 제외)
    ThisWeek,
    /// `due_date < today` AND status == Pending (마감 지난 미완료)
    Overdue,
    /// `due_date is None`
    NoDue,
    /// `due_date > today + 6`
    Future,
}

impl DueFilter {
    pub fn label(self) -> &'static str {
        match self {
            DueFilter::All => "마감일 전체",
            DueFilter::Today => "오늘",
            DueFilter::ThisWeek => "이번 주",
            DueFilter::Overdue => "지남",
            DueFilter::NoDue => "마감 없음",
            DueFilter::Future => "미래",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub enum ModalState {
    #[default]
    Closed,
    Add,
    Edit(Todo),
}

impl ModalState {
    pub fn is_open(&self) -> bool {
        !matches!(self, ModalState::Closed)
    }

    pub fn enter_add(&mut self) {
        *self = ModalState::Add;
    }

    pub fn enter_edit(&mut self, todo: Todo) {
        *self = ModalState::Edit(todo);
    }

    pub fn close(&mut self) {
        *self = ModalState::Closed;
    }
}

/// 카테고리 모달 상태 — TASK-042. todo 모달과 분리해 두 모달이 동시에 열리지
/// 않도록 한다 (현재 UI 흐름상 필요 없음).
#[derive(Debug, Clone, Default)]
pub enum CategoryModalState {
    #[default]
    Closed,
    Add,
    Edit(Category),
}

impl CategoryModalState {
    pub fn is_open(&self) -> bool {
        !matches!(self, CategoryModalState::Closed)
    }

    pub fn close(&mut self) {
        *self = CategoryModalState::Closed;
    }
}

/// JSON 가져오기 확인 모달 상태 (TASK-052).
/// `Pending(json)` 은 사용자가 파일을 선택했지만 병합/덮어쓰기를 아직 결정하지
/// 않은 상태. JSON 본문을 보관해 사용자의 모드 선택 후 즉시 import 한다.
#[derive(Debug, Clone, Default)]
pub enum ImportConfirmState {
    #[default]
    Hidden,
    Pending(String),
}

impl ImportConfirmState {
    pub fn is_open(&self) -> bool {
        matches!(self, ImportConfirmState::Pending(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
    pub expires_at: DateTime<Utc>,
}

impl Toast {
    /// 정보성 토스트 — JSON import 진행 안내 등에서 사용.
    pub fn info(msg: impl Into<String>) -> Self {
        Self {
            kind: ToastKind::Info,
            message: msg.into(),
            expires_at: Utc::now() + chrono::Duration::seconds(3),
        }
    }
    pub fn success(msg: impl Into<String>) -> Self {
        Self {
            kind: ToastKind::Success,
            message: msg.into(),
            expires_at: Utc::now() + chrono::Duration::seconds(3),
        }
    }
    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            kind: ToastKind::Error,
            message: msg.into(),
            expires_at: Utc::now() + chrono::Duration::seconds(5),
        }
    }
}

pub struct AppState {
    // 데이터 캐시 (DB의 in-memory mirror)
    pub todos: Vec<Todo>,
    pub categories: Vec<Category>,
    pub stats: Stats,

    // 필터 / 정렬 / 검색
    pub active_tab: Tab,
    pub selected_cat_id: Option<String>,
    pub search: String,
    pub sort_by: SortBy,
    pub filter_priority: PriorityFilter,
    pub filter_due: DueFilter,

    // UI flags
    pub dark_mode: bool,
    pub focus_search: bool,
    pub expanded: HashSet<String>,
    pub modal: ModalState,
    pub category_modal: CategoryModalState,
    pub toast: Option<Toast>,
    /// Ctrl+S 가 세팅. Stage C 의 services::export_json 핸들러가 소비/리셋한다.
    pub export_requested: bool,
    /// 툴바 CSV 내보내기 버튼이 세팅. update() 끝에서 services::export_csv 핸들러가 소비/리셋.
    pub export_csv_requested: bool,
    /// 툴바 import 버튼이 세팅. update() 끝에서 한 번만 처리된다.
    pub import_requested: bool,
    /// 가져오기 확인 모달.
    pub import_confirm: ImportConfirmState,
    /// 사이드바의 통계 영역 펼침 여부 (QA-03 — 영속 플래그).
    pub stats_panel_open: bool,

    // ── 트레이 / 온보딩 (Phase 3) ──────────────────────────────────────────
    /// 최초 실행 안내가 끝났는지. `eframe::Storage` 의 "onboarded" 키와 동기화.
    pub onboarded: bool,
    /// 온보딩 환영 모달이 열려 있는지.
    pub onboarding_modal_open: bool,
    /// 윈도우 [x] 클릭 시 트레이로 숨길지(true) 종료할지(false).
    /// 트레이가 설치된 경우에만 의미가 있다. 기본값은 `true`.
    pub minimize_to_tray: bool,
    /// 트레이 메뉴 "종료" 가 눌리면 set. update() 에서 viewport Close 디스패치.
    pub force_quit: bool,

    // 임시 폼 버퍼 (모달용)
    pub form_buffer: TodoFormData,
    pub category_form_name: String,
    pub category_form_color: String,
    /// 모달 안에서 입력 중인 새 태그 (콤마/Enter 로 commit 됨).
    pub tag_input: String,
    /// 자동완성용 — DB 의 모든 태그 이름. `reload_*` 와 함께 갱신.
    pub all_tags: Vec<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            todos: Vec::new(),
            categories: Vec::new(),
            stats: Stats::default(),
            active_tab: Tab::default(),
            selected_cat_id: None,
            search: String::new(),
            sort_by: SortBy::default(),
            filter_priority: PriorityFilter::default(),
            filter_due: DueFilter::default(),
            dark_mode: false,
            focus_search: false,
            expanded: HashSet::new(),
            modal: ModalState::default(),
            category_modal: CategoryModalState::default(),
            toast: None,
            export_requested: false,
            export_csv_requested: false,
            import_requested: false,
            import_confirm: ImportConfirmState::default(),
            stats_panel_open: false,
            onboarded: false,
            onboarding_modal_open: false,
            // 트레이 사용 시 기본은 트레이로 최소화. 트레이 미설치 환경에서는
            // app.rs 가 무시한다.
            minimize_to_tray: true,
            force_quit: false,
            form_buffer: TodoFormData::default(),
            category_form_name: String::new(),
            category_form_color: String::new(),
            tag_input: String::new(),
            all_tags: Vec::new(),
        }
    }
}

impl AppState {
    /// DB에서 todos 다시 읽어 메모리 갱신. 태그 자동완성 캐시도 같이 갱신.
    pub fn reload_todos(&mut self, conn: &Connection) {
        match db::todo_repo::list_todos(conn) {
            Ok(list) => self.todos = list,
            Err(e) => self.toast = Some(Toast::error(format!("할일 로드 실패: {e}"))),
        }
        self.reload_tags(conn);
    }

    /// DB에서 카테고리 다시 읽어 메모리 갱신.
    pub fn reload_categories(&mut self, conn: &Connection) {
        match db::category_repo::list_categories(conn) {
            Ok(list) => self.categories = list,
            Err(e) => self.toast = Some(Toast::error(format!("카테고리 로드 실패: {e}"))),
        }
    }

    /// 통계 다시 읽어 메모리 갱신 (Phase 2 본격 가동).
    pub fn reload_stats(&mut self, conn: &Connection) {
        match db::stats_repo::compute_stats(conn) {
            Ok(s) => self.stats = s,
            Err(e) => self.toast = Some(Toast::error(format!("통계 로드 실패: {e}"))),
        }
    }

    /// 자동완성용 모든 태그 이름.
    pub fn reload_tags(&mut self, conn: &Connection) {
        match db::tag_repo::list_tags(conn) {
            Ok(list) => self.all_tags = list,
            // 태그 로드 실패는 자동완성 품질 문제일 뿐 — 토스트로 띄우지 않는다.
            Err(_) => self.all_tags.clear(),
        }
    }

    /// TRD §6.1 — 매 프레임 호출되는 가시 todo 이터레이터.
    pub fn visible_todos(&self) -> impl Iterator<Item = &Todo> + '_ {
        let q = self.search.trim().to_lowercase();
        let today = chrono::Local::now().date_naive();
        let week_end = today + chrono::Duration::days(6);
        let due_filter = self.filter_due;
        self.todos
            .iter()
            .filter(move |t| match self.active_tab {
                Tab::All => true,
                Tab::Pending => t.status == Status::Pending,
                Tab::Done => t.status == Status::Done,
            })
            .filter(move |t| {
                self.selected_cat_id
                    .as_deref()
                    .is_none_or(|c| t.category_id.as_deref() == Some(c))
            })
            .filter(move |t| match self.filter_priority {
                PriorityFilter::All => true,
                PriorityFilter::One(p) => t.priority == p,
            })
            .filter(move |t| match due_filter {
                DueFilter::All => true,
                DueFilter::Today => t.due_date == Some(today),
                DueFilter::ThisWeek => match t.due_date {
                    Some(d) => d >= today && d <= week_end,
                    None => false,
                },
                DueFilter::Overdue => match t.due_date {
                    Some(d) => d < today && t.status == Status::Pending,
                    None => false,
                },
                DueFilter::NoDue => t.due_date.is_none(),
                DueFilter::Future => match t.due_date {
                    Some(d) => d > week_end,
                    None => false,
                },
            })
            .filter(move |t| {
                q.is_empty()
                    || t.title.to_lowercase().contains(&q)
                    || t.note.to_lowercase().contains(&q)
            })
    }
}
