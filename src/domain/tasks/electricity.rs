use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para la categoría de Electricidad
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ElectricityTask {
    /// Reemplazo de apagadores, interruptores o contactos
    SwitchOrOutletReplace,
    /// Instalación o montaje de lámparas, arbotantes o luminarias
    LightingFixtureInstall,
    /// Ensamble y montaje de ventilador de techo
    CeilingFanInstall,
    /// Reemplazo de pastilla termomagnética / breaker en centro de carga
    BreakerReplace,
    /// Detección y solución de corto circuito o falla eléctrica
    ShortCircuitRepair,
    /// Tendido de cableado nuevo y creación de salidas eléctricas
    WiringDistribution,
    /// Balanceo de cargas o sustitución de tablero principal
    ElectricalPanelBalance,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
