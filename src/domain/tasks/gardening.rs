use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Jardinería y Mantenimiento de Áreas Verdes
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GardeningTask {
    /// Corte y orillado de pasto / césped
    LawnMowing,
    /// Poda y desmoche de formación de árboles y arbustos
    TreeAndShrubPruning,
    /// Desmalezado manual y limpieza general de jardineras
    WeedingAndCleaning,
    /// Mantenimiento o reparación de sistema de riego / aspersores
    IrrigationMaintenance,
    /// Fumigación y fertilización de áreas verdes
    FumigationAndFertilization,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
