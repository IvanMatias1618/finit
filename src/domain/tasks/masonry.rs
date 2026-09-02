use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Albañilería, Acabados y Pintura
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MasonryTask {
    /// Resane y emparejado de grietas, ranuras o agujeros en muros
    WallPatching,
    /// Sustitución y emboquillado de loseta o azulejo dañado
    TileReplacement,
    /// Pintura general de habitación completa (muros y plafón)
    RoomPainting,
    /// Pintura de muro de acento o fachada exterior
    AccentWallPainting,
    /// Impermeabilización de techos y azoteas
    Waterproofing,
    /// Reparación de aplanados de cemento o yeso
    PlasterRepair,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
