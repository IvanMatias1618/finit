use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
#[ts(export)]
pub enum VerifyStatus {
    UserOnly,
    BussinesLayout,
    ScheduleLayout,
    InformationLayout,
    WaitingRevision,
    OnRevision,
    Verified,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Colaborator {
    pub id: Uuid,
    pub user_id: Uuid,
    pub registrated_at: DateTime<Utc>,
    pub state: VerifyStatus,
    pub rejection_reason: Option<String>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub reviewed_by: Option<Uuid>,
}

impl Colaborator {
    pub fn new(user_id: Uuid) -> Self {
        Colaborator {
            id: Uuid::new_v4(),
            user_id,
            registrated_at: Utc::now(),
            state: VerifyStatus::UserOnly,
            rejection_reason: None,
            reviewed_at: None,
            reviewed_by: None,
        }
    }
}
