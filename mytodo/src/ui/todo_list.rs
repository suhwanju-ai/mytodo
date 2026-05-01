//! TodoList — CentralPanel 내부 스크롤 영역에 카드들을 그린다.
//!
//! 정렬 모드가 `SortBy::Created` 일 때만 드래그앤드롭(TASK-053) 활성화.
//! 다른 정렬 모드에서는 비교자가 매 프레임 카드를 재배치하므로 DnD 와
//! 충돌 — 핸들 자체를 숨긴다.

use std::cmp::Ordering;

use egui::{Color32, Id, Label, RichText, ScrollArea, Sense, Stroke};

use crate::models::{Category, Priority, Todo};
use crate::state::{AppState, SortBy};
use crate::ui::{empty_state, todo_card};

/// 호출자(`app.rs`) 가 처리할 결과 묶음.
pub struct ListResult {
    pub actions: Vec<(String, todo_card::CardAction)>,
    /// 드래그앤드롭 결과 — 새 정렬 순서. `None` 이면 변경 없음.
    pub reorder: Option<Vec<String>>,
}

/// DnD 임시 상태. egui `Memory` 에 보관되어 프레임 간 유지된다.
#[derive(Clone, Default)]
struct DragState {
    dragged_id: Option<String>,
    hover_index: Option<usize>,
}

/// TodoList 영역을 그린다. UI 위젯 답게 반환값으로만 통신한다.
pub fn show(ui: &mut egui::Ui, state: &AppState) -> ListResult {
    let mut actions: Vec<(String, todo_card::CardAction)> = Vec::new();
    let mut reorder: Option<Vec<String>> = None;

    // 가시 todo 모음
    let mut visible: Vec<&Todo> = state.visible_todos().collect();
    sort_visible(&mut visible, state.sort_by);

    if visible.is_empty() {
        empty_state::show(ui);
        return ListResult { actions, reorder };
    }

    let dnd_enabled = state.sort_by == SortBy::Created;
    let dnd_id = Id::new("todo_dnd");
    let mut dnd: DragState = ui
        .ctx()
        .data_mut(|d| d.get_temp::<DragState>(dnd_id).unwrap_or_default());

    if !dnd_enabled {
        // 다른 정렬 모드로 전환되면 진행 중이던 드래그를 폐기.
        dnd = DragState::default();
    }

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::CARD_GAP_Y;

            for (idx, todo) in visible.iter().enumerate() {
                let cat: Option<&Category> = todo
                    .category_id
                    .as_deref()
                    .and_then(|id| state.categories.iter().find(|c| c.id == id));
                let expanded = state.expanded.contains(&todo.id);

                // 드래그 중 다른 카드 위에 있을 때만 그 행 위쪽에 드롭 인디케이터.
                if dnd_enabled
                    && dnd.dragged_id.is_some()
                    && dnd.dragged_id.as_deref() != Some(todo.id.as_str())
                    && dnd.hover_index == Some(idx)
                {
                    draw_drop_indicator(ui);
                }

                let row_response = ui
                    .horizontal(|ui| {
                        if dnd_enabled {
                            let handle = ui.add(
                                Label::new(RichText::new("⋮⋮").monospace().size(16.0).weak())
                                    .sense(Sense::click_and_drag()),
                            );
                            if handle.drag_started() {
                                dnd.dragged_id = Some(todo.id.clone());
                            }
                            if dnd.dragged_id.as_deref() == Some(todo.id.as_str())
                                || handle.hovered()
                            {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                        }
                        let action = todo_card::show(ui, todo, cat, expanded);
                        if !matches!(action, todo_card::CardAction::None) {
                            actions.push((todo.id.clone(), action));
                        }
                    })
                    .response;

                // 드래그 중 이 행 위에 포인터가 있으면 hover_index 갱신.
                if dnd_enabled && dnd.dragged_id.is_some() {
                    if let Some(pos) = ui.ctx().pointer_interact_pos() {
                        if row_response.rect.contains(pos) {
                            dnd.hover_index = Some(idx);
                        }
                    }
                }
            }
        });

    // 포인터 릴리즈 시 정렬 결과 계산.
    if dnd_enabled && dnd.dragged_id.is_some() && ui.input(|i| i.pointer.any_released()) {
        if let (Some(id), Some(target)) = (dnd.dragged_id.clone(), dnd.hover_index) {
            if let Some(src) = visible.iter().position(|t| t.id == id) {
                if src != target {
                    let mut order: Vec<String> = visible.iter().map(|t| t.id.clone()).collect();
                    let moved = order.remove(src);
                    let insert_at = target.min(order.len());
                    order.insert(insert_at, moved);
                    reorder = Some(order);
                }
            }
        }
        dnd = DragState::default();
    }

    ui.ctx().data_mut(|d| d.insert_temp(dnd_id, dnd));

    ListResult { actions, reorder }
}

fn draw_drop_indicator(ui: &mut egui::Ui) {
    let cursor = ui.cursor();
    let y = cursor.min.y;
    let color = Color32::from_rgb(99, 102, 241); // indigo-500
    ui.painter().hline(
        cursor.min.x..=cursor.max.x.min(cursor.min.x + ui.available_width()),
        y,
        Stroke::new(2.0, color),
    );
    ui.add_space(2.0);
}

/// `state.sort_by` 에 따라 `Vec<&Todo>` 를 정렬한다.
///
/// `SortBy::Created` 는 사용자가 DnD 로 설정한 `sort_order` 가 우선이고,
/// 동률이면 최신순(`Reverse(created_at)`) 으로 정리한다.
fn sort_visible(list: &mut [&Todo], sort_by: SortBy) {
    match sort_by {
        SortBy::Created => {
            list.sort_by(|a, b| {
                a.sort_order
                    .cmp(&b.sort_order)
                    .then_with(|| b.created_at.cmp(&a.created_at))
            });
        }
        SortBy::DueDate => {
            list.sort_by(|a, b| match (a.due_date, b.due_date) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            });
        }
        SortBy::Priority => {
            list.sort_by_key(|t| priority_rank(t.priority));
        }
        SortBy::Title => {
            list.sort_by_key(|t| t.title.to_lowercase());
        }
    }
}

fn priority_rank(p: Priority) -> u8 {
    match p {
        Priority::High => 0,
        Priority::Medium => 1,
        Priority::Low => 2,
        Priority::None => 3,
    }
}
