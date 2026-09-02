use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Auxilio Vial, Mantenimiento Ligero y Estética Automotriz
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AutomotiveTask {
    /// Paso de corriente y diagnóstico de voltaje de batería
    JumpStart,
    /// Desmontaje e instalación de neumático de refacción / auxilio por ponchadura
    TireChange,
    /// Lavado profundo y detallado de vestiduras / interiores por inyección-succión
    InteriorUpholsteryCleaning,
    /// Lijado y pulido para restauración de faros opacos
    HeadlightRestoration,
    /// Cambio de aceite y filtros de motor a domicilio
    OilAndFilterChange,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
