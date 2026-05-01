//! D-day 계산 유틸 (TASK-033 완성 예정 — 현 단계는 스텁).

use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DDay {
    Today,
    Future(i64),
    Overdue(i64),
}

/// 마감일 vs 오늘 → DDay 분류.
pub fn dday(due: NaiveDate, today: NaiveDate) -> DDay {
    let diff = (due - today).num_days();
    match diff.signum() {
        0 => DDay::Today,
        1 => DDay::Future(diff),
        _ => DDay::Overdue(-diff),
    }
}
