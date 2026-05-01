//! 온보딩 모달 (TASK-055).
//!
//! 최초 실행 시 한 번만 표시되는 환영 모달. 4가지 핵심 사용법 안내 후
//! 사용자가 "시작하기" 버튼을 누르면 닫힌다. 호출자(`app.rs`) 가 반환된
//! `OnboardingAction` 을 보고 `state.onboarded = true` 로 마킹한다.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingAction {
    #[default]
    None,
    Dismiss,
}

pub fn show(ctx: &egui::Context) -> OnboardingAction {
    // 배경 dim — 다른 modal 들과 동일 패턴.
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        "onboarding_dim".into(),
    ));
    painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(140));

    let mut action = OnboardingAction::None;

    egui::Window::new("MyTodo에 오신 것을 환영합니다 👋")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("간단한 사용법을 안내해 드릴게요.")
                    .size(16.0),
            );
            ui.add_space(10.0);

            bullet(ui, "1. 좌측 사이드바에서 카테고리·전체/진행중/완료 필터를 사용하세요.");
            bullet(ui, "2. 상단 \"+ 새 할일\" 또는 단축키 Ctrl+N 으로 할일을 추가합니다.");
            bullet(ui, "3. 체크박스를 클릭해 완료 처리하면 통계와 스트릭에 반영됩니다.");
            bullet(ui, "4. Ctrl+S 로 모든 데이터를 JSON 백업으로 내보낼 수 있어요.");

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(8.0);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(
                        egui::RichText::new("시작하기")
                            .strong()
                            .size(16.0),
                    )
                    .clicked()
                {
                    action = OnboardingAction::Dismiss;
                }
            });
        });

    action
}

fn bullet(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("•").strong());
        ui.label(text);
    });
    ui.add_space(4.0);
}
