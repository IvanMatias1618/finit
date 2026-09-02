pub mod catalog;
pub mod split;
pub mod tiers;

pub use catalog::{get_okupo_click_price, TaskBasePrice};
pub use split::OkupoSplit;
pub use tiers::{calculate_urgency_tier, UrgencyTier};

use crate::domain::tasks::BusinessTask;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Cotización completa y transparente para una orden Okupo-Clic
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct OkupoClickQuote {
    pub task: BusinessTask,
    pub tier: UrgencyTier,
    pub unit_price: f64,
    pub note: Option<String>,
    pub split: OkupoSplit,
}

impl OkupoClickQuote {
    /// Genera la cotización oficial y el desglose financiero transparente para Okupo-Clic
    pub fn quote(task: BusinessTask, force_urgent: bool) -> Self {
        let tier = calculate_urgency_tier(Utc::now(), force_urgent);
        let base_price = get_okupo_click_price(&task);
        let unit_price = base_price.price_for(tier);
        let split = OkupoSplit::calculate(unit_price);

        Self {
            task,
            tier,
            unit_price,
            note: base_price.note,
            split,
        }
    }
}
