//! 테마 (TRD §10) — 라이트/다크 visuals + 브랜드 토큰.
//!
//! `apply(ctx, dark)` 는 매 프레임 호출되어도 가벼운 작업이며,
//! 위젯 사이에서 공유되는 색상/스타일 토큰은 `tokens` 모듈에 모아둔다.

use egui::{Color32, Context, FontFamily, FontId, Frame, Margin, Rounding, Stroke, TextStyle};

/// 라이트/다크 테마 적용. TRD §10 의 색상·라운딩을 그대로 옮겼다.
pub fn apply(ctx: &Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    // 브랜드 색상
    visuals.selection.bg_fill = tokens::ACCENT;
    visuals.hyperlink_color = tokens::ACCENT;

    // 모서리 라운딩 8px
    visuals.window_rounding = Rounding::same(8.0);
    visuals.menu_rounding = Rounding::same(8.0);

    // 위젯 라운딩 통일
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.active.rounding = Rounding::same(8.0);
    visuals.widgets.open.rounding = Rounding::same(8.0);

    if dark {
        visuals.panel_fill = Color32::from_rgb(17, 24, 39); // gray-900
        visuals.window_fill = Color32::from_rgb(31, 41, 55); // gray-800
        visuals.extreme_bg_color = Color32::from_rgb(15, 23, 42); // slate-900
        visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(48, 54, 61));
    } else {
        visuals.panel_fill = Color32::from_rgb(255, 255, 255);
        visuals.window_fill = Color32::from_rgb(255, 255, 255);
        visuals.extreme_bg_color = Color32::from_rgb(248, 250, 252);
        visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
    }

    ctx.set_visuals(visuals);

    // 기본 TextStyle 맵을 +2 pt 상향. egui 0.28 의 기본은 Body 14 / Button 14 /
    // Heading 18 / Mono 14 / Small 10. 라벨·버튼·기본 텍스트가 자동 적용된다.
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(16.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
    ]
    .into();
    ctx.set_style(style);
}

// ── 레이아웃 여백 토큰 ────────────────────────────────────────────────────
//
// 모든 패널 inner_margin 의 단일 진실 소스. 한 곳만 바꾸면 전체 화면이
// 같은 비율로 숨 쉬도록 만들기 위함.

/// 좌측 사이드바 inner margin (좌우 18 / 상하 16).
pub fn sidebar_frame(ctx: &Context) -> Frame {
    Frame::side_top_panel(&ctx.style())
        .inner_margin(Margin { left: 18.0, right: 18.0, top: 16.0, bottom: 16.0 })
}

/// 상단 툴바 inner margin (좌우 24 / 상하 12).
pub fn toolbar_frame(ctx: &Context) -> Frame {
    Frame::side_top_panel(&ctx.style())
        .inner_margin(Margin { left: 24.0, right: 24.0, top: 12.0, bottom: 12.0 })
}

/// 탭 바 inner margin (좌우 24 / 상하 8) — 툴바보다 얕게.
pub fn tabs_frame(ctx: &Context) -> Frame {
    Frame::side_top_panel(&ctx.style())
        .inner_margin(Margin { left: 24.0, right: 24.0, top: 8.0, bottom: 8.0 })
}

/// 중앙 todo 목록 inner margin (좌우 28 / 상하 18) — 카드들이 패널
/// 가장자리에 닿지 않게 가장 넉넉하게.
pub fn central_frame(ctx: &Context) -> Frame {
    Frame::central_panel(&ctx.style())
        .inner_margin(Margin { left: 28.0, right: 28.0, top: 18.0, bottom: 18.0 })
}

/// todo 카드 사이의 세로 간격.
pub const CARD_GAP_Y: f32 = 10.0;

/// 위젯 사이에서 공유되는 색상·치수 토큰.
///
/// MyTodo.jsx 의 `PRIORITY` / `tk()` 에서 추출한 값들이다.
pub mod tokens {
    use egui::Color32;

    use crate::models::Priority;

    /// indigo-500. 강조 / 액센트 색상.
    pub const ACCENT: Color32 = Color32::from_rgb(99, 102, 241);
    /// indigo-400. hover/active 보조.
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(129, 140, 248);

    /// 오늘 D-day 라벨 색상 (amber-500).
    pub const DUE_TODAY: Color32 = Color32::from_rgb(245, 158, 11);
    /// 초과 D-day 라벨 색상 (red-400).
    pub const DUE_OVERDUE: Color32 = Color32::from_rgb(248, 113, 113);

    /// 우선순위 dot 색상.
    pub fn priority_dot(p: Priority) -> Color32 {
        match p {
            Priority::High => Color32::from_rgb(239, 68, 68),
            Priority::Medium => Color32::from_rgb(245, 158, 11),
            Priority::Low => Color32::from_rgb(34, 197, 94),
            Priority::None => Color32::from_rgb(107, 114, 128),
        }
    }

    /// 우선순위 뱃지 전경색.
    pub fn priority_fg(p: Priority) -> Color32 {
        match p {
            Priority::High => Color32::from_rgb(248, 113, 113),
            Priority::Medium => Color32::from_rgb(251, 191, 36),
            Priority::Low => Color32::from_rgb(74, 222, 128),
            Priority::None => Color32::from_rgb(156, 163, 175),
        }
    }

    /// 우선순위 뱃지 배경 (반투명).
    pub fn priority_bg(p: Priority) -> Color32 {
        match p {
            Priority::High => Color32::from_rgba_unmultiplied(239, 68, 68, 31),
            Priority::Medium => Color32::from_rgba_unmultiplied(245, 158, 11, 31),
            Priority::Low => Color32::from_rgba_unmultiplied(34, 197, 94, 31),
            Priority::None => Color32::from_rgba_unmultiplied(107, 114, 128, 26),
        }
    }

    /// 우선순위 라벨 (한국어).
    pub fn priority_label(p: Priority) -> &'static str {
        match p {
            Priority::High => "높음",
            Priority::Medium => "중간",
            Priority::Low => "낮음",
            Priority::None => "없음",
        }
    }

}
