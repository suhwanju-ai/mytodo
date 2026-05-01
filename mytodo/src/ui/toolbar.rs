//! 상단 툴바 — 검색 / 정렬 / 우선순위 필터 / 다크모드 / 내보내기 / 새 할일.

use egui::{ComboBox, RichText, TextEdit};

use crate::models::Priority;
use crate::state::{AppState, DueFilter, PriorityFilter, SortBy};
use crate::theme::tokens;

#[derive(Debug, Clone)]
pub enum ToolbarAction {
    None,
    SearchChanged(String),
    ClearSearch,
    SortChanged(SortBy),
    PriorityFilterChanged(PriorityFilter),
    DueFilterChanged(DueFilter),
    ToggleDark,
    ExportRequested,
    ExportCsvRequested,
    ImportRequested,
    OpenAddModal,
}

/// 툴바를 그리고 사용자 액션을 반환.
pub fn show(ui: &mut egui::Ui, state: &AppState) -> ToolbarAction {
    let mut action = ToolbarAction::None;

    ui.horizontal(|ui| {
        ui.add_space(6.0);

        // 검색 입력
        let mut search_buf = state.search.clone();
        let resp = ui.add(
            TextEdit::singleline(&mut search_buf)
                .hint_text("검색...")
                .desired_width(220.0),
        );
        if state.focus_search {
            resp.request_focus();
        }
        if resp.changed() {
            action = ToolbarAction::SearchChanged(search_buf.clone());
        }
        if !state.search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("✕").size(13.0)).frame(false))
                .clicked()
        {
            action = ToolbarAction::ClearSearch;
        }

        ui.add_space(6.0);

        // 정렬 콤보박스
        let mut sort = state.sort_by;
        ComboBox::from_id_source("toolbar_sort")
            .selected_text(sort_label(sort))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut sort, SortBy::Created, "생성일순");
                ui.selectable_value(&mut sort, SortBy::DueDate, "마감일순");
                ui.selectable_value(&mut sort, SortBy::Priority, "우선순위순");
                ui.selectable_value(&mut sort, SortBy::Title, "제목순");
            });
        if sort != state.sort_by {
            action = ToolbarAction::SortChanged(sort);
        }

        // 우선순위 필터 콤보박스
        let mut filter = state.filter_priority;
        ComboBox::from_id_source("toolbar_priority_filter")
            .selected_text(priority_filter_label(filter))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut filter, PriorityFilter::All, "전체 우선순위");
                ui.selectable_value(&mut filter, PriorityFilter::One(Priority::High), "높음");
                ui.selectable_value(&mut filter, PriorityFilter::One(Priority::Medium), "중간");
                ui.selectable_value(&mut filter, PriorityFilter::One(Priority::Low), "낮음");
                ui.selectable_value(&mut filter, PriorityFilter::One(Priority::None), "없음");
            });
        if filter != state.filter_priority {
            action = ToolbarAction::PriorityFilterChanged(filter);
        }

        // 마감일 필터 콤보박스
        let mut due = state.filter_due;
        ComboBox::from_id_source("toolbar_due_filter")
            .selected_text(due.label())
            .show_ui(ui, |ui| {
                for opt in [
                    DueFilter::All,
                    DueFilter::Today,
                    DueFilter::ThisWeek,
                    DueFilter::Overdue,
                    DueFilter::NoDue,
                    DueFilter::Future,
                ] {
                    ui.selectable_value(&mut due, opt, opt.label());
                }
            });
        if due != state.filter_due {
            action = ToolbarAction::DueFilterChanged(due);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // 새 할일 버튼 (강조)
            let add_btn = egui::Button::new(
                RichText::new("+ 새 할일")
                    .size(14.0)
                    .strong()
                    .color(egui::Color32::WHITE),
            )
            .fill(tokens::ACCENT)
            .rounding(8.0);
            if ui.add(add_btn).clicked() {
                action = ToolbarAction::OpenAddModal;
            }

            // 다크모드 토글
            let icon = if state.dark_mode { "☀" } else { "🌙" };
            let dark_btn = egui::Button::new(RichText::new(icon).size(16.0)).frame(false);
            if ui.add(dark_btn).on_hover_text("테마 전환").clicked() {
                action = ToolbarAction::ToggleDark;
            }

            // JSON 내보내기
            let exp_btn = egui::Button::new(RichText::new("⬇").size(16.0)).frame(false);
            if ui.add(exp_btn).on_hover_text("JSON 내보내기").clicked() {
                action = ToolbarAction::ExportRequested;
            }

            // CSV 내보내기 (TASK-054)
            let csv_btn = egui::Button::new(RichText::new("📑 CSV").size(14.0)).frame(false);
            if ui.add(csv_btn).on_hover_text("CSV 내보내기").clicked() {
                action = ToolbarAction::ExportCsvRequested;
            }

            // JSON 가져오기
            let imp_btn = egui::Button::new(RichText::new("⬆").size(16.0)).frame(false);
            if ui.add(imp_btn).on_hover_text("JSON 가져오기").clicked() {
                action = ToolbarAction::ImportRequested;
            }
        });
    });

    action
}

fn sort_label(s: SortBy) -> &'static str {
    match s {
        SortBy::Created => "생성일순",
        SortBy::DueDate => "마감일순",
        SortBy::Priority => "우선순위순",
        SortBy::Title => "제목순",
    }
}

fn priority_filter_label(f: PriorityFilter) -> &'static str {
    match f {
        PriorityFilter::All => "전체 우선순위",
        PriorityFilter::One(Priority::High) => "높음",
        PriorityFilter::One(Priority::Medium) => "중간",
        PriorityFilter::One(Priority::Low) => "낮음",
        PriorityFilter::One(Priority::None) => "없음",
    }
}
