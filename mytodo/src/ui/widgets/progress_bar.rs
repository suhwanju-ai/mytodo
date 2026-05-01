//! 작은 ProgressBar 헬퍼.

use egui::{Color32, Rounding, Sense, Vec2};

use crate::theme::tokens;

/// 0.0..=1.0 비율을 받아 width × height 픽셀 막대를 그린다.
pub fn show(ui: &mut egui::Ui, ratio: f32, width: f32, height: f32) {
    show_colored(ui, ratio, width, height, tokens::ACCENT);
}

/// 색상 지정 가능한 변형 (카테고리 색상 적용 시 사용).
pub fn show_colored(ui: &mut egui::Ui, ratio: f32, width: f32, height: f32, fill: Color32) {
    let r = ratio.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let dark = ui.visuals().dark_mode;
    let bg = if dark {
        Color32::from_rgb(48, 54, 61)
    } else {
        Color32::from_rgb(226, 232, 240)
    };

    let painter = ui.painter();
    let rounding = Rounding::same(height * 0.5);
    painter.rect_filled(rect, rounding, bg);

    if r > 0.0 {
        let mut filled = rect;
        filled.set_width(rect.width() * r);
        painter.rect_filled(filled, rounding, fill);
    }
}
