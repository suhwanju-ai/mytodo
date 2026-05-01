//! 카테고리 도메인 모델 (TRD §3).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: String, // "#RRGGBB"
    pub sort_order: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}
