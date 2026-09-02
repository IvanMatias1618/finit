use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tareas estándar y finitas para Instalaciones Especializadas del Hogar
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InstallationsTask {
    /// Montaje de soporte y fijación de televisión en muro
    TvMounting,
    /// Fijación y nivelación de cuadros, espejos o repisas decorativas
    PictureOrMirrorHanging,
    /// Instalación de cortineros, rieles o persianas
    CurtainOrBlindInstall,
    /// Instalación y montaje de minisplit o equipo de aire acondicionado
    MiniSplitInstall,
    /// Ensamble y anclaje de panel de TV o mueble flotante
    FloatingPanelAssembly,
    /// Tarea personalizada o no listada
    #[serde(untagged)]
    Other(String),
}
