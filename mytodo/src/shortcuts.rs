//! 키보드 단축키 (TRD §12).
//!
//! - Ctrl+N: 새 할일 모달 열기
//! - Ctrl+F: 검색창 포커스
//! - Ctrl+S: JSON export 요청 (실제 export 는 Stage C 의 services 핸들러)
//! - Esc:    모달 닫기

use egui::{Key, Modifiers};

use crate::models::TodoFormData;
use crate::state::AppState;

/// 매 프레임 호출되어 키 입력을 가로챈다.
pub fn handle(ctx: &egui::Context, state: &mut AppState) {
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::CTRL, Key::N) {
            state.form_buffer = TodoFormData::default();
            state.modal.enter_add();
        }
        if i.consume_key(Modifiers::CTRL, Key::F) {
            state.focus_search = true;
        }
        if i.consume_key(Modifiers::CTRL, Key::S) {
            state.export_requested = true;
        }
        if i.consume_key(Modifiers::NONE, Key::Escape) && state.modal.is_open() {
            state.modal.close();
        }
    });
}
