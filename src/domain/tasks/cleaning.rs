use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para la categoría de Limpieza (General y Muebles)
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CleaningTask {
    /// Limpieza express o rutinaria por horas
    ExpressCleaning,
    /// Limpieza profunda para inmuebles vacíos o post-mudanza
    DeepCleaning,
    /// Limpieza post-evento o post-fiesta
    PostEventCleaning,
    /// Lavado por inyección-succión de salas y sillones
    SofaCleaning,
    /// Lavado y desinfección de colchones
    MattressCleaning,
    /// Lavado de sillas tapizadas de comedor u oficina
    ChairCleaning,
    /// Lavado de tapetes desmontables
    RugCleaning,
    /// Lavado de alfombras fijas de muro a muro
    CarpetCleaning,
    /// Lavado de cojines decorativos
    CushionCleaning,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
