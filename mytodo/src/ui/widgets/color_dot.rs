//! `#RRGGBB` 문자열을 `egui::Color32` 로 변환하고 작은 색상 도트를 그린다.

use egui::{Color32, Sense, Vec2};

use crate::theme::tokens;

/// `"#RRGGBB"` 형식 파싱. 실패 시 indigo-500 으로 폴백.
pub fn parse_hex(hex: &str) -> Color32 {
    let s = hex.trim_start_matches('#');
    if s.len() != 6 {
        return tokens::ACCENT;
    }
    let parse = |i| u8::from_str_radix(&s[i..i + 2], 16).ok();
    match (parse(0), parse(2), parse(4)) {
        (Some(r), Some(g), Some(b)) => Color32::from_rgb(r, g, b),
        _ => tokens::ACCENT,
    }
}

/// 작은 원형 도트를 그린다 (카테고리 색상 표시용).
pub fn show(ui: &mut egui::Ui, hex: &str, diameter: f32) {
    let color = parse_hex(hex);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), diameter * 0.5, color);
    }
}
