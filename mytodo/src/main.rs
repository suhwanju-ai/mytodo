//! MyTodo 데스크탑 앱 진입점.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use mytodo::app::MyTodoApp;
use mytodo::{db, util};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

/// 한글 UI 용 Pretendard Regular (OFL-1.1). 컴파일 타임 임베드 — 설치본
/// 에서도 외부 파일 의존 없이 .exe 단독으로 한글 렌더링 가능.
const KOREAN_FONT: &[u8] = include_bytes!("../assets/fonts/Pretendard-Regular.otf");

fn main() -> eframe::Result<()> {
    init_tracing();
    info!("MyTodo 시작");

    let db_path = util::paths::db_path();
    info!("DB 경로: {}", db_path.display());

    let conn = match db::connection::open(&db_path) {
        Ok(c) => c,
        Err(e) => {
            error!("DB 연결 실패: {e}");
            return Err(eframe::Error::AppCreation(Box::new(std::io::Error::other(
                format!("{e}"),
            ))));
        }
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("MyTodo"),
        ..Default::default()
    };

    eframe::run_native(
        "MyTodo",
        native_options,
        Box::new(move |cc| {
            install_korean_font(&cc.egui_ctx);
            Ok(Box::new(MyTodoApp::new(cc, conn)))
        }),
    )
}

fn init_tracing() {
    let env = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(env).try_init();
}

/// 한글 폰트 적용. `include_bytes!` 로 컴파일 시점에 .exe 안에 묻혀 있어
/// 설치 위치·실행 디렉토리와 무관하게 동작한다.
fn install_korean_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "kr".into(),
        egui::FontData::from_static(KOREAN_FONT),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "kr".into());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("kr".into());
    ctx.set_fonts(fonts);
    info!("한글 폰트(Pretendard) 적용 완료");
}
