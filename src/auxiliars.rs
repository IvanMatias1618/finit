use chrono::{DateTime, Utc};
use uuid::Uuid;

pub fn get_date() -> DateTime<Utc> {
    Utc::now()
}

pub fn get_uuid() -> Uuid {
    Uuid::new_v4()
}

