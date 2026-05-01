//! 통계 도메인 모델 (TRD §3).

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub total: u32,
    pub done: u32,
    pub today_total: u32,
    pub today_done: u32,
    pub streak: u32,
    pub by_category: Vec<CategoryStat>,
}

#[derive(Debug, Clone)]
pub struct CategoryStat {
    pub category_id: String,
    pub total: u32,
    pub done: u32,
}
