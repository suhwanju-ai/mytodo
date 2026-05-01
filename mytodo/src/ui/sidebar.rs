//! 좌측 사이드바 — 네비게이션 + 카테고리 + 통계 패널 + 오늘 진행률.

use egui::{Color32, Frame, Layout, RichText, Rounding, Stroke};

use crate::models::{Category, Status};
use crate::state::{AppState, Tab};
use crate::theme::tokens;
use crate::ui::stats_panel;
use crate::ui::widgets::{badge, color_dot, progress_bar};

#[derive(Debug, Clone)]
pub enum SidebarAction {
    None,
    SwitchTab(Tab),
    SelectCategory(Option<String>),
    OpenAddCategory,
    EditCategory(Category),
    #[allow(dead_code)]
    // 현재 UI 는 카테고리 모달 안의 삭제 버튼만 사용한다. 사이드바 수준의
    // 빠른 삭제는 향후 컨텍스트 메뉴 도입 시 활성화될 자리.
    DeleteCategory(String),
    ToggleStatsPanel,
}

/// 사이드바 본체. `state.show_stats` 가 없어 internal flag 는 ui_id 기반으로 보존.
pub fn show(ui: &mut egui::Ui, state: &AppState) -> SidebarAction {
    let mut action = SidebarAction::None;

    // 로고
    Frame::none()
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let logo_size = egui::vec2(28.0, 28.0);
                let (rect, _) = ui.allocate_exact_size(logo_size, egui::Sense::hover());
                ui.painter().rect_filled(rect, Rounding::same(8.0), tokens::ACCENT);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "✓",
                    egui::FontId::proportional(14.0),
                    Color32::WHITE,
                );
                ui.label(
                    RichText::new("MyTodo")
                        .size(17.0)
                        .strong(),
                );
            });
        });
    ui.separator();

    // 네비게이션
    Frame::none()
        .inner_margin(egui::Margin::symmetric(8.0, 8.0))
        .show(ui, |ui| {
            let counts = (
                state.todos.len(),
                state.todos.iter().filter(|t| t.status == Status::Pending).count(),
                state.todos.iter().filter(|t| t.status == Status::Done).count(),
            );
            let no_cat = state.selected_cat_id.is_none();

            if nav_button(ui, "📥", "전체", counts.0, state.active_tab == Tab::All && no_cat).clicked() {
                action = SidebarAction::SwitchTab(Tab::All);
            }
            if nav_button(ui, "○", "진행중", counts.1, state.active_tab == Tab::Pending && no_cat).clicked() {
                action = SidebarAction::SwitchTab(Tab::Pending);
            }
            if nav_button(ui, "●", "완료", counts.2, state.active_tab == Tab::Done && no_cat).clicked() {
                action = SidebarAction::SwitchTab(Tab::Done);
            }
        });

    // 카테고리 섹션 — 헤더에 "+" 버튼 추가, 행에 ✎ 편집 아이콘 노출.
    Frame::none()
        .inner_margin(egui::Margin {
            left: 12.0,
            right: 12.0,
            top: 8.0,
            bottom: 4.0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("카테고리")
                        .size(12.0)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let plus = egui::Button::new(RichText::new("＋").size(13.0)).frame(false);
                    if ui.add(plus).on_hover_text("카테고리 추가").clicked() {
                        action = SidebarAction::OpenAddCategory;
                    }
                });
            });
        });
    Frame::none()
        .inner_margin(egui::Margin::symmetric(8.0, 0.0))
        .show(ui, |ui| {
            for cat in &state.categories {
                let count = state
                    .todos
                    .iter()
                    .filter(|t| t.category_id.as_deref() == Some(&cat.id))
                    .count();
                let active = state.selected_cat_id.as_deref() == Some(&cat.id);
                let (row_resp, edit_clicked) = category_row(ui, cat, count, active);
                if edit_clicked {
                    action = SidebarAction::EditCategory(cat.clone());
                } else if row_resp.clicked() {
                    action = SidebarAction::SelectCategory(Some(cat.id.clone()));
                }
            }
        });

    // 통계 토글 — `state.stats_panel_open` 이 영속적인 표시 플래그.
    section_label(ui, "통계");
    let stats_open = state.stats_panel_open;
    Frame::none()
        .inner_margin(egui::Margin::symmetric(8.0, 0.0))
        .show(ui, |ui| {
            let arrow = if stats_open { "▼" } else { "▶" };
            if nav_button(ui, "📊", &format!("진행 현황   {arrow}"), 0, stats_open).clicked() {
                action = SidebarAction::ToggleStatsPanel;
            }
        });
    if stats_open {
        stats_panel::show(ui, state);
    }

    // 하단 진행률 + 스트릭 (남은 공간 채우기)
    ui.with_layout(Layout::bottom_up(egui::Align::Min), |ui| {
        Frame::none()
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.separator();
                ui.add_space(4.0);

                let total = state.todos.len();
                let done = state.todos.iter().filter(|t| t.status == Status::Done).count();
                ui.label(
                    RichText::new(format!("전체 {done}/{total} 완료"))
                        .size(12.0)
                        .weak(),
                );

                let today_total = state.stats.today_total;
                let today_done = state.stats.today_done.min(today_total);
                let ratio = if today_total == 0 {
                    0.0
                } else {
                    today_done as f32 / today_total as f32
                };
                progress_bar::show(ui, ratio, ui.available_width().max(80.0), 5.0);

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("오늘 {today_done}/{today_total}"))
                            .size(13.0)
                            .weak(),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("🔥 {}일 연속", state.stats.streak))
                                .size(13.0)
                                .color(tokens::DUE_TODAY),
                        );
                    });
                });
            });
    });

    action
}

fn section_label(ui: &mut egui::Ui, label: &str) {
    Frame::none()
        .inner_margin(egui::Margin {
            left: 12.0,
            right: 12.0,
            top: 8.0,
            bottom: 4.0,
        })
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .size(12.0)
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
        });
}

fn nav_button(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    count: usize,
    active: bool,
) -> egui::Response {
    let bg = if active {
        Color32::from_rgba_unmultiplied(99, 102, 241, 38)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens::ACCENT_HOVER
    } else {
        ui.visuals().weak_text_color()
    };

    let resp = Frame::none()
        .fill(bg)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).size(14.0).color(fg));
                ui.label(RichText::new(label).size(14.0).color(fg));
                if count > 0 {
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        badge::count_badge(ui, count);
                    });
                }
            });
        })
        .response;
    resp.interact(egui::Sense::click())
}

/// 카테고리 행. 행 자체와 "✎ 편집" 아이콘을 분리해서 클릭 의도를 구분한다.
/// 반환: (행 클릭 응답, 편집 아이콘 클릭 여부).
fn category_row(
    ui: &mut egui::Ui,
    cat: &Category,
    count: usize,
    active: bool,
) -> (egui::Response, bool) {
    let bg = if active {
        Color32::from_rgba_unmultiplied(99, 102, 241, 38)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens::ACCENT_HOVER
    } else {
        ui.visuals().weak_text_color()
    };

    let mut edit_clicked = false;
    let resp = Frame::none()
        .fill(bg)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                color_dot::show(ui, &cat.color, 8.0);
                ui.add_space(4.0);
                ui.label(RichText::new(&cat.name).size(14.0).color(fg));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let edit = egui::Button::new(RichText::new("✎").size(13.0)).frame(false);
                    if ui.add(edit).on_hover_text("편집/삭제").clicked() {
                        edit_clicked = true;
                    }
                    badge::count_badge(ui, count);
                });
            });
        })
        .response;
    (resp.interact(egui::Sense::click()), edit_clicked)
}
