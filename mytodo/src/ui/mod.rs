//! UI 위젯 트리. 위젯들은 `&AppState` 를 읽고 `*Action` enum 을 반환할 뿐
//! DB 호출이나 mut 갱신은 절대 하지 않는다 (CLAUDE.md 의 invariant).
//! 호출자(`app.rs`) 가 받은 액션을 보고 `db::repo::*` 와 `state` 를 갱신한다.

pub mod category_modal;
pub mod empty_state;
pub mod onboarding_modal;
pub mod sidebar;
pub mod stats_panel;
pub mod tabs;
pub mod toolbar;
pub mod todo_card;
pub mod todo_list;
pub mod todo_modal;
pub mod widgets;
