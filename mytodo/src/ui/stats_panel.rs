//! 사이드바 안에 펼쳐지는 통계 영역 (TASK-049 / TASK-050).
//!
//! `state.stats.by_category` 를 그대로 읽어 카테고리별 진행률 막대와
//! `egui_plot::BarChart` 차트를 동시에 보여준다 (예전에는 카드별 스캐닝으로
//! 직접 집계했지만, 통계는 `db::stats_repo` 한 곳에서만 계산되어야 한다).

use egui::{Color32, Frame, RichText};
use egui_plot::{Bar, BarChart, Plot};

use crate::models::CategoryStat;
use crate::state::AppState;
use crate::theme::tokens;
use crate::ui::widgets::{color_dot, progress_bar};

/// 카테고리별 진행률 + BarChart.
pub fn show(ui: &mut egui::Ui, state: &AppState) {
    Frame::none()
        .inner_margin(egui::Margin {
            left: 14.0,
            right: 14.0,
            top: 4.0,
            bottom: 8.0,
        })
        .show(ui, |ui| {
            for cat in &state.categories {
                let (total, done) = stat_for(&state.stats.by_category, &cat.id);

                ui.horizontal(|ui| {
                    color_dot::show(ui, &cat.color, 6.0);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(&cat.name)
                            .size(13.0)
                            .strong()
                            .color(color_dot::parse_hex(&cat.color)),
                    );
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(format!("{done}/{total}"))
                                    .size(13.0)
                                    .weak(),
                            );
                        },
                    );
                });
                let ratio = if total == 0 {
                    0.0
                } else {
                    done as f32 / total as f32
                };
                progress_bar::show_colored(
                    ui,
                    ratio,
                    ui.available_width().max(80.0),
                    5.0,
                    color_dot::parse_hex(&cat.color),
                );
                ui.add_space(6.0);
            }

            // 카테고리가 1개 이상이면 BarChart 도 같이 표시.
            if !state.categories.is_empty() {
                ui.add_space(4.0);
                category_bar_chart(ui, state);
            }
        });
}

fn stat_for(stats: &[CategoryStat], cat_id: &str) -> (u32, u32) {
    stats
        .iter()
        .find(|s| s.category_id == cat_id)
        .map(|s| (s.total, s.done))
        .unwrap_or((0, 0))
}

/// 카테고리별 total/done BarChart. 작고 가독성 위주.
fn category_bar_chart(ui: &mut egui::Ui, state: &AppState) {
    let mut total_bars: Vec<Bar> = Vec::new();
    let mut done_bars: Vec<Bar> = Vec::new();
    let mut x_labels: Vec<(f64, String)> = Vec::new();

    for (idx, cat) in state.categories.iter().enumerate() {
        let (total, done) = stat_for(&state.stats.by_category, &cat.id);
        let x = idx as f64;
        let color = color_dot::parse_hex(&cat.color);
        let translucent = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90);

        total_bars.push(
            Bar::new(x - 0.18, total as f64)
                .width(0.32)
                .fill(translucent)
                .name(format!("{} 전체", cat.name)),
        );
        done_bars.push(
            Bar::new(x + 0.18, done as f64)
                .width(0.32)
                .fill(if total > 0 { color } else { tokens::ACCENT })
                .name(format!("{} 완료", cat.name)),
        );
        x_labels.push((x, cat.name.clone()));
    }

    let totals = BarChart::new(total_bars).name("전체");
    let dones = BarChart::new(done_bars).name("완료");

    Plot::new("category_bar_chart")
        .height(96.0)
        .show_axes([true, true])
        .show_grid([false, true])
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .show_background(false)
        .x_axis_formatter(move |mark, _range| {
            // X 축의 정수 위치에 카테고리 이름을 노출.
            let v = mark.value;
            x_labels
                .iter()
                .find(|(x, _)| (x - v).abs() < 0.05)
                .map(|(_, n)| n.clone())
                .unwrap_or_default()
        })
        .show(ui, |plot_ui| {
            plot_ui.bar_chart(totals);
            plot_ui.bar_chart(dones);
        });
}
