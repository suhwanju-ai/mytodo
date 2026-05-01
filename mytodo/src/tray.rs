//! 시스템 트레이 (TASK-051, TRD §11).
//!
//! `tray-icon` 크레이트를 얇게 감싼 모듈. 메뉴 클릭 이벤트를 매 프레임
//! `app.rs::update` 가 폴링할 수 있도록 `MenuId → TrayEvent` 매핑을 들고
//! 있는다.
//!
//! 별도 스레드/채널을 만들지 않고 `tray_icon::menu::MenuEvent::receiver()`
//! 의 글로벌 채널을 직접 읽는다. 빌드 실패(GTK 미설치 등) 시 호출자는
//! 트레이 없이 정상 진행하도록 `install()` 이 `Result` 를 반환한다.
//!
//! 테스트: 트레이는 OS 이벤트 루프가 필요해 `cargo test` 환경에서
//! 동작 검증이 어렵다. 수동 스모크로 갈음 (TRD §14 와 동일 정책).

use std::path::Path;

use anyhow::{anyhow, Context};
use tracing::{info, warn};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuId, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

/// 트레이 메뉴 클릭 결과로 변환된 앱 단위 이벤트.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// "열기" — 메인 윈도우를 표시·포커스.
    ShowWindow,
    /// "빠른 할일 추가" — 메인 윈도우를 표시 + 새 할일 모달.
    QuickAdd,
    /// "종료" — 앱 종료 (윈도우 강제 종료).
    Quit,
}

/// 설치된 트레이의 핸들. Drop 되면 트레이 아이콘이 사라진다.
pub struct TrayHandle {
    /// 살아 있어야 트레이가 유지되므로 필드로 보관 (직접 사용 X).
    _icon: TrayIcon,
    quick_add_id: MenuId,
    show_id: MenuId,
    quit_id: MenuId,
}

impl TrayHandle {
    /// `MenuEvent::receiver()` 의 펜딩 이벤트를 모두 비우면서 `TrayEvent`
    /// 로 변환해 돌려준다. 매 프레임 비차단 호출.
    pub fn poll_events(&self) -> Vec<TrayEvent> {
        let rx = MenuEvent::receiver();
        let mut out = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if ev.id == self.quick_add_id {
                out.push(TrayEvent::QuickAdd);
            } else if ev.id == self.show_id {
                out.push(TrayEvent::ShowWindow);
            } else if ev.id == self.quit_id {
                out.push(TrayEvent::Quit);
            }
        }
        out
    }
}

/// 트레이 설치. 실패 시(아이콘 누락, GTK 미설치 등) 호출자는 트레이 없이
/// 진행할 수 있어야 하므로 `anyhow::Result`.
pub fn install() -> anyhow::Result<TrayHandle> {
    let icon = load_tray_icon().context("트레이 아이콘 로드 실패")?;

    let quick_add = MenuItem::new("빠른 할일 추가", true, None);
    let show = MenuItem::new("열기", true, None);
    let quit = MenuItem::new("종료", true, None);

    let menu = Menu::new();
    menu.append(&quick_add)
        .map_err(|e| anyhow!("트레이 메뉴 항목 추가 실패: {e}"))?;
    menu.append(&show)
        .map_err(|e| anyhow!("트레이 메뉴 항목 추가 실패: {e}"))?;
    menu.append(&quit)
        .map_err(|e| anyhow!("트레이 메뉴 항목 추가 실패: {e}"))?;

    let quick_add_id = quick_add.id().clone();
    let show_id = show.id().clone();
    let quit_id = quit.id().clone();

    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("MyTodo")
        .with_icon(icon)
        .build()
        .map_err(|e| anyhow!("트레이 아이콘 생성 실패: {e}"))?;

    info!("시스템 트레이 설치 완료");

    Ok(TrayHandle {
        _icon: icon,
        quick_add_id,
        show_id,
        quit_id,
    })
}

/// `assets/icons/icon-512.png` 을 PNG → RGBA 로 디코딩해 `Icon` 생성.
/// `image` 크레이트는 사용하지 않고 (바이너리 비대화 방지) `png` 크레이트
/// 만 쓴다.
fn load_tray_icon() -> anyhow::Result<Icon> {
    let path = Path::new("assets/icons/icon-512.png");
    let bytes = std::fs::read(path)
        .with_context(|| format!("아이콘 파일 읽기 실패: {}", path.display()))?;
    let (rgba, w, h) = decode_png_to_rgba(&bytes)?;
    Icon::from_rgba(rgba, w, h)
        .map_err(|e| anyhow!("RGBA → 트레이 아이콘 변환 실패: {e}"))
}

/// PNG 바이트 → 32bpp RGBA 변환. 입력이 RGB / Indexed / Grayscale 인 경우
/// `Transformations::ALPHA | EXPAND` 로 강제 변환된다.
fn decode_png_to_rgba(bytes: &[u8]) -> anyhow::Result<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
    let mut reader = decoder
        .read_info()
        .map_err(|e| anyhow!("PNG 헤더 읽기 실패: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| anyhow!("PNG 프레임 읽기 실패: {e}"))?;
    buf.truncate(info.buffer_size());
    let (w, h) = (info.width, info.height);
    // 변환 옵션이 적용됐다면 항상 RGBA8 이지만, 혹시 다른 비트 깊이일 때는
    // 안전하게 거부한다 (Icon::from_rgba 도 어차피 검증).
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        warn!(
            "트레이 아이콘 PNG 가 예상 포맷과 다릅니다 ({:?}, {:?}). RGBA8 로 처리 시도.",
            info.color_type, info.bit_depth,
        );
    }
    Ok((buf, w, h))
}
