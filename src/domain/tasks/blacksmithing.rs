use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Herrería, Estructuras Metálicas y Soldadura
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BlacksmithingTask {
    /// Reparación, alineación o soldadura de portón o puerta metálica
    GateOrDoorRepair,
    /// Instalación de protecciones metálicas para ventanas o rejas
    WindowGrillInstall,
    /// Cambio o alineación de pasador, cerrojo o chapa de herrería
    LatchOrLockRepair,
    /// Fijación y anclaje de escalera marinera o corte/soldadura menor
    CatLadderAnchoring,
    /// Retoque de pintura y mantenimiento anticorrosivo en herrería
    BlacksmithingTouchUp,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
