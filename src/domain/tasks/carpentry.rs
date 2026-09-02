use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para la categoría de Carpintería y Armado de Muebles
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CarpentryTask {
    /// Armado de clóset, ropero o armario modular
    WardrobeAssembly,
    /// Armado de mueble de televisión o centro de entretenimiento
    TvStandAssembly,
    /// Armado de escritorio o silla de oficina/gamer
    DeskOrOfficeChairAssembly,
    /// Armado de base de cama o litera
    BedOrBunkAssembly,
    /// Armado de mesa y sillas de comedor
    DiningSetAssembly,
    /// Ajuste y cepillado de puerta que arrastra o no cierra correctamente
    DoorAdjustment,
    /// Cambio o tensado de malla mosquitera en ventanas
    ScreenMeshReplace,
    /// Cambio o alineación de bisagras, correderas o jaladeras de muebles
    CabinetHardwareReplace,
    /// Encolado y reajuste estructural de sillas o mesas de madera
    FurnitureGluing,
    /// Ajuste mecánico de persianas o cortineros
    BlindAdjustment,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
