//! 반복 일정 다음 마감일 계산 (TASK-047, TRD §4.1·§4.3).
//!
//! `next(due, recurrence)` 는 현재 마감일과 반복 주기를 받아
//! 다음 인스턴스의 마감일을 계산해 반환한다. `Recurrence::None` 은 `None`.
//!
//! Monthly 처리 규칙:
//! - 같은 일자(day-of-month)를 다음 달에 그대로 적용한다.
//! - 다음 달이 더 짧다면 해당 달의 마지막 날로 클램프한다.
//!   예: Jan 31 → Feb 28 (2025) / Feb 29 (2024 leap), Mar 31 → Apr 30.

use chrono::{Datelike, Months, NaiveDate};

use crate::models::Recurrence;

/// 다음 마감일 계산. 반복이 `None` 이면 `None`.
pub fn next(due: NaiveDate, recurrence: Recurrence) -> Option<NaiveDate> {
    match recurrence {
        Recurrence::None => None,
        Recurrence::Daily => due.succ_opt(),
        Recurrence::Weekly => due.checked_add_signed(chrono::Duration::days(7)),
        Recurrence::Monthly => Some(add_one_month_clamped(due)),
    }
}

/// 반복 주기별 기본 발생 횟수. 서브태스크 자동 생성에 사용.
///
/// - Daily 7개 (한 주)
/// - Weekly 4개 (한 달)
/// - Monthly 6개 (반 년)
/// - None 0개 (생성 안 함)
pub fn default_occurrences(recurrence: Recurrence) -> usize {
    match recurrence {
        Recurrence::None => 0,
        Recurrence::Daily => 7,
        Recurrence::Weekly => 4,
        Recurrence::Monthly => 6,
    }
}

/// `due` 부터 시작해 `recurrence` 주기로 `count` 개의 발생 일자를 만든다.
/// `Recurrence::None` 또는 `count == 0` 이면 빈 벡터.
/// 첫 항목은 항상 `due` 자기 자신 (사용자가 "오늘부터" 시작한다고 인식하기 쉬움).
pub fn generate_occurrences(
    due: NaiveDate,
    recurrence: Recurrence,
    count: usize,
) -> Vec<NaiveDate> {
    if recurrence == Recurrence::None || count == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    let mut cursor = due;
    out.push(cursor);
    for _ in 1..count {
        match next(cursor, recurrence) {
            Some(d) => {
                cursor = d;
                out.push(d);
            }
            None => break,
        }
    }
    out
}

/// 발생 일자에 한국 요일 라벨을 붙여 서브태스크 제목으로 만든다.
/// 예: `"2026-05-01 (금)"`.
pub fn occurrence_label(date: NaiveDate) -> String {
    use chrono::Datelike;
    const KO: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];
    let weekday = date.weekday().num_days_from_monday() as usize;
    format!("{} ({})", date, KO[weekday])
}

/// 다음 달 같은 일자, 부족하면 그 달 마지막 날로 클램프.
fn add_one_month_clamped(due: NaiveDate) -> NaiveDate {
    if let Some(d) = due.checked_add_months(Months::new(1)) {
        return d;
    }
    // chrono 의 `checked_add_months` 는 day-of-month 가 다음 달 길이를
    // 초과하면 None 을 돌려준다. 이때 다음 달의 마지막 날로 클램프한다.
    let (next_year, next_month) = if due.month() == 12 {
        (due.year() + 1, 1u32)
    } else {
        (due.year(), due.month() + 1)
    };
    let last_day = last_day_of_month(next_year, next_month);
    NaiveDate::from_ymd_opt(next_year, next_month, last_day)
        .expect("clamped last day must be valid")
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    // 다음 달 1일에서 하루를 빼면 이번 달 마지막 날.
    let (ny, nm) = if month == 12 {
        (year + 1, 1u32)
    } else {
        (year, month + 1)
    };
    let first_of_next = NaiveDate::from_ymd_opt(ny, nm, 1).expect("valid first-of-month");
    let last_of_this = first_of_next.pred_opt().expect("valid last-of-month");
    last_of_this.day()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_returns_none() {
        let d = NaiveDate::from_ymd_opt(2026, 4, 30).unwrap();
        assert_eq!(next(d, Recurrence::None), None);
    }

    #[test]
    fn daily_advances_one_day() {
        let d = NaiveDate::from_ymd_opt(2026, 4, 30).unwrap();
        assert_eq!(
            next(d, Recurrence::Daily).unwrap(),
            NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()
        );
    }

    #[test]
    fn weekly_advances_seven_days() {
        let d = NaiveDate::from_ymd_opt(2026, 4, 28).unwrap();
        assert_eq!(
            next(d, Recurrence::Weekly).unwrap(),
            NaiveDate::from_ymd_opt(2026, 5, 5).unwrap()
        );
    }

    #[test]
    fn monthly_simple_case() {
        let d = NaiveDate::from_ymd_opt(2026, 4, 15).unwrap();
        assert_eq!(
            next(d, Recurrence::Monthly).unwrap(),
            NaiveDate::from_ymd_opt(2026, 5, 15).unwrap()
        );
    }

    #[test]
    fn generate_daily_seven_consecutive_days() {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        let occ = generate_occurrences(d, Recurrence::Daily, 7);
        assert_eq!(occ.len(), 7);
        assert_eq!(occ[0], d);
        assert_eq!(occ[6], NaiveDate::from_ymd_opt(2026, 5, 7).unwrap());
    }

    #[test]
    fn generate_weekly_four_weeks() {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        let occ = generate_occurrences(d, Recurrence::Weekly, 4);
        assert_eq!(occ.len(), 4);
        assert_eq!(occ[3], NaiveDate::from_ymd_opt(2026, 5, 22).unwrap());
    }

    #[test]
    fn generate_monthly_clamps_at_short_months() {
        // Jan 31 부터 monthly 4회 — `next()` 가 단일 스텝이므로 한 번 클램프되면
        // 이후 시리즈는 그 짧은 일자를 따라 drift 한다 (anchor day 유지 안 함).
        let d = NaiveDate::from_ymd_opt(2025, 1, 31).unwrap();
        let occ = generate_occurrences(d, Recurrence::Monthly, 4);
        assert_eq!(occ[0], d);
        // Feb 2025 = 28일 → 클램프
        assert_eq!(occ[1], NaiveDate::from_ymd_opt(2025, 2, 28).unwrap());
        // Feb 28 + 1month = Mar 28 (drift)
        assert_eq!(occ[2], NaiveDate::from_ymd_opt(2025, 3, 28).unwrap());
        assert_eq!(occ[3], NaiveDate::from_ymd_opt(2025, 4, 28).unwrap());
    }

    #[test]
    fn generate_none_returns_empty() {
        let d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        assert!(generate_occurrences(d, Recurrence::None, 7).is_empty());
    }

    #[test]
    fn occurrence_label_includes_korean_weekday() {
        let fri = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(); // 금
        assert_eq!(occurrence_label(fri), "2026-05-01 (금)");
    }
}
