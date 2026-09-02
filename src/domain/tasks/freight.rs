use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Fletes, Carga y Mudanzas
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FreightTask {
    /// Flete ligero en pick-up (hasta 15 km, solo chofer)
    PickupFreight,
    /// Flete mediano en camioneta de estacas/van (con chofer y 1 ayudante)
    MediumFreight,
    /// Mudanza residencial completa
    FullMoving,
    /// Retiro y traslado de escombros o muebles en desuso
    DebrisRemoval,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
