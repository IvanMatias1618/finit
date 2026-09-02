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

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Bussines {
    pub id: Uuid,
    pub colaborator_id: Uuid,
    pub name: String,
    pub address: String,
    pub category: BussinesCategory,
    pub status: BussinesStatus,
    #[ts(type = "Array<BusinessTask>")]
    pub services: sqlx::types::Json<Vec<BusinessTask>>,
    pub inventory: Option<String>,
    pub schedule: Option<String>,
    pub transport: Option<String>,
    pub coverage: Option<String>,
    pub coordinates: Option<String>,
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
            schedule: None,
            transport: None,
            coverage: None,
            coordinates: None,
        }
    }
}
