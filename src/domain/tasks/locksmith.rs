use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para la categoría de Cerrajería
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LocksmithTask {
    /// Apertura de cerraduras residenciales comunes (perilla o cerrojo)
    StandardDoorOpening,
    /// Apertura de autos comerciales con llaves adentro
    VehicleOpening,
    /// Reemplazo de chapa en orificio existente
    LockReplacement,
    /// Instalación de chapa nueva con perforación
    LockInstallation,
    /// Instalación de mecanismo de alta seguridad (multipunto, digital o electrónica)
    HighSecurityLock,
    /// Colocación de cerrojo de seguridad adicional
    DeadboltInstallation,
    /// Duplicado de llaves tradicionales
    KeyDuplication,
    /// Apertura y reparación de cajas fuertes
    SafeOpening,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
