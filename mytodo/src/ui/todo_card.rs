//! TodoCard 위젯 (TRD §7.1).
//!
//! `show()` 는 단일 todo 의 카드 UI 를 그리고 사용자 액션을 `CardAction`
//! 으로 반환한다. DB·mut state 접근 금지 (CLAUDE.md invariant).
//!
//! 서브태스크 추가 입력 버퍼는 todo id 별로 `ui.ctx().data_mut()` 의 임시
//! 저장소에 보관한다 — `AppState` 에 따로 두지 않아도 위젯 내부에서 자족한다.

use chrono::Local;
use egui::{Color32, Frame, Id, Layout, Margin, Response, RichText, Rounding, Sense, Stroke, TextEdit};

use crate::models::{Category, Recurrence, Status, Subtask, Todo};
use crate::theme::tokens;
use crate::ui::widgets::{badge, color_dot, progress_bar};
use crate::util::date::{dday, DDay};

#[derive(Debug, Clone)]
pub enum CardAction {
    None,
    Toggle,
    Edit,
    Delete,
    ToggleExpand,
    ToggleSubtask(String),
    AddSubtask(String),
    DeleteSubtask(String),
}

/// 단일 todo 카드를 렌더링한다.
pub fn show(
    ui: &mut egui::Ui,
    todo: &Todo,
    category: Option<&Category>,
    expanded: bool,
) -> CardAction {
    let mut action = CardAction::None;

    let is_done = todo.status == Status::Done;
    let frame = Frame::none()
        .fill(ui.visuals().window_fill)
        .stroke(Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(12.0, 10.0));

    frame.show(ui, |ui| {
        // 카드 본체는 항상 세로 스택. 호출 측(todo_list) 이 드래그 핸들 옆에
        // 카드를 두기 위해 outer `ui.horizontal` 안에서 `show` 를 호출하기
        // 때문에, 명시적으로 vertical 을 잡아주지 않으면 펼친 서브태스크 행이
        // 첫 행 옆으로 흘러가 화면 밖으로 밀려난다.
        ui.vertical(|ui| {
        ui.horizontal_top(|ui| {
            // 체크박스 (좌측). hover tooltip 으로 양방향 토글 가능함을 알린다.
            let tip = if is_done {
                "진행중으로 되돌리기"
            } else {
                "완료 처리"
            };
            let check = checkbox_button(ui, is_done).on_hover_text(tip);
            if check.clicked() {
                action = CardAction::Toggle;
            }

            ui.add_space(6.0);

            // 본문 (제목 + 메타)
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width() - 60.0, 0.0),
                Layout::top_down(egui::Align::Min),
                |ui| {
                    title_and_priority_row(ui, todo, is_done);

                    if !todo.note.is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&todo.note).size(13.0).weak(),
                            )
                            .truncate(),
                        );
                    }

                    meta_row(ui, todo, category);

                    if !todo.tags.is_empty() {
                        tags_row(ui, &todo.tags);
                    }

                    if !todo.subtasks.is_empty() {
                        let sub_done = todo.subtasks.iter().filter(|s| s.done).count();
                        let total = todo.subtasks.len();

                        ui.horizontal(|ui| {
                            let arrow = if expanded { "▼" } else { "▶" };
                            let label_text =
                                format!("{arrow}  {sub_done}/{total} 완료");
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(label_text).size(12.0).weak(),
                                )
                                .frame(false),
                            );
                            if resp.clicked() {
                                action = CardAction::ToggleExpand;
                            }
                        });

                        let ratio = sub_done as f32 / total as f32;
                        progress_bar::show(ui, ratio, 80.0, 4.0);
                    } else {
                        // 서브태스크가 없을 때도 펼쳐 새로 추가할 수 있어야 한다.
                        ui.horizontal(|ui| {
                            let arrow = if expanded { "▼" } else { "▶" };
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("{arrow}  서브태스크 추가"))
                                        .size(12.0)
                                        .weak(),
                                )
                                .frame(false),
                            );
                            if resp.clicked() {
                                action = CardAction::ToggleExpand;
                            }
                        });
                    }
                },
            );

            // 우측 액션 버튼 (수정/삭제)
            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                let del = ui.add(icon_button("🗑"));
                if del.clicked() {
                    action = CardAction::Delete;
                }
                let edit = ui.add(icon_button("✏"));
                if edit.clicked() {
                    action = CardAction::Edit;
                }
            });
        });

        // 펼친 서브태스크 영역. 항목이 없어도 입력 행은 보여준다.
        if expanded {
            ui.add_space(4.0);
            ui.separator();
            for sub in &todo.subtasks {
                match subtask_row(ui, sub) {
                    Some(SubtaskRowAction::Toggle(id)) => {
                        action = CardAction::ToggleSubtask(id);
                    }
                    Some(SubtaskRowAction::Delete(id)) => {
                        action = CardAction::DeleteSubtask(id);
                    }
                    None => {}
                }
            }
            if let Some(new_title) = subtask_add_row(ui, &todo.id) {
                action = CardAction::AddSubtask(new_title);
            }
        }
        }); // ui.vertical
    });

    action
}

/// 체크박스 모양 버튼. 클릭은 외부에서 처리.
fn checkbox_button(ui: &mut egui::Ui, done: bool) -> Response {
    let glyph = if done { "●" } else { "○" };
    let color = if done {
        tokens::ACCENT
    } else {
        ui.visuals().weak_text_color()
    };
    ui.add(
        egui::Button::new(RichText::new(glyph).size(19.0).color(color))
            .frame(false),
    )
}

/// 작은 텍스트 아이콘 버튼.
fn icon_button(glyph: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(glyph).size(15.0)).frame(false)
}

/// 제목 + 우선순위 뱃지 + 반복 라벨 한 줄.
fn title_and_priority_row(ui: &mut egui::Ui, todo: &Todo, is_done: bool) {
    ui.horizontal_wrapped(|ui| {
        let mut title = RichText::new(&todo.title).size(15.0).strong();
        if is_done {
            title = title.strikethrough().color(ui.visuals().weak_text_color());
        }
        ui.label(title);

        badge::priority_badge(ui, todo.priority);

        if let Some(label) = recurrence_label(todo.recurrence) {
            ui.label(
                RichText::new(format!("↻ {label}"))
                    .size(12.0)
                    .color(ui.visuals().weak_text_color()),
            );
        }
    });
}

/// 카테고리 dot + 이름 + D-day 라벨 한 줄.
fn meta_row(ui: &mut egui::Ui, todo: &Todo, category: Option<&Category>) {
    ui.horizontal_wrapped(|ui| {
        if let Some(cat) = category {
            color_dot::show(ui, &cat.color, 6.0);
            ui.add_space(2.0);
            let cat_color = color_dot::parse_hex(&cat.color);
            ui.label(
                RichText::new(&cat.name)
                    .size(12.0)
                    .strong()
                    .color(cat_color),
            );
        }

        if let Some(due) = todo.due_date {
            let today = Local::now().date_naive();
            let (rel, color) = match dday(due, today) {
                DDay::Today => ("오늘".to_string(), tokens::DUE_TODAY),
                DDay::Future(n) => (format!("D-{n}"), ui.visuals().weak_text_color()),
                DDay::Overdue(n) => (format!("D+{n} ⚠"), tokens::DUE_OVERDUE),
            };
            ui.label(RichText::new("📅").size(12.0).color(color));
            ui.label(
                RichText::new(format!("{rel} ({})", due.format("%m/%d")))
                    .size(12.0)
                    .strong()
                    .color(color),
            );
        }

        // 생성일 — 항상 표시. 약한 색상으로 보조 정보.
        let created_local = todo.created_at.with_timezone(&Local).date_naive();
        ui.label(
            RichText::new(format!("🕒 {} 생성", created_local.format("%m/%d")))
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
    });
}

enum SubtaskRowAction {
    Toggle(String),
    Delete(String),
}

/// 서브태스크 한 줄. 토글 또는 삭제 액션을 반환.
fn subtask_row(ui: &mut egui::Ui, sub: &Subtask) -> Option<SubtaskRowAction> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.add_space(28.0);
        let glyph = if sub.done { "●" } else { "○" };
        let color = if sub.done {
            tokens::ACCENT
        } else {
            ui.visuals().weak_text_color()
        };
        let resp = ui.add(
            egui::Button::new(RichText::new(glyph).size(15.0).color(color))
                .frame(false),
        );
        if resp.clicked() {
            out = Some(SubtaskRowAction::Toggle(sub.id.clone()));
        }

        let text_color: Color32 = if sub.done {
            ui.visuals().weak_text_color()
        } else {
            ui.visuals().text_color()
        };
        let mut text = RichText::new(&sub.title).size(14.0).color(text_color);
        if sub.done {
            text = text.strikethrough();
        }

        // 라벨 자체로 토글 가능하도록 sense::click()
        let label_resp = ui.add(egui::Label::new(text).sense(Sense::click()));
        if label_resp.clicked() && out.is_none() {
            out = Some(SubtaskRowAction::Toggle(sub.id.clone()));
        }

        // 우측 ✕ 삭제 아이콘 — 평소엔 약한 색으로 항상 보이고, 버튼
        // 자체에 hover 했을 때 빨갛게 강조한다. 이전 프레임에서의 hover
        // 상태를 ctx 메모리에 기록해두고 다음 프레임 색 결정에 사용 —
        // egui Button 은 텍스트 색을 빌드 시점에 결정하므로 응답을
        // 본 뒤 갱신할 수 없다.
        let del_id = Id::new(("subtask_del_hover", sub.id.as_str()));
        let was_hovered: bool = ui.ctx().data(|d| d.get_temp::<bool>(del_id).unwrap_or(false));
        let weak = ui.visuals().weak_text_color();
        let icon_color = if was_hovered { tokens::DUE_OVERDUE } else { weak };
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let del = ui
                .add(
                    egui::Button::new(RichText::new("✕").size(14.0).color(icon_color))
                        .frame(false),
                )
                .on_hover_text("서브태스크 삭제");
            if del.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if del.clicked() {
                out = Some(SubtaskRowAction::Delete(sub.id.clone()));
            }
            ui.ctx().data_mut(|d| d.insert_temp(del_id, del.hovered()));
        });
    });
    out
}

/// 펼친 서브태스크 영역의 추가 입력 행. todo id 별 임시 텍스트 버퍼는
/// `ui.ctx().data_mut()` 에 저장한다 (위젯 파일 내부에서 자족).
/// Enter 또는 + 버튼을 눌러야 추가; 빈 입력은 무시.
fn subtask_add_row(ui: &mut egui::Ui, todo_id: &str) -> Option<String> {
    let key = Id::new(("todo_card_add_subtask", todo_id));
    let mut buf: String = ui.ctx().data_mut(|d| d.get_temp::<String>(key).unwrap_or_default());

    let mut commit = None;
    ui.horizontal(|ui| {
        ui.add_space(28.0);
        let resp = ui.add(
            TextEdit::singleline(&mut buf)
                .hint_text("서브태스크 추가")
                .desired_width(180.0),
        );
        let enter = resp.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let plus = ui
            .add(
                egui::Button::new(RichText::new("＋").size(14.0).color(tokens::ACCENT))
                    .frame(false),
            )
            .clicked();
        if (enter || plus) && !buf.trim().is_empty() {
            commit = Some(buf.trim().to_string());
            buf.clear();
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(key, buf));
    commit
}

/// 태그 칩 행. 카테고리 dot 옆에서 가볍게 표시.
fn tags_row(ui: &mut egui::Ui, tags: &[String]) {
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            let bg = Color32::from_rgba_unmultiplied(99, 102, 241, 26);
            let fg = tokens::ACCENT_HOVER;
            Frame::none()
                .fill(bg)
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(6.0, 1.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("#{tag}"))
                            .size(12.0)
                            .color(fg),
                    );
                });
        }
    });
}

fn recurrence_label(r: Recurrence) -> Option<&'static str> {
    match r {
        Recurrence::None => None,
        Recurrence::Daily => Some("매일"),
        Recurrence::Weekly => Some("매주"),
        Recurrence::Monthly => Some("매월"),
    }
}

