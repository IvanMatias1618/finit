use crate::domain::bussines::BussinesCategory;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::pricing::{
    calculate_urgency_tier, get_okupo_click_price, OkupoClickQuote, TaskBasePrice, UrgencyTier,
};
use crate::domain::tasks::*;
use crate::repository::bussines_repository::BussinesRepository;
use axum::extract::Query;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct CatalogCategorySummary {
    pub key: String,
    pub label: String,
    pub description: String,
    pub task_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct CatalogTaskItem {
    pub id: String,
    pub label: String,
    pub category_key: String,
    pub task: BusinessTask,
    pub prices: TaskBasePrice,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct CatalogResponse {
    pub current_tier: UrgencyTier,
    pub categories: Vec<CatalogCategorySummary>,
    pub tasks: Vec<CatalogTaskItem>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct QuoteRequest {
    pub task: BusinessTask,
    #[serde(default)]
    pub force_urgent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct PublicBusinessSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub category: BussinesCategory,
    pub coverage: Option<String>,
    pub schedule: Option<String>,
    pub transport: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CatalogQuery {
    pub category: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategoryBusinessesQuery {
    pub category: String,
}

fn task_item(category_key: &str, id: &str, label: &str, task: BusinessTask) -> CatalogTaskItem {
    let prices = get_okupo_click_price(&task);
    CatalogTaskItem {
        id: id.to_string(),
        label: label.to_string(),
        category_key: category_key.to_string(),
        task,
        prices,
    }
}

/// Catálogo oficial derivado directamente de `get_okupo_click_price` (fuente única de verdad).
pub fn build_catalog_entries() -> (Vec<CatalogCategorySummary>, Vec<CatalogTaskItem>) {
    let tasks = vec![
        // --- Cerrajería ---
        task_item("locksmith", "locksmith.standard_door_opening", "Apertura de puerta residencial", BusinessTask::Locksmith(LocksmithTask::StandardDoorOpening)),
        task_item("locksmith", "locksmith.vehicle_opening", "Apertura de vehículo comercial", BusinessTask::Locksmith(LocksmithTask::VehicleOpening)),
        task_item("locksmith", "locksmith.lock_replacement", "Reemplazo de chapa", BusinessTask::Locksmith(LocksmithTask::LockReplacement)),
        task_item("locksmith", "locksmith.lock_installation", "Instalación de chapa nueva", BusinessTask::Locksmith(LocksmithTask::LockInstallation)),
        task_item("locksmith", "locksmith.high_security_lock", "Cerradura de alta seguridad", BusinessTask::Locksmith(LocksmithTask::HighSecurityLock)),
        task_item("locksmith", "locksmith.deadbolt_installation", "Instalación de cerrojo adicional", BusinessTask::Locksmith(LocksmithTask::DeadboltInstallation)),
        task_item("locksmith", "locksmith.key_duplication", "Duplicado de llaves (hasta 3)", BusinessTask::Locksmith(LocksmithTask::KeyDuplication)),
        task_item("locksmith", "locksmith.safe_opening", "Apertura de caja fuerte", BusinessTask::Locksmith(LocksmithTask::SafeOpening)),

        // --- Plomería ---
        task_item("plumbing", "plumbing.drain_unclog", "Destape de drenaje o cañería", BusinessTask::Plumbing(PlumbingTask::DrainUnclog)),
        task_item("plumbing", "plumbing.faucet_replace", "Reemplazo de mezcladora o llave", BusinessTask::Plumbing(PlumbingTask::FaucetReplace)),
        task_item("plumbing", "plumbing.toilet_hardware", "Cambio de herrajes internos de WC", BusinessTask::Plumbing(PlumbingTask::ToiletHardware)),
        task_item("plumbing", "plumbing.toilet_or_sink_install", "Instalación de WC o lavabo", BusinessTask::Plumbing(PlumbingTask::ToiletOrSinkInstall)),
        task_item("plumbing", "plumbing.water_tank_cleaning", "Lavado de tinaco o cisterna", BusinessTask::Plumbing(PlumbingTask::WaterTankCleaning)),
        task_item("plumbing", "plumbing.solar_heater_maintenance", "Mantenimiento de calentador solar", BusinessTask::Plumbing(PlumbingTask::SolarHeaterMaintenance)),
        task_item("plumbing", "plumbing.leak_repair", "Reparación de fuga o tubería", BusinessTask::Plumbing(PlumbingTask::LeakRepair)),
        task_item("plumbing", "plumbing.water_pump_maintenance", "Bomba o presurizador de agua", BusinessTask::Plumbing(PlumbingTask::WaterPumpMaintenance)),
        task_item("plumbing", "plumbing.water_heater_service", "Servicio a boiler / calentador de gas", BusinessTask::Plumbing(PlumbingTask::WaterHeaterService)),

        // --- Electricidad ---
        task_item("electricity", "electricity.switch_or_outlet_replace", "Cambio de apagador o contacto", BusinessTask::Electricity(ElectricityTask::SwitchOrOutletReplace)),
        task_item("electricity", "electricity.lighting_fixture_install", "Instalación de lámpara o luminaria", BusinessTask::Electricity(ElectricityTask::LightingFixtureInstall)),
        task_item("electricity", "electricity.ceiling_fan_install", "Instalación de ventilador de techo", BusinessTask::Electricity(ElectricityTask::CeilingFanInstall)),
        task_item("electricity", "electricity.breaker_replace", "Cambio de pastilla / breaker", BusinessTask::Electricity(ElectricityTask::BreakerReplace)),
        task_item("electricity", "electricity.short_circuit_repair", "Reparación de corto circuito", BusinessTask::Electricity(ElectricityTask::ShortCircuitRepair)),
        task_item("electricity", "electricity.wiring_distribution", "Cableado nuevo y salidas", BusinessTask::Electricity(ElectricityTask::WiringDistribution)),
        task_item("electricity", "electricity.electrical_panel_balance", "Balanceo o cambio de tablero", BusinessTask::Electricity(ElectricityTask::ElectricalPanelBalance)),

        // --- Limpieza ---
        task_item("cleaning", "cleaning.express_cleaning", "Limpieza express", BusinessTask::Cleaning(CleaningTask::ExpressCleaning)),
        task_item("cleaning", "cleaning.deep_cleaning", "Limpieza profunda", BusinessTask::Cleaning(CleaningTask::DeepCleaning)),
        task_item("cleaning", "cleaning.post_event_cleaning", "Limpieza post-evento", BusinessTask::Cleaning(CleaningTask::PostEventCleaning)),
        task_item("cleaning", "cleaning.sofa_cleaning", "Lavado de sala / sillón", BusinessTask::Cleaning(CleaningTask::SofaCleaning)),
        task_item("cleaning", "cleaning.mattress_cleaning", "Lavado de colchón", BusinessTask::Cleaning(CleaningTask::MattressCleaning)),
        task_item("cleaning", "cleaning.chair_cleaning", "Lavado de sillas tapizadas", BusinessTask::Cleaning(CleaningTask::ChairCleaning)),
        task_item("cleaning", "cleaning.rug_cleaning", "Lavado de tapete desmontable", BusinessTask::Cleaning(CleaningTask::RugCleaning)),
        task_item("cleaning", "cleaning.carpet_cleaning", "Lavado de alfombra fija", BusinessTask::Cleaning(CleaningTask::CarpetCleaning)),
        task_item("cleaning", "cleaning.cushion_cleaning", "Lavado de cojines", BusinessTask::Cleaning(CleaningTask::CushionCleaning)),

        // --- Carpintería ---
        task_item("carpentry", "carpentry.wardrobe_assembly", "Armado de clóset o ropero", BusinessTask::Carpentry(CarpentryTask::WardrobeAssembly)),
        task_item("carpentry", "carpentry.tv_stand_assembly", "Armado de mueble de TV", BusinessTask::Carpentry(CarpentryTask::TvStandAssembly)),
        task_item("carpentry", "carpentry.desk_or_office_chair_assembly", "Armado de escritorio o silla", BusinessTask::Carpentry(CarpentryTask::DeskOrOfficeChairAssembly)),
        task_item("carpentry", "carpentry.bed_or_bunk_assembly", "Armado de cama o litera", BusinessTask::Carpentry(CarpentryTask::BedOrBunkAssembly)),
        task_item("carpentry", "carpentry.dining_set_assembly", "Armado de comedor", BusinessTask::Carpentry(CarpentryTask::DiningSetAssembly)),
        task_item("carpentry", "carpentry.door_adjustment", "Ajuste y cepillado de puerta", BusinessTask::Carpentry(CarpentryTask::DoorAdjustment)),
        task_item("carpentry", "carpentry.screen_mesh_replace", "Cambio de malla mosquitera", BusinessTask::Carpentry(CarpentryTask::ScreenMeshReplace)),
        task_item("carpentry", "carpentry.cabinet_hardware_replace", "Bisagras, correderas o jaladeras", BusinessTask::Carpentry(CarpentryTask::CabinetHardwareReplace)),
        task_item("carpentry", "carpentry.furniture_gluing", "Encolado y ajuste de muebles", BusinessTask::Carpentry(CarpentryTask::FurnitureGluing)),
        task_item("carpentry", "carpentry.blind_adjustment", "Ajuste de persianas o cortineros", BusinessTask::Carpentry(CarpentryTask::BlindAdjustment)),

        // --- Albañilería y Pintura ---
        task_item("masonry", "masonry.wall_patching", "Resane de grietas y muros", BusinessTask::Masonry(MasonryTask::WallPatching)),
        task_item("masonry", "masonry.tile_replacement", "Sustitución de loseta o azulejo", BusinessTask::Masonry(MasonryTask::TileReplacement)),
        task_item("masonry", "masonry.room_painting", "Pintura de habitación completa", BusinessTask::Masonry(MasonryTask::RoomPainting)),
        task_item("masonry", "masonry.accent_wall_painting", "Pintura de muro o fachada", BusinessTask::Masonry(MasonryTask::AccentWallPainting)),
        task_item("masonry", "masonry.waterproofing", "Impermeabilización", BusinessTask::Masonry(MasonryTask::Waterproofing)),
        task_item("masonry", "masonry.plaster_repair", "Reparación de aplanados", BusinessTask::Masonry(MasonryTask::PlasterRepair)),

        // --- Herrería ---
        task_item("blacksmithing", "blacksmithing.gate_or_door_repair", "Reparación de portón o puerta metálica", BusinessTask::Blacksmithing(BlacksmithingTask::GateOrDoorRepair)),
        task_item("blacksmithing", "blacksmithing.window_grill_install", "Protecciones para ventanas", BusinessTask::Blacksmithing(BlacksmithingTask::WindowGrillInstall)),
        task_item("blacksmithing", "blacksmithing.latch_or_lock_repair", "Pasador o chapa de herrería", BusinessTask::Blacksmithing(BlacksmithingTask::LatchOrLockRepair)),
        task_item("blacksmithing", "blacksmithing.cat_ladder_anchoring", "Anclaje de escalera marinera", BusinessTask::Blacksmithing(BlacksmithingTask::CatLadderAnchoring)),
        task_item("blacksmithing", "blacksmithing.blacksmithing_touch_up", "Retoque y pintura anticorrosiva", BusinessTask::Blacksmithing(BlacksmithingTask::BlacksmithingTouchUp)),

        // --- Fletes y Mudanzas ---
        task_item("freight", "freight.pickup_freight", "Flete ligero en pick-up", BusinessTask::Freight(FreightTask::PickupFreight)),
        task_item("freight", "freight.medium_freight", "Flete mediano con ayudante", BusinessTask::Freight(FreightTask::MediumFreight)),
        task_item("freight", "freight.full_moving", "Mudanza residencial completa", BusinessTask::Freight(FreightTask::FullMoving)),
        task_item("freight", "freight.debris_removal", "Retiro de escombro o muebles", BusinessTask::Freight(FreightTask::DebrisRemoval)),

        // --- Instalaciones ---
        task_item("installations", "installations.tv_mounting", "Montaje de TV en muro", BusinessTask::Installations(InstallationsTask::TvMounting)),
        task_item("installations", "installations.picture_or_mirror_hanging", "Colgado de cuadros o espejos", BusinessTask::Installations(InstallationsTask::PictureOrMirrorHanging)),
        task_item("installations", "installations.curtain_or_blind_install", "Instalación de cortinero o persiana", BusinessTask::Installations(InstallationsTask::CurtainOrBlindInstall)),
        task_item("installations", "installations.mini_split_install", "Instalación de minisplit", BusinessTask::Installations(InstallationsTask::MiniSplitInstall)),
        task_item("installations", "installations.floating_panel_assembly", "Panel de TV o mueble flotante", BusinessTask::Installations(InstallationsTask::FloatingPanelAssembly)),

        // --- Automotriz ---
        task_item("automotive", "automotive.jump_start", "Paso de corriente / batería", BusinessTask::Automotive(AutomotiveTask::JumpStart)),
        task_item("automotive", "automotive.tire_change", "Cambio de llanta de refacción", BusinessTask::Automotive(AutomotiveTask::TireChange)),
        task_item("automotive", "automotive.interior_upholstery_cleaning", "Lavado de vestiduras de auto", BusinessTask::Automotive(AutomotiveTask::InteriorUpholsteryCleaning)),
        task_item("automotive", "automotive.headlight_restoration", "Restauración de faros", BusinessTask::Automotive(AutomotiveTask::HeadlightRestoration)),
        task_item("automotive", "automotive.oil_and_filter_change", "Cambio de aceite y filtros", BusinessTask::Automotive(AutomotiveTask::OilAndFilterChange)),

        // --- Jardinería ---
        task_item("gardening", "gardening.lawn_mowing", "Corte de pasto / césped", BusinessTask::Gardening(GardeningTask::LawnMowing)),
        task_item("gardening", "gardening.tree_and_shrub_pruning", "Poda de árboles y arbustos", BusinessTask::Gardening(GardeningTask::TreeAndShrubPruning)),
        task_item("gardening", "gardening.weeding_and_cleaning", "Desmalezado y limpieza de jardín", BusinessTask::Gardening(GardeningTask::WeedingAndCleaning)),
        task_item("gardening", "gardening.irrigation_maintenance", "Mantenimiento de riego", BusinessTask::Gardening(GardeningTask::IrrigationMaintenance)),
        task_item("gardening", "gardening.fumigation_and_fertilization", "Fumigación y fertilización", BusinessTask::Gardening(GardeningTask::FumigationAndFertilization)),
    ];

    let category_defs: &[(&str, &str, &str)] = &[
        ("locksmith", "Cerrajería", "Aperturas, chapas y seguridad"),
        ("plumbing", "Plomería", "Fugas, drenajes y calentadores"),
        ("electricity", "Electricidad", "Contactos, luminarias y fallas"),
        ("cleaning", "Limpieza", "Hogar, oficinas y tapicería"),
        ("carpentry", "Carpintería", "Armado y ajuste de muebles"),
        ("masonry", "Albañilería y Pintura", "Resanes, loseta e impermeabilización"),
        ("blacksmithing", "Herrería", "Portones, rejas y soldadura"),
        ("freight", "Fletes y Mudanzas", "Carga ligera, mediana y mudanzas"),
        ("installations", "Instalaciones", "TV, repisas, cortinas y minisplit"),
        ("automotive", "Automotriz", "Auxilio vial y estética"),
        ("gardening", "Jardinería", "Pasto, poda y riego"),
    ];

    let categories = category_defs
        .iter()
        .map(|&(key, label, description)| CatalogCategorySummary {
            key: key.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            task_count: tasks.iter().filter(|t| t.category_key == key).count(),
        })
        .collect();

    (categories, tasks)
}

/// GET /api/catalog?category=<key>
pub async fn get_catalog_handler(Query(query): Query<CatalogQuery>) -> impl IntoResponse {
    let (categories, all_tasks) = build_catalog_entries();
    let tasks = match query.category.as_deref().map(|s| s.trim().to_lowercase()) {
        Some(ref cat) if !cat.is_empty() && cat != "all" => all_tasks
            .into_iter()
            .filter(|t| t.category_key == *cat)
            .collect(),
        _ => all_tasks,
    };

    let current_tier = calculate_urgency_tier(Utc::now(), false);
    Json(CatalogResponse {
        current_tier,
        categories,
        tasks,
    })
}

/// GET /api/catalog/categories
pub async fn get_categories_handler() -> impl IntoResponse {
    let (categories, _) = build_catalog_entries();
    Json(categories)
}

/// POST /api/pricing/quote
pub async fn quote_service_handler(Json(payload): Json<QuoteRequest>) -> impl IntoResponse {
    let quote = OkupoClickQuote::quote(payload.task, payload.force_urgent);
    Json(quote)
}

/// GET /api/catalog/collaborators?category=<BussinesCategory>
pub async fn list_available_businesses_handler(
    Extension(business_repo): Extension<BussinesRepository>,
    Query(query): Query<CategoryBusinessesQuery>,
) -> AccountResult<impl IntoResponse> {
    let category = BussinesCategory::from_str(query.category.trim());
    let businesses = business_repo
        .find_by_category(&category)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando negocios disponibles.".to_string()))?;

    let summaries: Vec<PublicBusinessSummary> = businesses
        .into_iter()
        .map(|b| PublicBusinessSummary {
            id: b.id,
            name: b.name,
            category: b.category,
            coverage: b.coverage,
            schedule: b.schedule,
            transport: b.transport,
        })
        .collect();

    Ok(Json(summaries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pricing::OkupoSplit;
    use chrono::TimeZone;
    use std::collections::HashSet;

    #[test]
    fn test_catalog_entries_valid_and_unique() {
        let (categories, tasks) = build_catalog_entries();
        assert_eq!(categories.len(), 11);
        assert!(tasks.len() >= 60);

        let mut seen = HashSet::new();
        for task in &tasks {
            assert!(seen.insert(task.id.clone()), "ID duplicado: {}", task.id);
            assert!(task.prices.normal > 0.0);
            assert!(task.prices.normal <= task.prices.medium);
            assert!(task.prices.medium <= task.prices.urgent);
        }
        assert!(categories.iter().all(|c| c.task_count > 0));
    }

    #[test]
    fn test_urgency_tiers_cdmx() {
        // Lunes 2026-12-14 10:00 CDMX == 16:00 UTC -> Normal
        let normal = Utc.with_ymd_and_hms(2026, 12, 14, 16, 0, 0).unwrap();
        assert_eq!(calculate_urgency_tier(normal, false), UrgencyTier::Normal);
        assert_eq!(calculate_urgency_tier(normal, true), UrgencyTier::Urgent);

        // Lunes 19:00 CDMX == 01:00 UTC del martes -> Medium
        let evening = Utc.with_ymd_and_hms(2026, 12, 15, 1, 0, 0).unwrap();
        assert_eq!(calculate_urgency_tier(evening, false), UrgencyTier::Medium);

        // Sábado 12:00 CDMX == 18:00 UTC -> Medium
        let saturday = Utc.with_ymd_and_hms(2026, 12, 12, 18, 0, 0).unwrap();
        assert_eq!(calculate_urgency_tier(saturday, false), UrgencyTier::Medium);

        // Navidad 25 dic 12:00 CDMX == 18:00 UTC -> Medium
        let holiday = Utc.with_ymd_and_hms(2026, 12, 25, 18, 0, 0).unwrap();
        assert_eq!(calculate_urgency_tier(holiday, false), UrgencyTier::Medium);

        // Madrugada 02:00 CDMX == 08:00 UTC -> Urgent
        let night = Utc.with_ymd_and_hms(2026, 12, 14, 8, 0, 0).unwrap();
        assert_eq!(calculate_urgency_tier(night, false), UrgencyTier::Urgent);
    }

    #[test]
    fn test_okupo_split_math() {
        let split = OkupoSplit::calculate(1000.0);
        assert_eq!(split.collaborator_gross, 750.0);
        assert_eq!(split.platform_fee, 150.0);
        assert_eq!(split.owner_share, 50.0);
        assert_eq!(split.partner_share, 50.0);
        assert_eq!(split.tax_isr, 7.5);
        assert_eq!(split.tax_iva, 60.0);
        assert_eq!(split.tax_imss, 11.25);
        assert_eq!(split.total_tax_withholding, 78.75);
        assert_eq!(split.collaborator_net, 671.25);
    }
}
