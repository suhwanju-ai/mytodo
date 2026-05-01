//! 할일 추가/수정 모달 (TRD §7.2).
//!
//! `egui::Window` + `Align2::CENTER_CENTER` 로 모달 흉내. 배경 dim 은
//! `ctx.layer_painter` 의 반투명 사각형으로 처리한다.

use chrono::NaiveDate;
use egui::{Align2, Color32, ComboBox, Frame, LayerId, Margin, Order, RichText, TextEdit, Window};
use egui_extras::DatePickerButton;

use crate::models::{Priority, Recurrence, TodoFormData};
use crate::state::{AppState, ModalState};

#[derive(Debug, Clone)]
pub enum ModalAction {
    None,
    Save(TodoFormData),
    Cancel,
}

/// 모달이 열려 있을 때만 호출. 닫기/저장 액션을 반환.
pub fn show(ctx: &egui::Context, state: &mut AppState) -> ModalAction {
    if !state.modal.is_open() {
        return ModalAction::None;
    }

    // 배경 dim — Background 레이어에 반투명 사각형.
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Background, "modal_dim".into()));
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(140));

    let title = match &state.modal {
        ModalState::Add => "새 할일 추가",
        ModalState::Edit(_) => "할일 수정",
        ModalState::Closed => return ModalAction::None,
    };

    let mut action = ModalAction::None;

    let modal_frame = Frame::window(&ctx.style())
        .inner_margin(Margin { left: 24.0, right: 24.0, top: 20.0, bottom: 20.0 });

    let win = Window::new(RichText::new(title).size(20.0).strong())
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(520.0)
        .default_width(560.0)
        .frame(modal_frame);

    win.show(ctx, |ui| {
        // 모달 안의 위젯 간 기본 간격을 키워 전반적인 여백을 늘린다.
        ui.spacing_mut().item_spacing.y = 6.0;

        // 제목
        ui.label(label_text("제목 *"));
        let title_resp = ui.add(
            TextEdit::singleline(&mut state.form_buffer.title)
                .hint_text("할일을 입력하세요")
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Body),
        );
        // 모달이 처음 열린 프레임 (아직 어떤 위젯도 포커스를 갖지 않은 상태)
        // 에서만 제목 칸에 포커스를 부여한다. 매 프레임 강제 호출하면 사용자가
        // 메모/카테고리 등 다른 필드를 클릭해도 즉시 제목으로 포커스가 복귀해
        // 입력 자체가 막혀버린다.
        if ui.memory(|m| m.focused().is_none()) {
            title_resp.request_focus();
        }
        ui.add_space(SECTION_GAP);

        // 메모
        ui.label(label_text("메모"));
        ui.add(
            TextEdit::multiline(&mut state.form_buffer.note)
                .hint_text("추가 메모...")
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Body),
        );
        ui.add_space(SECTION_GAP);

        // 카테고리 / 우선순위
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(label_text("카테고리"));
                let current_name = state
                    .form_buffer
                    .category_id
                    .as_deref()
                    .and_then(|id| {
                        state
                            .categories
                            .iter()
                            .find(|c| c.id == id)
                            .map(|c| c.name.as_str())
                    })
                    .unwrap_or("없음");
                ComboBox::from_id_source("modal_cat")
                    .selected_text(current_name)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.form_buffer.category_id, None, "없음");
                        for cat in &state.categories {
                            ui.selectable_value(
                                &mut state.form_buffer.category_id,
                                Some(cat.id.clone()),
                                &cat.name,
                            );
                        }
                    });
            });

            ui.add_space(20.0);

            ui.vertical(|ui| {
                ui.label(label_text("우선순위"));
                ComboBox::from_id_source("modal_priority")
                    .selected_text(priority_label(state.form_buffer.priority))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.form_buffer.priority, Priority::None, "없음");
                        ui.selectable_value(
                            &mut state.form_buffer.priority,
                            Priority::High,
                            "🔴 높음",
                        );
                        ui.selectable_value(
                            &mut state.form_buffer.priority,
                            Priority::Medium,
                            "🟡 중간",
                        );
                        ui.selectable_value(
                            &mut state.form_buffer.priority,
                            Priority::Low,
                            "🟢 낮음",
                        );
                    });
            });
        });
        ui.add_space(SECTION_GAP);

        // 마감일 / 반복
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(label_text("마감일"));
                // 임시 NaiveDate 버퍼: form_buffer.due_date 가 None 일 때 오늘로 초기화.
                let mut has_due = state.form_buffer.due_date.is_some();
                let mut date_buf: NaiveDate = state
                    .form_buffer
                    .due_date
                    .unwrap_or_else(|| chrono::Local::now().date_naive());

                ui.horizontal(|ui| {
                    let no_due = !has_due;
                    let mut no_due_check = no_due;
                    if ui.checkbox(&mut no_due_check, "마감일 없음").changed() {
                        has_due = !no_due_check;
                    }
                });

                if has_due {
                    ui.add(DatePickerButton::new(&mut date_buf).id_source("modal_due_date"));
                    state.form_buffer.due_date = Some(date_buf);
                } else {
                    state.form_buffer.due_date = None;
                }
            });

            ui.add_space(20.0);

            ui.vertical(|ui| {
                ui.label(label_text("반복"));
                ComboBox::from_id_source("modal_recurrence")
                    .selected_text(recurrence_label(state.form_buffer.recurrence))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut state.form_buffer.recurrence,
                            Recurrence::None,
                            "없음",
                        );
                        ui.selectable_value(
                            &mut state.form_buffer.recurrence,
                            Recurrence::Daily,
                            "매일",
                        );
                        ui.selectable_value(
                            &mut state.form_buffer.recurrence,
                            Recurrence::Weekly,
                            "매주",
                        );
                        ui.selectable_value(
                            &mut state.form_buffer.recurrence,
                            Recurrence::Monthly,
                            "매월",
                        );
                    });
            });
        });

        ui.add_space(SECTION_GAP);

        // 태그
        ui.label(label_text("태그"));
        tags_section(ui, state);

        ui.add_space(SECTION_GAP);
        ui.separator();
        ui.add_space(12.0);

        // 푸터
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let title_ok = !state.form_buffer.title.trim().is_empty();
            let save_label = match &state.modal {
                ModalState::Edit(_) => "저장",
                _ => "추가",
            };

            let save_btn = egui::Button::new(
                RichText::new(save_label)
                    .size(16.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .min_size(egui::vec2(96.0, 34.0))
            .fill(if title_ok {
                crate::theme::tokens::ACCENT
            } else {
                Color32::from_rgb(75, 85, 99)
            });

            let resp = ui.add_enabled(title_ok, save_btn);
            if resp.clicked() {
                action = ModalAction::Save(state.form_buffer.clone());
            }

            ui.add_space(8.0);

            let cancel_btn = egui::Button::new(RichText::new("취소").size(16.0))
                .min_size(egui::vec2(80.0, 34.0));
            if ui.add(cancel_btn).clicked() {
                action = ModalAction::Cancel;
            }
        });
    });

    action
}

/// 섹션 간 세로 여백.
const SECTION_GAP: f32 = 14.0;

fn label_text(s: &str) -> RichText {
    RichText::new(s).size(15.0).strong()
}

/// 태그 섹션 — 칩 + 입력 + 자동완성 (TASK-048).
fn tags_section(ui: &mut egui::Ui, state: &mut AppState) {
    // 1. 기존 태그 칩.
    let mut remove_idx: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (idx, tag) in state.form_buffer.tags.iter().enumerate() {
            let bg = Color32::from_rgba_unmultiplied(99, 102, 241, 38);
            egui::Frame::none()
                .fill(bg)
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(10.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("#{tag}"))
                                .size(15.0)
                                .color(crate::theme::tokens::ACCENT_HOVER),
                        );
                        if ui
                            .add(
                                egui::Button::new(RichText::new("✕").size(14.0))
                                    .frame(false),
                            )
                            .on_hover_text("태그 제거")
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                });
        }
    });
    if let Some(idx) = remove_idx {
        state.form_buffer.tags.remove(idx);
    }

    // 2. 입력 필드 + Enter/콤마 detection + Backspace 로 마지막 태그 제거.
    let resp = ui.add(
        TextEdit::singleline(&mut state.tag_input)
            .hint_text("태그 추가 (Enter 또는 콤마로 구분)")
            .desired_width(f32::INFINITY),
    );
    let enter_pressed = resp.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let has_comma = state.tag_input.contains(',');
    if enter_pressed || has_comma {
        commit_tag_input(state);
        if enter_pressed {
            // Enter 후에도 입력 박스가 살아있도록 포커스 복귀.
            resp.request_focus();
        }
    }
    // Backspace on empty 입력 → 마지막 태그 제거.
    if resp.has_focus()
        && state.tag_input.is_empty()
        && ui.input(|i| i.key_pressed(egui::Key::Backspace))
        && !state.form_buffer.tags.is_empty()
    {
        state.form_buffer.tags.pop();
    }

    // 3. 자동완성 (간단한 substring + prefix 매칭).
    let q = state.tag_input.trim().to_lowercase();
    if !q.is_empty() {
        let mut matches: Vec<&String> = state
            .all_tags
            .iter()
            .filter(|t| t.contains(&q) && !state.form_buffer.tags.iter().any(|x| x == *t))
            .take(5)
            .collect();
        // prefix 매칭 우선 정렬.
        matches.sort_by_key(|t| if t.starts_with(&q) { 0 } else { 1 });

        if !matches.is_empty() {
            ui.add_space(2.0);
            let mut picked: Option<String> = None;
            ui.horizontal_wrapped(|ui| {
                for tag in matches {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("#{tag}"))
                                    .size(14.0)
                                    .color(crate::theme::tokens::ACCENT_HOVER),
                            )
                            .frame(true)
                            .rounding(6.0),
                        )
                        .clicked()
                    {
                        picked = Some(tag.clone());
                    }
                }
            });
            if let Some(t) = picked {
                push_tag(&mut state.form_buffer.tags, &t);
                state.tag_input.clear();
            }
        }
    }
}

/// 콤마/Enter 가 들어오면 input 을 split → 각 토큰을 commit.
fn commit_tag_input(state: &mut AppState) {
    let raw = std::mem::take(&mut state.tag_input);
    for token in raw.split(',') {
        let t = token.trim();
        if !t.is_empty() {
            push_tag(&mut state.form_buffer.tags, t);
        }
    }
}

/// 중복 (lowercase compare) 검사 후 추가.
fn push_tag(list: &mut Vec<String>, raw: &str) {
    let normalized = raw.trim().to_lowercase();
    if normalized.is_empty() {
        return;
    }
    if !list.iter().any(|t| t == &normalized) {
        list.push(normalized);
    }
}

fn priority_label(p: Priority) -> &'static str {
    match p {
        Priority::None => "없음",
        Priority::High => "🔴 높음",
        Priority::Medium => "🟡 중간",
        Priority::Low => "🟢 낮음",
    }
}

fn recurrence_label(r: Recurrence) -> &'static str {
    match r {
        Recurrence::None => "없음",
        Recurrence::Daily => "매일",
        Recurrence::Weekly => "매주",
        Recurrence::Monthly => "매월",
    }
}
