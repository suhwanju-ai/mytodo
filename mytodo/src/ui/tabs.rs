//! 메인 영역 상단의 탭 바 — 전체/진행중/완료 + 선택된 카테고리 칩.

use egui::{Color32, Frame, RichText, Stroke};

use crate::models::Status;
use crate::state::{AppState, Tab};
use crate::theme::tokens;

#[derive(Debug, Clone)]
pub enum TabsAction {
    None,
    SwitchTab(Tab),
    ClearCategory,
    DeleteDone,
}

/// 탭 바를 그리고 사용자 액션을 반환.
pub fn show(ui: &mut egui::Ui, state: &AppState) -> TabsAction {
    let mut action = TabsAction::None;

    let counts = (
        state.todos.len(),
        state.todos.iter().filter(|t| t.status == Status::Pending).count(),
        state.todos.iter().filter(|t| t.status == Status::Done).count(),
    );
    let has_done = counts.2 > 0;

    Frame::none()
        .inner_margin(egui::Margin::symmetric(14.0, 0.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if tab_button(ui, "전체", counts.0, state.active_tab == Tab::All).clicked() {
                    action = TabsAction::SwitchTab(Tab::All);
                }
                if tab_button(ui, "진행중", counts.1, state.active_tab == Tab::Pending).clicked() {
                    action = TabsAction::SwitchTab(Tab::Pending);
                }
                if tab_button(ui, "완료", counts.2, state.active_tab == Tab::Done).clicked() {
                    action = TabsAction::SwitchTab(Tab::Done);
                }

                if let Some(cat_id) = state.selected_cat_id.as_deref() {
                    if let Some(cat) = state.categories.iter().find(|c| c.id == cat_id) {
                        ui.add_space(8.0);
                        if category_chip(ui, &cat.name).clicked() {
                            action = TabsAction::ClearCategory;
                        }
                    }
                }

                if has_done {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let resp = ui.add(
                            egui::Button::new(
                                RichText::new("완료 항목 삭제")
                                    .size(13.0)
                                    .color(Color32::from_rgb(248, 113, 113)),
                            )
                            .frame(false),
                        );
                        if resp.clicked() {
                            action = TabsAction::DeleteDone;
                        }
                    });
                }
            });
        });

    ui.separator();
    action
}

fn tab_button(ui: &mut egui::Ui, label: &str, count: usize, active: bool) -> egui::Response {
    let color = if active {
        tokens::ACCENT_HOVER
    } else {
        ui.visuals().weak_text_color()
    };
    let underline = if active {
        tokens::ACCENT
    } else {
        Color32::TRANSPARENT
    };

    let text = RichText::new(format!("{label}  {count}")).size(14.0).color(color);
    let resp = ui.add(egui::Button::new(text).frame(false));

    let rect = resp.rect;
    let painter = ui.painter();
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(2.0, underline),
    );
    resp
}

fn category_chip(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let text = RichText::new(format!("{name}  ✕"))
        .size(13.0)
        .color(tokens::ACCENT_HOVER);
    ui.add(egui::Button::new(text).frame(false))
}
