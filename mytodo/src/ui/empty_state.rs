//! 빈 상태 안내 위젯. 할일이 없을 때 todo_list 가 호출.

use egui::{Align, Layout, RichText};

/// 가운데 정렬된 빈-상태 화면.
pub fn show(ui: &mut egui::Ui) {
    ui.add_space(40.0);
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.label(RichText::new("📥").size(36.0).weak());
        ui.add_space(8.0);
        ui.label(RichText::new("할일이 없습니다").size(15.0));
        ui.add_space(4.0);
        ui.label(
            RichText::new("+ 새 할일 버튼으로 시작하세요")
                .size(13.0)
                .weak(),
        );
    });
}
