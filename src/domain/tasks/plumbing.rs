use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para la categoría de Plomería
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlumbingTask {
    /// Destape de drenaje o cañería en tarjas, lavabos o WC
    DrainUnclog,
    /// Reemplazo de mezcladora o llave
    FaucetReplace,
    /// Cambio de herrajes internos de WC (válvulas/flotador)
    ToiletHardware,
    /// Instalación de WC o lavabo nuevo
    ToiletOrSinkInstall,
    /// Lavado y desinfección de tinaco o cisterna
    WaterTankCleaning,
    /// Mantenimiento y purga de calentador solar
    SolarHeaterMaintenance,
    /// Reparación de fugas de agua o reemplazo de tubería
    LeakRepair,
    /// Mantenimiento o instalación de bomba/presurizador de agua
    WaterPumpMaintenance,
    /// Instalación o reparación de boiler/calentador de gas
    WaterHeaterService,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
