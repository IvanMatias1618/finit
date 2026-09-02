pub mod automotive;
pub mod blacksmithing;
pub mod carpentry;
pub mod cleaning;
pub mod electricity;
pub mod freight;
pub mod gardening;
pub mod installations;
pub mod locksmith;
pub mod masonry;
pub mod plumbing;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use automotive::AutomotiveTask;
pub use blacksmithing::BlacksmithingTask;
pub use carpentry::CarpentryTask;
pub use cleaning::CleaningTask;
pub use electricity::ElectricityTask;
pub use freight::FreightTask;
pub use gardening::GardeningTask;
pub use installations::InstallationsTask;
pub use locksmith::LocksmithTask;
pub use masonry::MasonryTask;
pub use plumbing::PlumbingTask;

/// Representa una tarea o servicio específico ofrecido por un negocio.
/// Organizado por categorías con discriminante etiquetado para compatibilidad JSON y TS.
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(tag = "category", content = "task", rename_all = "snake_case")]
#[ts(export)]
pub enum BusinessTask {
    Plumbing(PlumbingTask),
    Locksmith(LocksmithTask),
    Electricity(ElectricityTask),
    Cleaning(CleaningTask),
    Carpentry(CarpentryTask),
    Masonry(MasonryTask),
    Blacksmithing(BlacksmithingTask),
    Freight(FreightTask),
    Installations(InstallationsTask),
    Automotive(AutomotiveTask),
    Gardening(GardeningTask),
    General(String),
    #[serde(untagged)]
    Other(String),
}
