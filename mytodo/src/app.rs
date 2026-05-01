//! `MyTodoApp` — `eframe::App` 구현체 (TRD §6).
//!
//! Stage B: sidebar/toolbar/tabs/todo_list/todo_modal 통합 + 액션 디스패치.

use std::time::Duration;

use chrono::{Duration as ChronoDuration, Utc};
use rusqlite::Connection;
use tracing::{info, warn};

use crate::db;
use crate::models::{Priority, Recurrence, Status, TodoFormData};
use crate::services::{export_csv, export_json, import_json};
use crate::state::{
    AppState, CategoryModalState, ImportConfirmState, ModalState, Toast,
};
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
use crate::tray::{self, TrayEvent, TrayHandle};
use crate::ui::{self, category_modal, onboarding_modal, sidebar, tabs, toolbar};

/// `eframe::Storage` 키.
const STORAGE_DARK_MODE: &str = "dark_mode";
const STORAGE_ONBOARDED: &str = "onboarded";

pub struct MyTodoApp {
    conn: Connection,
    state: AppState,
    /// 트레이는 OS 별로 실패 가능성이 있어 `Option`. 없는 경우 트레이 관련
    /// 흐름은 모두 우회되고 [x] 클릭이 즉시 종료를 의미한다.
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    tray: Option<TrayHandle>,
}

impl MyTodoApp {
    /// `eframe::CreationContext` 기반 생성. DB 연결·마이그레이션·시드 데이터까지 처리.
    pub fn new(cc: &eframe::CreationContext<'_>, mut conn: Connection) -> Self {
        if let Err(e) = db::migrations::run(&mut conn) {
            warn!("마이그레이션 적용 실패: {e}");
        }

        let onboarded_persisted = read_onboarded(cc).unwrap_or(false);
        let mut state = AppState {
            dark_mode: read_dark_mode(cc).unwrap_or_else(detect_system_dark),
            onboarded: onboarded_persisted,
            ..Default::default()
        };

        state.reload_categories(&conn);
        if state.categories.is_empty() {
            seed_default_categories(&conn);
            state.reload_categories(&conn);
        }
        state.reload_todos(&conn);

        // 최초 실행: 샘플 데이터 시드 + 환영 모달 표시 (TASK-055).
        // 사용자가 이미 데이터를 넣어둔 경우(가져오기 등)에는 시드를 건너뛴다.
        if !onboarded_persisted && state.todos.is_empty() {
            if let Err(e) = seed_sample_todos(&mut conn, &state) {
                warn!("샘플 todo 시드 실패: {e}");
            }
            state.reload_todos(&conn);
            state.onboarding_modal_open = true;
        } else if !onboarded_persisted {
            // 데이터는 이미 있으니 시드는 생략하고 모달만 띄운다.
            state.onboarding_modal_open = true;
        }

        state.reload_stats(&conn);
        state.reload_tags(&conn);

        info!(
            "초기 상태 적재 완료: todos={}, categories={}, onboarded={}",
            state.todos.len(),
            state.categories.len(),
            onboarded_persisted,
        );

        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        let tray = match tray::install() {
            Ok(h) => Some(h),
            Err(e) => {
                warn!("시스템 트레이 설치 건너뜀 ({e}). 트레이 없이 진행합니다.");
                None
            }
        };

        Self {
            conn,
            state,
            #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
            tray,
        }
    }

    /// 토스트 표시 (우상단 고정 Area). 만료 시 자동 제거.
    fn render_toast(&mut self, ctx: &egui::Context) {
        let now = Utc::now();
        let expired = self
            .state
            .toast
            .as_ref()
            .map(|t| t.expires_at <= now)
            .unwrap_or(false);
        if expired {
            self.state.toast = None;
        }

        if let Some(toast) = &self.state.toast {
            let bg = match toast.kind {
                crate::state::ToastKind::Info => egui::Color32::from_rgb(59, 130, 246),
                crate::state::ToastKind::Success => egui::Color32::from_rgb(34, 197, 94),
                crate::state::ToastKind::Error => egui::Color32::from_rgb(239, 68, 68),
            };
            egui::Area::new("toast_area".into())
                .anchor(egui::Align2::RIGHT_TOP, [-16.0, 16.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(bg)
                        .rounding(8.0)
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&toast.message)
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            );
                        });
                });
        }
    }
}

impl eframe::App for MyTodoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 트레이 메뉴 이벤트는 가장 먼저 디스패치 (단축키/위젯 처리 전에 모달
        // 상태가 바뀌어 있어야 같은 프레임 내 일관된 표시).
        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        self.dispatch_tray_events(ctx);

        // [x] 클릭 가로채기 — 트레이가 살아있고 minimize_to_tray 옵션이
        // 켜져 있으면 종료 대신 윈도우 숨김.
        self.handle_close_request(ctx);

        crate::shortcuts::handle(ctx, &mut self.state);
        crate::theme::apply(ctx, self.state.dark_mode);

        // 트레이가 메뉴 이벤트를 발생시키므로 항상 어느 정도 빈도로 repaint
        // 가 필요하다. 트레이가 있을 때만 살짝 더 자주 다시 그린다.
        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        if self.tray.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        // 토스트 자동 만료 위해 다음 프레임 예약.
        if self.state.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // 사이드바
        let sidebar_action = egui::SidePanel::left("sidebar")
            .default_width(240.0)
            .min_width(200.0)
            .resizable(false)
            .frame(crate::theme::sidebar_frame(ctx))
            .show(ctx, |ui| sidebar::show(ui, &self.state))
            .inner;

        // 상단 툴바
        let toolbar_action = egui::TopBottomPanel::top("toolbar")
            .frame(crate::theme::toolbar_frame(ctx))
            .show(ctx, |ui| toolbar::show(ui, &self.state))
            .inner;

        // 탭 바 — 툴바 바로 아래에 배치.
        let tabs_action = egui::TopBottomPanel::top("tabs")
            .frame(crate::theme::tabs_frame(ctx))
            .show(ctx, |ui| tabs::show(ui, &self.state))
            .inner;

        // 메인 todo 목록
        let list_result = egui::CentralPanel::default()
            .frame(crate::theme::central_frame(ctx))
            .show(ctx, |ui| ui::todo_list::show(ui, &self.state))
            .inner;

        // 모달 (열려 있을 때만)
        let modal_action = if self.state.modal.is_open() {
            ui::todo_modal::show(ctx, &mut self.state)
        } else {
            ui::todo_modal::ModalAction::None
        };
        let category_modal_action = if self.state.category_modal.is_open() {
            category_modal::show(ctx, &mut self.state)
        } else {
            category_modal::CategoryModalAction::None
        };

        // ── 액션 디스패치 ──────────────────────────────────────────────
        self.dispatch_sidebar(sidebar_action);
        self.dispatch_toolbar(toolbar_action);
        self.dispatch_tabs(tabs_action);
        self.dispatch_list(list_result);
        self.dispatch_modal(modal_action);
        self.dispatch_category_modal(category_modal_action);

        // export_requested 가 셋팅되어 있으면 파일 다이얼로그를 띄우고 처리.
        if self.state.export_requested {
            self.state.export_requested = false;
            self.handle_export();
        }
        if self.state.export_csv_requested {
            self.state.export_csv_requested = false;
            self.handle_export_csv();
        }
        if self.state.import_requested {
            self.state.import_requested = false;
            self.handle_import_request();
        }
        if self.state.import_confirm.is_open() {
            self.render_import_confirm(ctx);
        }

        // 온보딩 — 다른 모달들이 모두 닫혀 있을 때만 띄운다.
        if self.state.onboarding_modal_open
            && !self.state.modal.is_open()
            && !self.state.category_modal.is_open()
            && !self.state.import_confirm.is_open()
        {
            match onboarding_modal::show(ctx) {
                onboarding_modal::OnboardingAction::None => {}
                onboarding_modal::OnboardingAction::Dismiss => {
                    self.state.onboarding_modal_open = false;
                    self.state.onboarded = true;
                    ctx.request_repaint();
                }
            }
        }

        // 검색창 포커스 플래그 한 번 소비.
        if self.state.focus_search {
            self.state.focus_search = false;
        }

        // 토스트 그리기.
        self.render_toast(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(STORAGE_DARK_MODE, self.state.dark_mode.to_string());
        storage.set_string(STORAGE_ONBOARDED, self.state.onboarded.to_string());
    }
}

impl MyTodoApp {
    fn dispatch_sidebar(&mut self, action: sidebar::SidebarAction) {
        match action {
            sidebar::SidebarAction::None => {}
            sidebar::SidebarAction::SwitchTab(t) => {
                // QA-02: 탭과 카테고리는 독립 필터 (TRD §6).
                // 탭 전환이 카테고리 선택을 건드리지 않는다.
                self.state.active_tab = t;
            }
            sidebar::SidebarAction::SelectCategory(c) => {
                // QA-02: 카테고리 선택이 탭을 강제로 All 로 되돌리지 않는다.
                self.state.selected_cat_id = c;
            }
            sidebar::SidebarAction::ToggleStatsPanel => {
                self.state.stats_panel_open = !self.state.stats_panel_open;
            }
            sidebar::SidebarAction::OpenAddCategory => {
                self.state.category_form_name.clear();
                self.state.category_form_color = "#6366f1".to_string();
                self.state.category_modal = CategoryModalState::Add;
            }
            sidebar::SidebarAction::EditCategory(cat) => {
                self.state.category_form_name = cat.name.clone();
                self.state.category_form_color = cat.color.clone();
                self.state.category_modal = CategoryModalState::Edit(cat);
            }
            sidebar::SidebarAction::DeleteCategory(id) => {
                match db::category_repo::delete_category(&self.conn, &id) {
                    Ok(_) => {
                        // 선택 카테고리가 삭제 대상이면 해제.
                        if self.state.selected_cat_id.as_deref() == Some(&id) {
                            self.state.selected_cat_id = None;
                        }
                        self.state.reload_categories(&self.conn);
                        self.state.reload_todos(&self.conn);
                        self.state.toast = Some(Toast::success(
                            "카테고리 삭제됨 (연결된 할일은 미분류로 이동)",
                        ));
                    }
                    Err(e) => {
                        self.state.toast =
                            Some(Toast::error(format!("카테고리 삭제 실패: {e}")));
                    }
                }
            }
        }
    }

    fn dispatch_toolbar(&mut self, action: toolbar::ToolbarAction) {
        match action {
            toolbar::ToolbarAction::None => {}
            toolbar::ToolbarAction::SearchChanged(s) => self.state.search = s,
            toolbar::ToolbarAction::ClearSearch => self.state.search.clear(),
            toolbar::ToolbarAction::SortChanged(s) => self.state.sort_by = s,
            toolbar::ToolbarAction::PriorityFilterChanged(p) => self.state.filter_priority = p,
            toolbar::ToolbarAction::DueFilterChanged(d) => self.state.filter_due = d,
            toolbar::ToolbarAction::ToggleDark => {
                self.state.dark_mode = !self.state.dark_mode;
            }
            toolbar::ToolbarAction::ExportRequested => {
                // 실제 export 처리는 update() 끝에서 export_requested 플래그를
                // 보고 한 번만 실행한다 (단축키 Ctrl+S 와 통일된 진입점).
                self.state.export_requested = true;
            }
            toolbar::ToolbarAction::ExportCsvRequested => {
                self.state.export_csv_requested = true;
            }
            toolbar::ToolbarAction::ImportRequested => {
                self.state.import_requested = true;
            }
            toolbar::ToolbarAction::OpenAddModal => {
                self.state.form_buffer = TodoFormData::default();
                self.state.tag_input.clear();
                self.state.modal.enter_add();
            }
        }
    }

    fn dispatch_tabs(&mut self, action: tabs::TabsAction) {
        match action {
            tabs::TabsAction::None => {}
            tabs::TabsAction::SwitchTab(t) => {
                // QA-02: 탭과 카테고리는 독립 필터 (TRD §6).
                self.state.active_tab = t;
            }
            tabs::TabsAction::ClearCategory => self.state.selected_cat_id = None,
            tabs::TabsAction::DeleteDone => match db::todo_repo::delete_done(&self.conn) {
                Ok(n) => {
                    self.state.reload_todos(&self.conn);
                    self.state.reload_stats(&self.conn);
                    self.state.toast = Some(Toast::success(format!("{n}개 항목 삭제됨")));
                }
                Err(e) => {
                    self.state.toast = Some(Toast::error(format!("삭제 실패: {e}")));
                }
            },
        }
    }

    fn dispatch_list(&mut self, result: ui::todo_list::ListResult) {
        // 드래그앤드롭 결과는 카드 단위 액션보다 먼저 처리 (sort_order 갱신
        // 후 reload 한 todos 위에서 다음 프레임 액션을 평가하기 위함).
        if let Some(order) = result.reorder {
            match db::todo_repo::update_sort_order(&mut self.conn, &order) {
                Ok(_) => {
                    self.state.reload_todos(&self.conn);
                }
                Err(e) => {
                    self.state.toast = Some(Toast::error(format!("순서 변경 실패: {e}")));
                }
            }
        }

        for (id, action) in result.actions {
            match action {
                ui::todo_card::CardAction::None => {}
                ui::todo_card::CardAction::Toggle => self.handle_toggle(&id),
                ui::todo_card::CardAction::Edit => self.handle_edit(&id),
                ui::todo_card::CardAction::Delete => self.handle_delete(&id),
                ui::todo_card::CardAction::ToggleExpand => {
                    if self.state.expanded.contains(&id) {
                        self.state.expanded.remove(&id);
                    } else {
                        self.state.expanded.insert(id);
                    }
                }
                ui::todo_card::CardAction::ToggleSubtask(sub_id) => {
                    if let Err(e) = db::subtask_repo::toggle_subtask(&self.conn, &sub_id) {
                        self.state.toast =
                            Some(Toast::error(format!("서브태스크 토글 실패: {e}")));
                    } else {
                        self.state.reload_todos(&self.conn);
                    }
                }
                ui::todo_card::CardAction::AddSubtask(title) => {
                    if let Err(e) = db::subtask_repo::add_subtask(&self.conn, &id, &title) {
                        self.state.toast =
                            Some(Toast::error(format!("서브태스크 추가 실패: {e}")));
                    } else {
                        self.state.reload_todos(&self.conn);
                        self.state.reload_stats(&self.conn);
                    }
                }
                ui::todo_card::CardAction::DeleteSubtask(sub_id) => {
                    if let Err(e) = db::subtask_repo::delete_subtask(&self.conn, &sub_id) {
                        self.state.toast =
                            Some(Toast::error(format!("서브태스크 삭제 실패: {e}")));
                    } else {
                        self.state.reload_todos(&self.conn);
                        self.state.reload_stats(&self.conn);
                    }
                }
            }
        }
    }

    fn dispatch_modal(&mut self, action: ui::todo_modal::ModalAction) {
        match action {
            ui::todo_modal::ModalAction::None => {}
            ui::todo_modal::ModalAction::Cancel => {
                self.state.modal.close();
                self.state.tag_input.clear();
            }
            ui::todo_modal::ModalAction::Save(form) => {
                let result = match &self.state.modal {
                    ModalState::Add => db::todo_repo::create_todo(&mut self.conn, &form),
                    ModalState::Edit(t) => {
                        let id = t.id.clone();
                        db::todo_repo::update_todo(&mut self.conn, &id, &form)
                    }
                    ModalState::Closed => return,
                };
                match result {
                    Ok(todo) => {
                        // 반복 일정 + 마감일 조합으로 서브태스크가 자동 시드된 경우
                        // 사용자가 결과를 즉시 확인할 수 있도록 카드를 펼쳐둔다.
                        if !todo.subtasks.is_empty() {
                            self.state.expanded.insert(todo.id.clone());
                        }
                        self.state.modal.close();
                        self.state.tag_input.clear();
                        self.state.reload_todos(&self.conn);
                        self.state.reload_stats(&self.conn);
                        let msg = if !todo.subtasks.is_empty()
                            && todo.recurrence != crate::models::Recurrence::None
                        {
                            format!("저장됨 — 서브태스크 {}개 자동 생성", todo.subtasks.len())
                        } else {
                            "저장되었습니다".to_string()
                        };
                        self.state.toast = Some(Toast::success(msg));
                    }
                    Err(e) => {
                        self.state.toast = Some(Toast::error(format!("저장 실패: {e}")));
                    }
                }
            }
        }
    }

    /// 낙관적 토글 — TRD §8 .
    fn handle_toggle(&mut self, id: &str) {
        // 1. 메모리 즉시 반영. 롤백을 위해 `prev_status` 와 `prev_done_at` 둘 다 캡처.
        // (QA-01: Done→Pending 토글이 실패할 때 done_at 을 무조건 None 으로 덮으면
        //  완료 시점이 사라져 통계/스트릭이 망가진다.)
        let prev = self
            .state
            .todos
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.status, t.done_at));
        if let Some(t) = self.state.todos.iter_mut().find(|t| t.id == id) {
            t.status = match t.status {
                Status::Pending => Status::Done,
                Status::Done => Status::Pending,
            };
            t.done_at = if t.status == Status::Done {
                Some(Utc::now())
            } else {
                None
            };
        }

        // 2. DB 동기 호출.
        match db::todo_repo::toggle_todo(&mut self.conn, id) {
            Ok(updated) => {
                // 토글로 인해 새 인스턴스(반복일정 재생성)가 생성됐을 수 있으므로
                // 통계뿐 아니라 todos 도 다시 읽는다.
                self.state.reload_todos(&self.conn);
                self.state.reload_stats(&self.conn);
                // 사용자가 양방향 토글을 인지하도록 새 상태를 토스트로 알린다.
                let msg = match updated.status {
                    Status::Pending => "진행중으로 되돌렸습니다",
                    Status::Done => "완료 처리됨",
                };
                self.state.toast = Some(Toast::success(msg));
            }
            Err(e) => {
                // 3. 롤백 — done_at 도 함께 복원.
                if let (Some((prev_status, prev_done_at)), Some(t)) = (
                    prev,
                    self.state.todos.iter_mut().find(|t| t.id == id),
                ) {
                    t.status = prev_status;
                    t.done_at = prev_done_at;
                }
                self.state.toast = Some(Toast::error(format!("토글 실패: {e}")));
            }
        }
    }

    fn handle_edit(&mut self, id: &str) {
        if let Some(t) = self.state.todos.iter().find(|t| t.id == id).cloned() {
            self.state.form_buffer = TodoFormData {
                title: t.title.clone(),
                note: t.note.clone(),
                category_id: t.category_id.clone(),
                priority: t.priority,
                due_date: t.due_date,
                recurrence: t.recurrence,
                tags: t.tags.clone(),
            };
            self.state.modal.enter_edit(t);
        }
    }

    fn handle_delete(&mut self, id: &str) {
        match db::todo_repo::delete_todo(&self.conn, id) {
            Ok(_) => {
                self.state.reload_todos(&self.conn);
                self.state.reload_stats(&self.conn);
                self.state.toast = Some(Toast::success("항목이 삭제되었습니다"));
            }
            Err(e) => {
                self.state.toast = Some(Toast::error(format!("삭제 실패: {e}")));
            }
        }
    }

    fn dispatch_category_modal(&mut self, action: category_modal::CategoryModalAction) {
        match action {
            category_modal::CategoryModalAction::None => {}
            category_modal::CategoryModalAction::Cancel => {
                self.state.category_modal.close();
            }
            category_modal::CategoryModalAction::Save { name, color } => {
                let result = match &self.state.category_modal {
                    CategoryModalState::Add => {
                        db::category_repo::create_category(&self.conn, &name, &color)
                            .map(|_| "카테고리가 추가되었습니다")
                    }
                    CategoryModalState::Edit(cat) => {
                        db::category_repo::update_category(&self.conn, &cat.id, &name, &color)
                            .map(|_| "카테고리가 수정되었습니다")
                    }
                    CategoryModalState::Closed => return,
                };
                match result {
                    Ok(msg) => {
                        self.state.category_modal.close();
                        self.state.reload_categories(&self.conn);
                        // 카테고리 색/이름이 todo 카드 표시에도 영향을 주므로 같이 갱신.
                        self.state.reload_todos(&self.conn);
                        self.state.toast = Some(Toast::success(msg));
                    }
                    Err(e) => {
                        self.state.toast =
                            Some(Toast::error(format!("카테고리 저장 실패: {e}")));
                    }
                }
            }
            category_modal::CategoryModalAction::Delete => {
                if let CategoryModalState::Edit(cat) = self.state.category_modal.clone() {
                    match db::category_repo::delete_category(&self.conn, &cat.id) {
                        Ok(_) => {
                            if self.state.selected_cat_id.as_deref() == Some(&cat.id) {
                                self.state.selected_cat_id = None;
                            }
                            self.state.category_modal.close();
                            self.state.reload_categories(&self.conn);
                            self.state.reload_todos(&self.conn);
                            self.state.toast = Some(Toast::success(
                                "카테고리 삭제됨 (연결된 할일은 미분류로 이동)",
                            ));
                        }
                        Err(e) => {
                            self.state.toast =
                                Some(Toast::error(format!("카테고리 삭제 실패: {e}")));
                        }
                    }
                }
            }
        }
    }

    /// 가져오기 — 파일 선택 다이얼로그를 띄우고, 선택되면 JSON 본문을 읽어
    /// 확인 모달(병합/덮어쓰기) 단계로 넘긴다. 사용자 취소는 토스트 없이 종료.
    fn handle_import_request(&mut self) {
        let chosen = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file();
        let path = match chosen {
            Some(p) => p,
            None => return,
        };
        match std::fs::read_to_string(&path) {
            Ok(json) => {
                self.state.import_confirm = ImportConfirmState::Pending(json);
            }
            Err(e) => {
                self.state.toast =
                    Some(Toast::error(format!("파일을 읽을 수 없습니다: {e}")));
            }
        }
    }

    /// 병합/덮어쓰기 확인 모달. `egui::Window` 로 그린다.
    fn render_import_confirm(&mut self, ctx: &egui::Context) {
        let json = match &self.state.import_confirm {
            ImportConfirmState::Pending(s) => s.clone(),
            ImportConfirmState::Hidden => return,
        };

        let screen = ctx.screen_rect();
        let painter = ctx
            .layer_painter(egui::LayerId::new(egui::Order::Background, "import_dim".into()));
        painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(140));

        let mut chosen: Option<import_json::ImportMode> = None;
        let mut canceled = false;
        egui::Window::new("가져오기")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("기존 데이터를 어떻게 처리할까요?");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("병합 (기존 유지)").clicked() {
                        chosen = Some(import_json::ImportMode::Merge);
                    }
                    if ui.button("덮어쓰기").clicked() {
                        chosen = Some(import_json::ImportMode::Overwrite);
                    }
                    if ui.button("취소").clicked() {
                        canceled = true;
                    }
                });
            });

        if canceled {
            self.state.import_confirm = ImportConfirmState::Hidden;
            return;
        }
        if let Some(mode) = chosen {
            self.state.import_confirm = ImportConfirmState::Hidden;
            match import_json::import(&mut self.conn, &json, mode) {
                Ok(s) => {
                    self.state.reload_categories(&self.conn);
                    self.state.reload_todos(&self.conn);
                    self.state.reload_stats(&self.conn);
                    self.state.toast = Some(Toast::success(format!(
                        "가져오기 완료 (카테고리 {}, 할일 {}, 서브태스크 {}, 태그 {})",
                        s.categories_imported,
                        s.todos_imported,
                        s.subtasks_imported,
                        s.tags_imported,
                    )));
                }
                Err(e) => {
                    self.state.toast = Some(Toast::error(format!("가져오기 실패: {e}")));
                }
            }
        }
    }

    /// 트레이 메뉴 이벤트를 폴링해서 디스패치.
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    fn dispatch_tray_events(&mut self, ctx: &egui::Context) {
        let events = match &self.tray {
            Some(h) => h.poll_events(),
            None => return,
        };
        for ev in events {
            match ev {
                TrayEvent::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayEvent::QuickAdd => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.state.form_buffer = TodoFormData::default();
                    self.state.tag_input.clear();
                    self.state.modal.enter_add();
                }
                TrayEvent::Quit => {
                    self.state.force_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// 윈도우 [x] 가로채기 — 트레이가 살아있고 `minimize_to_tray` 가
    /// true 이며 사용자가 트레이 "종료" 를 누른 게 아니면 종료 대신 숨김.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_req = ctx.input(|i| i.viewport().close_requested());
        if !close_req {
            return;
        }
        if self.state.force_quit {
            // 트레이 종료 메뉴가 일으킨 닫기 — 그대로 종료.
            return;
        }
        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        let has_tray = self.tray.is_some();
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        let has_tray = false;

        if has_tray && self.state.minimize_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    /// JSON 내보내기 처리. `rfd::FileDialog::save_file()` 은 OS 다이얼로그
    /// 표시 동안 UI 스레드를 블로킹한다. Phase 1 단일 사용자 환경에서는
    /// 충분히 허용 가능하며 (TRD §1.2), Phase 2 에서 별도 스레드로 분리할
    /// 여지가 있다.
    fn handle_export(&mut self) {
        let payload = match export_json::build(&self.conn) {
            Ok(p) => p,
            Err(e) => {
                self.state.toast = Some(Toast::error(format!("내보내기 실패: {e}")));
                return;
            }
        };
        let json = match export_json::to_pretty_json(&payload) {
            Ok(s) => s,
            Err(e) => {
                self.state.toast = Some(Toast::error(format!("직렬화 실패: {e}")));
                return;
            }
        };
        // 블로킹 — Phase 1 의 의도된 트레이드오프.
        let chosen = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("mytodo-export.json")
            .save_file();
        match chosen {
            Some(path) => match std::fs::write(&path, json) {
                Ok(_) => {
                    self.state.toast = Some(Toast::success(format!(
                        "내보내기 완료: {}",
                        path.display()
                    )));
                }
                Err(e) => {
                    self.state.toast = Some(Toast::error(format!("파일 쓰기 실패: {e}")));
                }
            },
            None => {
                // 사용자 취소 — 토스트 없이 조용히 종료.
            }
        }
    }

    fn handle_export_csv(&mut self) {
        let bytes = match export_csv::build(&self.conn) {
            Ok(b) => b,
            Err(e) => {
                self.state.toast = Some(Toast::error(format!("CSV 생성 실패: {e}")));
                return;
            }
        };
        let chosen = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name("mytodo-export.csv")
            .save_file();
        if let Some(path) = chosen {
            match std::fs::write(&path, bytes) {
                Ok(_) => {
                    self.state.toast = Some(Toast::success(format!(
                        "CSV 내보내기 완료: {}",
                        path.display()
                    )));
                }
                Err(e) => {
                    self.state.toast = Some(Toast::error(format!("파일 쓰기 실패: {e}")));
                }
            }
        }
    }
}

fn read_dark_mode(cc: &eframe::CreationContext<'_>) -> Option<bool> {
    cc.storage
        .and_then(|s| s.get_string(STORAGE_DARK_MODE))
        .and_then(|s| s.parse::<bool>().ok())
}

fn detect_system_dark() -> bool {
    matches!(dark_light::detect(), dark_light::Mode::Dark)
}

fn seed_default_categories(conn: &Connection) {
    const DEFAULTS: &[(&str, &str)] = &[
        ("업무", "#6366f1"),
        ("개인", "#22c55e"),
        ("학습", "#f59e0b"),
    ];
    for (name, color) in DEFAULTS {
        if let Err(e) = db::category_repo::create_category(conn, name, color) {
            warn!("기본 카테고리 시드 실패 ({name}): {e}");
        }
    }
}

fn read_onboarded(cc: &eframe::CreationContext<'_>) -> Option<bool> {
    cc.storage
        .and_then(|s| s.get_string(STORAGE_ONBOARDED))
        .and_then(|s| s.parse::<bool>().ok())
}

/// MyTodo.jsx 의 INITIAL_TODOS 와 동일한 형태의 샘플 데이터.
/// 카테고리 시드(`업무`, `개인`, `학습`) 가 이미 있다는 전제로, 이름으로
/// 카테고리 id 를 찾아 매핑한다. 일부가 없어도 None 카테고리로 들어가도록
/// 폴백.
fn seed_sample_todos(conn: &mut Connection, state: &AppState) -> anyhow::Result<()> {
    let work = find_cat_id(state, "업무");
    let personal = find_cat_id(state, "개인");
    let study = find_cat_id(state, "학습");

    let today = chrono::Utc::now().date_naive();
    let plus = |n: i64| today.checked_add_signed(ChronoDuration::days(n));

    // (카테고리, 제목, 메모, 우선순위, 마감일 offset, 반복, 완료 여부, 서브태스크[(title, done)])
    type Sample = (
        Option<String>,
        &'static str,
        &'static str,
        Priority,
        Option<i64>,
        Recurrence,
        bool,
        &'static [(&'static str, bool)],
    );
    let samples: [Sample; 6] = [
        (
            work.clone(),
            "프로젝트 A 기획서 작성",
            "1분기 목표 포함",
            Priority::High,
            Some(2),
            Recurrence::None,
            false,
            &[
                ("목차 작성", true),
                ("내용 작성", false),
                ("검토 및 배포", false),
            ],
        ),
        (
            work,
            "주간 보고 초안 작성",
            "",
            Priority::Medium,
            Some(5),
            Recurrence::Weekly,
            false,
            &[],
        ),
        (
            personal.clone(),
            "운동하기",
            "30분 유산소 + 스트레칭",
            Priority::Low,
            Some(0),
            Recurrence::Daily,
            true,
            &[],
        ),
        (
            study.clone(),
            "책 읽기 (30분)",
            "",
            Priority::None,
            Some(-1),
            Recurrence::None,
            false,
            &[],
        ),
        (
            study,
            "React 강의 수강",
            "3강까지 완료 목표",
            Priority::Medium,
            Some(10),
            Recurrence::None,
            false,
            &[("1강 시청", true), ("2강 시청", true), ("3강 시청", false)],
        ),
        (
            personal,
            "마트 장보기",
            "우유, 달걀, 과일",
            Priority::Low,
            Some(1),
            Recurrence::None,
            false,
            &[],
        ),
    ];

    for (cat_id, title, note, priority, due_offset, recurrence, done, subs) in samples {
        let form = TodoFormData {
            title: title.to_string(),
            note: note.to_string(),
            category_id: cat_id,
            priority,
            due_date: due_offset.and_then(plus),
            recurrence,
            tags: Vec::new(),
        };
        let created = match db::todo_repo::create_todo(conn, &form) {
            Ok(t) => t,
            Err(e) => {
                warn!("샘플 todo 생성 실패 ({title}): {e}");
                continue;
            }
        };
        for (sub_title, sub_done) in subs {
            match db::subtask_repo::add_subtask(conn, &created.id, sub_title) {
                Ok(s) if *sub_done => {
                    if let Err(e) = db::subtask_repo::toggle_subtask(conn, &s.id) {
                        warn!("샘플 서브태스크 토글 실패: {e}");
                    }
                }
                Ok(_) => {}
                Err(e) => warn!("샘플 서브태스크 추가 실패: {e}"),
            }
        }
        if done {
            if let Err(e) = db::todo_repo::toggle_todo(conn, &created.id) {
                warn!("샘플 todo 완료 토글 실패: {e}");
            }
        }
    }
    Ok(())
}

fn find_cat_id(state: &AppState, name: &str) -> Option<String> {
    state
        .categories
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.id.clone())
}

