//! 카테고리 추가/수정 모달 (TASK-042).
//!
//! `todo_modal` 과 동일한 dim + `egui::Window` 패턴.
//! 색상은 미리 정의된 8색 팔레트에서 클릭 선택, 선택된 색에는 체크 표시.
//! UI 위젯 invariant 에 따라 DB 호출은 하지 않고 `CategoryModalAction` 만 반환한다.

use egui::{Align2, Color32, LayerId, Order, RichText, Sense, TextEdit, Vec2, Window};

use crate::state::{AppState, CategoryModalState};
use crate::ui::widgets::color_dot;

/// 카테고리 추가/수정 시 사용하는 8색 팔레트 (TASK-042 명세).
pub const CATEGORY_PALETTE: [&str; 8] = [
    "#6366f1", "#22c55e", "#f59e0b", "#ef4444",
    "#0ea5e9", "#a855f7", "#ec4899", "#64748b",
];

#[derive(Debug, Clone)]
pub enum CategoryModalAction {
    None,
    Save { name: String, color: String },
    Delete,
    Cancel,
}

/// 카테고리 모달이 열려 있을 때만 호출된다.
pub fn show(ctx: &egui::Context, state: &mut AppState) -> CategoryModalAction {
    if matches!(state.category_modal, CategoryModalState::Closed) {
        return CategoryModalAction::None;
    }

    // 배경 dim — todo_modal 과 동일.
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Background, "cat_modal_dim".into()));
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(140));

    let title = match &state.category_modal {
        CategoryModalState::Add => "새 카테고리",
        CategoryModalState::Edit(_) => "카테고리 수정",
        CategoryModalState::Closed => return CategoryModalAction::None,
    };
    let is_edit = matches!(state.category_modal, CategoryModalState::Edit(_));

    let mut action = CategoryModalAction::None;

    Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(360.0)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("이름 *").size(12.0).strong());
            let resp = ui.add(
                TextEdit::singleline(&mut state.category_form_name)
                    .hint_text("카테고리 이름")
                    .desired_width(f32::INFINITY),
            );
            // 첫 프레임에만 포커스 — 매 프레임 강탈 방지 (todo_modal 과 동일).
            if ui.memory(|m| m.focused().is_none()) {
                resp.request_focus();
            }

            ui.add_space(10.0);

            ui.label(RichText::new("색상").size(12.0).strong());
            ui.add_space(2.0);

            // 8색 팔레트 — 4 x 2 그리드.
            ui.horizontal_wrapped(|ui| {
                for hex in CATEGORY_PALETTE.iter() {
                    let selected = state.category_form_color.eq_ignore_ascii_case(hex);
                    if palette_dot(ui, hex, selected).clicked() {
                        state.category_form_color = (*hex).to_string();
                    }
                    ui.add_space(4.0);
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let title_ok = !state.category_form_name.trim().is_empty();
                let save_label = if is_edit { "저장" } else { "추가" };

                let save_btn = egui::Button::new(
                    RichText::new(save_label).strong().color(Color32::WHITE),
                )
                .fill(if title_ok {
                    crate::theme::tokens::ACCENT
                } else {
                    Color32::from_rgb(75, 85, 99)
                });

                if ui.add_enabled(title_ok, save_btn).clicked() {
                    action = CategoryModalAction::Save {
                        name: state.category_form_name.trim().to_string(),
                        color: state.category_form_color.clone(),
                    };
                }

                if ui.button("취소").clicked() {
                    action = CategoryModalAction::Cancel;
                }

                if is_edit {
                    ui.add_space(6.0);
                    let del_btn = egui::Button::new(
                        RichText::new("삭제").color(Color32::from_rgb(239, 68, 68)),
                    );
                    if ui.add(del_btn).clicked() {
                        action = CategoryModalAction::Delete;
                    }
                }
            });
        });

    action
}

/// 클릭 가능한 색상 도트 + 선택 표시 (체크).
fn palette_dot(ui: &mut egui::Ui, hex: &str, selected: bool) -> egui::Response {
    let size = Vec2::splat(28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let color = color_dot::parse_hex(hex);
        let painter = ui.painter();
        painter.circle_filled(rect.center(), 12.0, color);
        if selected {
            painter.circle_stroke(
                rect.center(),
                13.0,
                egui::Stroke::new(2.0, Color32::WHITE),
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "✓",
                egui::FontId::proportional(14.0),
                Color32::WHITE,
            );
        }
        if resp.hovered() {
            painter.circle_stroke(
                rect.center(),
                13.0,
                egui::Stroke::new(1.5, Color32::from_white_alpha(180)),
            );
        }
    }
    resp
}
