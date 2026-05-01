//! 우선순위 / 일반 텍스트 뱃지 위젯.

use egui::{Color32, RichText, Rounding, Stroke};

use crate::models::Priority;
use crate::theme::tokens;

/// 우선순위 뱃지. priority == None 이면 그리지 않는다.
pub fn priority_badge(ui: &mut egui::Ui, priority: Priority) {
    if priority == Priority::None {
        return;
    }
    let bg = tokens::priority_bg(priority);
    let fg = tokens::priority_fg(priority);
    let label = tokens::priority_label(priority);
    pill(ui, label, bg, fg);
}

/// 임의 색상 pill (작은 라벨 뱃지).
pub fn pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    let frame = egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(egui::Margin::symmetric(7.0, 1.0))
        .stroke(Stroke::NONE);
    frame.show(ui, |ui| {
        ui.label(RichText::new(text).size(12.0).color(fg).strong());
    });
}

/// 회색 카운트 뱃지 (네비게이션 옆 숫자).
pub fn count_badge(ui: &mut egui::Ui, count: usize) {
    let dark = ui.visuals().dark_mode;
    let bg = if dark {
        Color32::from_rgb(33, 38, 45)
    } else {
        Color32::from_rgb(241, 245, 249)
    };
    let fg = ui.visuals().weak_text_color();
    pill(ui, &count.to_string(), bg, fg);
}
