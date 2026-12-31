use crate::domain::tasks::BusinessTask;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
#[ts(export)]
pub enum BussinesCategory {
    Locksmith,
    Plumbing,
    Electricity,
    Cleaning,
    FurnitureCleaning,
    Assembly,
    Carpentry,
    Masonry,
    Painting,
    Blacksmithing,
    Freight,
    Installations,
    Automotive,
    Gardening,
    General,
    #[serde(untagged)]
    Other(String),
}

impl BussinesCategory {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Locksmith => "Locksmith",
            Self::Plumbing => "Plumbing",
            Self::Electricity => "Electricity",
            Self::Cleaning => "Cleaning",
            Self::FurnitureCleaning => "FurnitureCleaning",
            Self::Assembly => "Assembly",
            Self::Carpentry => "Carpentry",
            Self::Masonry => "Masonry",
            Self::Painting => "Painting",
            Self::Blacksmithing => "Blacksmithing",
            Self::Freight => "Freight",
            Self::Installations => "Installations",
            Self::Automotive => "Automotive",
            Self::Gardening => "Gardening",
            Self::General => "General",
            Self::Other(s) => s.as_str(),
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "Locksmith" | "Cerrajería" | "cerrajeria" => Self::Locksmith,
            "Plumbing" | "Plomería" | "plomeria" => Self::Plumbing,
            "Electricity" | "Electricidad" | "electricidad" => Self::Electricity,
            "Cleaning" | "Limpieza" | "Limpieza General" | "limpieza" => Self::Cleaning,
            "FurnitureCleaning" | "Limpieza Muebles" | "limpieza_muebles" => Self::FurnitureCleaning,
            "Assembly" | "Armado" | "armado" => Self::Assembly,
            "Carpentry" | "Carpintería" | "carpinteria" => Self::Carpentry,
            "Masonry" | "Albañilería" | "albanileria" => Self::Masonry,
            "Painting" | "Pintura" | "pintura" => Self::Painting,
            "Blacksmithing" | "Herrería" | "herreria" => Self::Blacksmithing,
            "Freight" | "Fletes" | "fletes" => Self::Freight,
            "Installations" | "Instalaciones" | "instalaciones" => Self::Installations,
            "Automotive" | "Autos" | "autos" => Self::Automotive,
            "Gardening" | "Jardinería" | "jardineria" => Self::Gardening,
            "General" | "general" => Self::General,
            other => Self::Other(other.to_string()),
        }
    }
}

impl std::fmt::Display for BussinesCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl sqlx::Type<sqlx::Postgres> for BussinesCategory {
    fn type_info() -> sqlx::postgres::PgTypeInfo {
        <String as sqlx::Type<sqlx::Postgres>>::type_info()
    }

    fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
        <String as sqlx::Type<sqlx::Postgres>>::compatible(ty)
    }
}

impl<'q> sqlx::Encode<'q, sqlx::Postgres> for BussinesCategory {
    fn encode_by_ref(
        &self,
        buf: &mut sqlx::postgres::PgArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, Box<dyn std::error::Error + Send + Sync>> {
        let s = self.as_str().to_string();
        <String as sqlx::Encode<'q, sqlx::Postgres>>::encode_by_ref(&s, buf)
    }
}

impl<'r> sqlx::Decode<'r, sqlx::Postgres> for BussinesCategory {
    fn decode(value: sqlx::postgres::PgValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        let s = <&str as sqlx::Decode<'r, sqlx::Postgres>>::decode(value)?;
        Ok(BussinesCategory::from_str(s))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
#[ts(export)]
pub enum BussinesStatus {
    Busy,
    Available,
    Unreachable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
#[ts(export)]
pub enum TransportType {
    Walking,
    Bicycle,
    Motorcycle,
    Car,
    Van,
    Truck,
    PublicTransit,
    None,
}

impl TransportType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Walking => "Walking",
            Self::Bicycle => "Bicycle",
            Self::Motorcycle => "Motorcycle",
            Self::Car => "Car",
            Self::Van => "Van",
            Self::Truck => "Truck",
            Self::PublicTransit => "PublicTransit",
            Self::None => "None",
        }
    }

    pub fn label_es(&self) -> &'static str {
        match self {
            Self::Walking => "A pie",
            Self::Bicycle => "Bicicleta",
            Self::Motorcycle => "Motocicleta",
            Self::Car => "Automóvil",
            Self::Van => "Camioneta / Van",
            Self::Truck => "Camión / Flete",
            Self::PublicTransit => "Transporte público",
            Self::None => "Sin vehículo / remoto",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "walking" | "a pie" | "apie" => Some(Self::Walking),
            "bicycle" | "bicicleta" | "bici" => Some(Self::Bicycle),
            "motorcycle" | "motocicleta" | "moto" => Some(Self::Motorcycle),
            "car" | "automovil" | "automóvil" | "auto" | "carro" => Some(Self::Car),
            "van" | "camioneta" | "camioneta / van" => Some(Self::Van),
            "truck" | "camion" | "camión" | "flete" => Some(Self::Truck),
            "publictransit" | "public_transit" | "transporte publico" | "transporte público" => {
                Some(Self::PublicTransit)
            }
            "none" | "ninguno" | "sin vehiculo" | "sin vehículo" => Some(Self::None),
            _ => Option::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct DaySchedule {
    /// "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun"
    pub day: String,
    pub enabled: bool,
    /// Formato HH:MM (24h)
    pub open: String,
    /// Formato HH:MM (24h)
    pub close: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct BusinessSchedule {
    pub days: Vec<DaySchedule>,
    #[serde(default)]
    pub accepts_urgent_24_7: bool,
    pub urgent_notes: Option<String>,
}

fn parse_hhmm(raw: &str) -> Option<u32> {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let h: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    if h <= 23 && m <= 59 {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn day_short_es(day: &str) -> &'static str {
    match day.to_lowercase().as_str() {
        "mon" => "Lun",
        "tue" => "Mar",
        "wed" => "Mié",
        "thu" => "Jue",
        "fri" => "Vie",
        "sat" => "Sáb",
        "sun" => "Dom",
        _ => "?",
    }
}

impl BusinessSchedule {
    pub fn validate(&self) -> Result<(), String> {
        if self.days.len() > 7 {
            return Err("El horario no puede contener más de 7 días.".to_string());
        }
        let valid_days = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
        for d in &self.days {
            if !valid_days.contains(&d.day.to_lowercase().as_str()) {
                return Err(format!("Día inválido en horario: '{}'.", d.day));
            }
            if d.enabled {
                let open = parse_hhmm(&d.open)
                    .ok_or_else(|| format!("Hora de apertura inválida: '{}'. Usa HH:MM.", d.open))?;
                let close = parse_hhmm(&d.close)
                    .ok_or_else(|| format!("Hora de cierre inválida: '{}'. Usa HH:MM.", d.close))?;
                if open >= close {
                    return Err(format!(
                        "La hora de cierre ({}) debe ser mayor a la de apertura ({}) en {}.",
                        d.close,
                        d.open,
                        day_short_es(&d.day)
                    ));
                }
            }
        }
        if let Some(notes) = &self.urgent_notes {
            if notes.chars().count() > 280 {
                return Err("Las notas de urgencia 24/7 no deben superar 280 caracteres.".to_string());
            }
        }
        Ok(())
    }

    pub fn to_summary_text(&self) -> String {
        let mut active: Vec<String> = Vec::new();
        for d in &self.days {
            if d.enabled {
                active.push(format!("{} {}-{}", day_short_es(&d.day), d.open.trim(), d.close.trim()));
            }
        }
        let base = if active.is_empty() {
            "Sin horario regular".to_string()
        } else {
            active.join(", ")
        };
        if self.accepts_urgent_24_7 {
            format!("{} · Urgencias 24/7", base)
        } else {
            base
        }
    }
}

/// Distancia aproximada en km entre dos puntos geográficos (Haversine)
pub fn haversine_km(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lng / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    EARTH_RADIUS_KM * c
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Bussines {
    pub id: Uuid,
    pub colaborator_id: Uuid,
    pub name: String,
    pub address: String,
    pub category: BussinesCategory,
    pub status: BussinesStatus,
    #[ts(as = "Vec<BusinessTask>")]
    pub services: sqlx::types::Json<Vec<BusinessTask>>,
    pub inventory: Option<String>,
    pub bio: Option<String>,
    #[sqlx(default)]
    pub accepts_invoicing: bool,
    pub schedule: Option<String>,
    #[ts(as = "Option<BusinessSchedule>")]
    pub schedule_config: Option<sqlx::types::Json<BusinessSchedule>>,
    pub transport: Option<String>,
    pub transport_type: Option<String>,
    pub coverage: Option<String>,
    pub coordinates: Option<String>,
    pub exclude_unsafe_zones: bool,
    pub base_lat: Option<f64>,
    pub base_lng: Option<f64>,
    pub coverage_radius_km: Option<f64>,
}

impl Bussines {
    pub fn new(
        colaborator_id: Uuid,
        name: String,
        address: String,
        category: BussinesCategory,
        services: Vec<BusinessTask>,
    ) -> Self {
        Bussines {
            id: Uuid::new_v4(),
            colaborator_id,
            name,
            address,
            category,
            status: BussinesStatus::Available,
            services: sqlx::types::Json(services),
            inventory: None,
            bio: None,
            accepts_invoicing: false,
            schedule: None,
            schedule_config: None,
            transport: None,
            transport_type: None,
            coverage: None,
            coordinates: None,
            exclude_unsafe_zones: false,
            base_lat: None,
            base_lng: None,
            coverage_radius_km: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transport_type_parse() {
        assert_eq!(TransportType::parse_str("Motorcycle"), Some(TransportType::Motorcycle));
        assert_eq!(TransportType::parse_str("moto"), Some(TransportType::Motorcycle));
        assert_eq!(TransportType::parse_str("camioneta"), Some(TransportType::Van));
        assert_eq!(TransportType::parse_str("invalido"), None);
    }

    #[test]
    fn test_business_schedule_validation_and_summary() {
        let sched = BusinessSchedule {
            days: vec![
                DaySchedule {
                    day: "mon".into(),
                    enabled: true,
                    open: "09:00".into(),
                    close: "18:00".into(),
                },
                DaySchedule {
                    day: "sun".into(),
                    enabled: false,
                    open: "09:00".into(),
                    close: "18:00".into(),
                },
            ],
            accepts_urgent_24_7: true,
            urgent_notes: Some("Solo fugas y cierres".into()),
        };
        assert!(sched.validate().is_ok());
        assert!(sched.to_summary_text().contains("Lun 09:00-18:00"));
        assert!(sched.to_summary_text().contains("Urgencias 24/7"));

        let bad = BusinessSchedule {
            days: vec![DaySchedule {
                day: "mon".into(),
                enabled: true,
                open: "18:00".into(),
                close: "09:00".into(),
            }],
            accepts_urgent_24_7: false,
            urgent_notes: None,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn test_haversine_km_cdmx() {
        // Zócalo a Reforma 250 ~ 3.5 km
        let d = haversine_km(19.4326, -99.1332, 19.4270, -99.1677);
        assert!(d > 2.5 && d < 5.0);
    }
}
