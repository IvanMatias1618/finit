use crate::domain::pricing::tiers::UrgencyTier;
use crate::domain::tasks::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Estructura de tarifa base oficial para una tarea en la modalidad Okupo-Clic
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct TaskBasePrice {
    /// Tarifa diurna normal
    pub normal: f64,
    /// Tarifa media (tardes, fines de semana, festivos)
    pub medium: f64,
    /// Tarifa urgente (nocturna o botón de emergencia)
    pub urgent: f64,
    /// Nota o restricción operativa del servicio
    pub note: Option<String>,
}

impl TaskBasePrice {
    pub fn new(normal: f64, medium: f64, urgent: f64, note: Option<&str>) -> Self {
        Self {
            normal,
            medium,
            urgent,
            note: note.map(|s| s.to_string()),
        }
    }

    /// Obtiene el precio según el tier de urgencia actual
    pub fn price_for(&self, tier: UrgencyTier) -> f64 {
        match tier {
            UrgencyTier::Normal => self.normal,
            UrgencyTier::Medium => self.medium,
            UrgencyTier::Urgent => self.urgent,
        }
    }
}

/// Devuelve la tarifa oficial de la plataforma para Okupo-Clic según la tarea solicitada
pub fn get_okupo_click_price(task: &BusinessTask) -> TaskBasePrice {
    match task {
        // --- CERRAJERÍA ---
        BusinessTask::Locksmith(LocksmithTask::StandardDoorOpening) => TaskBasePrice::new(
            499.99,
            779.99,
            1099.99,
            Some("Solo cubre cerraduras comunes (perilla/cerrojo). Chapas multipunto o digitales requieren cotización especial."),
        ),
        BusinessTask::Locksmith(LocksmithTask::VehicleOpening) => TaskBasePrice::new(
            549.99,
            849.99,
            1199.99,
            Some("Solo autos comerciales con llaves adentro. Autos de lujo o llaves perdidas requieren cotizar."),
        ),
        BusinessTask::Locksmith(LocksmithTask::LockReplacement) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Reemplazo en orificio existente (herraje no incluido). Si requiere apertura forzada previa, favor de cotizar."),
        ),
        BusinessTask::Locksmith(LocksmithTask::LockInstallation) => TaskBasePrice::new(
            599.99,
            899.99,
            1249.99,
            Some("Mano de obra de sustitución y ajuste."),
        ),
        BusinessTask::Locksmith(LocksmithTask::HighSecurityLock) => TaskBasePrice::new(
            899.99,
            1349.99,
            1849.99,
            Some("Instalación de mecanismo de alta seguridad suministrado por el cliente."),
        ),
        BusinessTask::Locksmith(LocksmithTask::DeadboltInstallation) => TaskBasePrice::new(
            499.99,
            749.99,
            1049.99,
            Some("Mano de obra para colocación de cerrojo adicional."),
        ),
        BusinessTask::Locksmith(LocksmithTask::KeyDuplication) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Incluye visita y hasta 3 llaves tradicionales de dientes."),
        ),
        BusinessTask::Locksmith(LocksmithTask::SafeOpening) => TaskBasePrice::new(
            1199.99,
            1699.99,
            2499.99,
            Some("Apertura de caja fuerte residencial."),
        ),
        BusinessTask::Locksmith(LocksmithTask::Other(_)) => TaskBasePrice::new(
            499.99,
            799.99,
            1199.99,
            Some("Servicio de cerrajería personalizado."),
        ),

        // --- PLOMERÍA ---
        BusinessTask::Plumbing(PlumbingTask::DrainUnclog) => TaskBasePrice::new(
            499.99,
            749.99,
            1099.99,
            Some("Destape manual o con ventosa en tarjas, lavabos o WC."),
        ),
        BusinessTask::Plumbing(PlumbingTask::FaucetReplace) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Mano de obra para reemplazo de mezcladora o llave (herraje no incluido)."),
        ),
        BusinessTask::Plumbing(PlumbingTask::ToiletHardware) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Cambio de herraje interno (válvulas/flotador) suministrado por el cliente."),
        ),
        BusinessTask::Plumbing(PlumbingTask::ToiletOrSinkInstall) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("Colocación de WC o lavabo nuevo en conexiones existentes."),
        ),
        BusinessTask::Plumbing(PlumbingTask::WaterTankCleaning) => TaskBasePrice::new(
            699.99,
            1049.99,
            1549.99,
            Some("Hasta 1,500 L. Cerrar llave de paso 24 horas antes para no desperdiciar agua."),
        ),
        BusinessTask::Plumbing(PlumbingTask::SolarHeaterMaintenance) => TaskBasePrice::new(
            749.99,
            1099.99,
            1599.99,
            Some("Limpieza de tubos y drenado de sedimentos de calentador solar."),
        ),
        BusinessTask::Plumbing(PlumbingTask::LeakRepair) => TaskBasePrice::new(
            499.99,
            749.99,
            1099.99,
            Some("Reparación de fuga visible en tubería residencial."),
        ),
        BusinessTask::Plumbing(PlumbingTask::WaterPumpMaintenance) => TaskBasePrice::new(
            599.99,
            899.99,
            1299.99,
            Some("Mantenimiento preventivo de bomba de agua o presurizador."),
        ),
        BusinessTask::Plumbing(PlumbingTask::WaterHeaterService) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("Revisión o encendido de boiler residencial."),
        ),
        BusinessTask::Plumbing(PlumbingTask::Other(_)) => TaskBasePrice::new(
            499.99,
            749.99,
            1099.99,
            Some("Servicio de plomería personalizado."),
        ),

        // --- ELECTRICIDAD ---
        BusinessTask::Electricity(ElectricityTask::SwitchOrOutletReplace) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Reemplazo de hasta 2 piezas en cableado existente."),
        ),
        BusinessTask::Electricity(ElectricityTask::LightingFixtureInstall) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Montaje y conexión en salida eléctrica existente hasta 3m de altura."),
        ),
        BusinessTask::Electricity(ElectricityTask::CeilingFanInstall) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("Ensamble y montaje de ventilador de techo."),
        ),
        BusinessTask::Electricity(ElectricityTask::BreakerReplace) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Reemplazo de pastilla termomagnética en centro de carga."),
        ),
        BusinessTask::Electricity(ElectricityTask::ShortCircuitRepair) => TaskBasePrice::new(
            599.99,
            899.99,
            1299.99,
            Some("Diagnóstico y solución de corto circuito en circuito local."),
        ),
        BusinessTask::Electricity(ElectricityTask::WiringDistribution) => TaskBasePrice::new(
            699.99,
            1049.99,
            1499.99,
            Some("Tendido de cableado para nueva salida eléctrica."),
        ),
        BusinessTask::Electricity(ElectricityTask::ElectricalPanelBalance) => TaskBasePrice::new(
            899.99,
            1299.99,
            1899.99,
            Some("Balanceo y reordenamiento de cargas en panel."),
        ),
        BusinessTask::Electricity(ElectricityTask::Other(_)) => TaskBasePrice::new(
            449.99,
            679.99,
            999.99,
            Some("Servicio eléctrico personalizado."),
        ),

        // --- LIMPIEZA ---
        BusinessTask::Cleaning(CleaningTask::ExpressCleaning) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Límite de 4 horas de trabajo en áreas comunes."),
        ),
        BusinessTask::Cleaning(CleaningTask::DeepCleaning) => TaskBasePrice::new(
            1099.99,
            1599.99,
            2199.99,
            Some("Inmuebles vacíos hasta 150m2 o 3 recámaras."),
        ),
        BusinessTask::Cleaning(CleaningTask::PostEventCleaning) => TaskBasePrice::new(
            599.99,
            899.99,
            1299.99,
            Some("Recolección de basura, lavado de vajilla básica y trapeado."),
        ),
        BusinessTask::Cleaning(CleaningTask::SofaCleaning) => TaskBasePrice::new(
            749.99,
            1099.99,
            1549.99,
            Some("Lavado de sala de hasta 5 asientos por inyección-succión."),
        ),
        BusinessTask::Cleaning(CleaningTask::MattressCleaning) => TaskBasePrice::new(
            549.99,
            799.99,
            1149.99,
            Some("Lavado de colchón cualquier tamaño residencial."),
        ),
        BusinessTask::Cleaning(CleaningTask::ChairCleaning) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Paquete de hasta 4 sillas tapizadas."),
        ),
        BusinessTask::Cleaning(CleaningTask::RugCleaning) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Tapete desmontable en domicilio."),
        ),
        BusinessTask::Cleaning(CleaningTask::CarpetCleaning) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("Hasta 16 m2 de alfombra fija."),
        ),
        BusinessTask::Cleaning(CleaningTask::CushionCleaning) => TaskBasePrice::new(
            149.99,
            249.99,
            399.99,
            Some("Paquete de 2 cojines como complemento."),
        ),
        BusinessTask::Cleaning(CleaningTask::Other(_)) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Servicio de limpieza personalizado."),
        ),

        // --- CARPINTERÍA & ARMADO ---
        BusinessTask::Carpentry(CarpentryTask::WardrobeAssembly) => TaskBasePrice::new(
            849.99,
            1249.99,
            1749.99,
            Some("Armario modular de 2 a 3 puertas."),
        ),
        BusinessTask::Carpentry(CarpentryTask::TvStandAssembly) => TaskBasePrice::new(
            599.99,
            899.99,
            1299.99,
            Some("Mueble de televisión o centro de entretenimiento."),
        ),
        BusinessTask::Carpentry(CarpentryTask::DeskOrOfficeChairAssembly) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Escritorio o silla de oficina/gamer."),
        ),
        BusinessTask::Carpentry(CarpentryTask::BedOrBunkAssembly) => TaskBasePrice::new(
            499.99,
            749.99,
            1049.99,
            Some("Base de cama o litera estructural."),
        ),
        BusinessTask::Carpentry(CarpentryTask::DiningSetAssembly) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Mesa y sillas de juego residencial."),
        ),
        BusinessTask::Carpentry(CarpentryTask::DoorAdjustment) => TaskBasePrice::new(
            349.99,
            499.99,
            699.99,
            Some("Ajuste de 1 puerta que arrastra o no cierra."),
        ),
        BusinessTask::Carpentry(CarpentryTask::ScreenMeshReplace) => TaskBasePrice::new(
            299.99,
            449.99,
            649.99,
            Some("Cambio de malla mosquitera de 1 marco estándar."),
        ),
        BusinessTask::Carpentry(CarpentryTask::CabinetHardwareReplace) => TaskBasePrice::new(
            349.99,
            499.99,
            699.99,
            Some("Cambio o alineación de chapa o juego de correderas/jaladeras."),
        ),
        BusinessTask::Carpentry(CarpentryTask::FurnitureGluing) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Reajuste y encolado de hasta 2 sillas o 1 mesa pequeña."),
        ),
        BusinessTask::Carpentry(CarpentryTask::BlindAdjustment) => TaskBasePrice::new(
            349.99,
            499.99,
            699.99,
            Some("Ajuste mecánico de 1 persiana estándar."),
        ),
        BusinessTask::Carpentry(CarpentryTask::Other(_)) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Trabajo de carpintería personalizado."),
        ),

        // --- ALBAÑILERÍA & PINTURA ---
        BusinessTask::Masonry(MasonryTask::WallPatching) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Resane de muros hasta 2 metros lineales."),
        ),
        BusinessTask::Masonry(MasonryTask::TileReplacement) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Cambio y emboquillado de 1 a 3 piezas de loseta."),
        ),
        BusinessTask::Masonry(MasonryTask::RoomPainting) => TaskBasePrice::new(
            899.99,
            1299.99,
            1799.99,
            Some("Cuarto hasta 4x4m (muros y plafón). Cliente proporciona pintura."),
        ),
        BusinessTask::Masonry(MasonryTask::AccentWallPainting) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Superficie máxima de 12 m2. Cliente proporciona pintura."),
        ),
        BusinessTask::Masonry(MasonryTask::Waterproofing) => TaskBasePrice::new(
            999.99,
            1499.99,
            2199.99,
            Some("Impermeabilización de losa residencial."),
        ),
        BusinessTask::Masonry(MasonryTask::PlasterRepair) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Reparación de yeso o aplanado."),
        ),
        BusinessTask::Masonry(MasonryTask::Other(_)) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Trabajo de albañilería personalizado."),
        ),

        // --- HERRERÍA & SOLDADURA ---
        BusinessTask::Blacksmithing(BlacksmithingTask::GateOrDoorRepair) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("1 hoja de portón o puerta con soldadura menor."),
        ),
        BusinessTask::Blacksmithing(BlacksmithingTask::WindowGrillInstall) => TaskBasePrice::new(
            549.99,
            799.99,
            1149.99,
            Some("Instalación de 1 protección metálica estándar."),
        ),
        BusinessTask::Blacksmithing(BlacksmithingTask::LatchOrLockRepair) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Alineación de pasador o chapa de herrería."),
        ),
        BusinessTask::Blacksmithing(BlacksmithingTask::CatLadderAnchoring) => TaskBasePrice::new(
            699.99,
            999.99,
            1399.99,
            Some("Fijación de escalera marinera."),
        ),
        BusinessTask::Blacksmithing(BlacksmithingTask::BlacksmithingTouchUp) => TaskBasePrice::new(
            599.99,
            899.99,
            1299.99,
            Some("Mantenimiento y pintura anticorrosiva de 1 pieza pequeña."),
        ),
        BusinessTask::Blacksmithing(BlacksmithingTask::Other(_)) => TaskBasePrice::new(
            549.99,
            799.99,
            1199.99,
            Some("Trabajo de herrería personalizado."),
        ),

        // --- FLETES & MUDANZAS ---
        BusinessTask::Freight(FreightTask::PickupFreight) => TaskBasePrice::new(
            399.99,
            579.99,
            799.99,
            Some("Hasta 15 km en pick-up, solo chofer (cliente apoya a cargar en PB)."),
        ),
        BusinessTask::Freight(FreightTask::MediumFreight) => TaskBasePrice::new(
            849.99,
            1199.99,
            1649.99,
            Some("Hasta 15 km, incluye chofer y 1 ayudante cargador en PB."),
        ),
        BusinessTask::Freight(FreightTask::FullMoving) => TaskBasePrice::new(
            1899.99,
            2499.99,
            3499.99,
            Some("Mudanza residencial completa con equipo."),
        ),
        BusinessTask::Freight(FreightTask::DebrisRemoval) => TaskBasePrice::new(
            699.99,
            999.99,
            1399.99,
            Some("Retiro y traslado de escombros o muebles en desuso."),
        ),
        BusinessTask::Freight(FreightTask::Other(_)) => TaskBasePrice::new(
            499.99,
            749.99,
            1099.99,
            Some("Servicio de flete personalizado."),
        ),

        // --- INSTALACIONES ---
        BusinessTask::Installations(InstallationsTask::TvMounting) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Montaje de 1 soporte de TV en pared de concreto o ladrillo."),
        ),
        BusinessTask::Installations(InstallationsTask::PictureOrMirrorHanging) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Fijación de hasta 3 piezas medianas o 1 espejo grande."),
        ),
        BusinessTask::Installations(InstallationsTask::CurtainOrBlindInstall) => TaskBasePrice::new(
            349.99,
            499.99,
            699.99,
            Some("Instalación de 1 cortinero o persiana estándar."),
        ),
        BusinessTask::Installations(InstallationsTask::MiniSplitInstall) => TaskBasePrice::new(
            1799.99,
            2299.99,
            3199.99,
            Some("Montaje de evaporadora y condensadora con kit de tuberías original hasta 3m."),
        ),
        BusinessTask::Installations(InstallationsTask::FloatingPanelAssembly) => TaskBasePrice::new(
            649.99,
            949.99,
            1399.99,
            Some("Ensamble y anclaje de 1 panel flotante."),
        ),
        BusinessTask::Installations(InstallationsTask::Other(_)) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Instalación especializada personalizada."),
        ),

        // --- AUTOMOTRIZ ---
        BusinessTask::Automotive(AutomotiveTask::JumpStart) => TaskBasePrice::new(
            299.99,
            449.99,
            649.99,
            Some("Paso de corriente y lectura de voltaje de batería."),
        ),
        BusinessTask::Automotive(AutomotiveTask::TireChange) => TaskBasePrice::new(
            399.99,
            499.99,
            699.99,
            Some("Cambio por neumático de refacción o inflado con compresor portátil."),
        ),
        BusinessTask::Automotive(AutomotiveTask::InteriorUpholsteryCleaning) => TaskBasePrice::new(
            649.99,
            899.99,
            1299.99,
            Some("Limpieza por inyección-succión de asientos de auto."),
        ),
        BusinessTask::Automotive(AutomotiveTask::HeadlightRestoration) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Lijado y pulido abrillantador de 1 par de faros."),
        ),
        BusinessTask::Automotive(AutomotiveTask::OilAndFilterChange) => TaskBasePrice::new(
            499.99,
            649.99,
            949.99,
            Some("Mano de obra a domicilio (cliente adquiere aceite y filtros)."),
        ),
        BusinessTask::Automotive(AutomotiveTask::Other(_)) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Auxilio automotriz personalizado."),
        ),

        // --- JARDINERÍA ---
        BusinessTask::Gardening(GardeningTask::LawnMowing) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Poda y orillado de pasto residencial."),
        ),
        BusinessTask::Gardening(GardeningTask::TreeAndShrubPruning) => TaskBasePrice::new(
            499.99,
            749.99,
            1049.99,
            Some("Poda estética y formación de arbustos."),
        ),
        BusinessTask::Gardening(GardeningTask::WeedingAndCleaning) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Desmalezado manual de jardineras."),
        ),
        BusinessTask::Gardening(GardeningTask::IrrigationMaintenance) => TaskBasePrice::new(
            499.99,
            749.99,
            1099.99,
            Some("Revisión y ajuste de aspersores."),
        ),
        BusinessTask::Gardening(GardeningTask::FumigationAndFertilization) => TaskBasePrice::new(
            599.99,
            899.99,
            1249.99,
            Some("Aplicación de nutrientes y fertilización."),
        ),
        BusinessTask::Gardening(GardeningTask::Other(_)) => TaskBasePrice::new(
            399.99,
            599.99,
            849.99,
            Some("Servicio de jardinería personalizado."),
        ),

        // --- GENERAL & OTHER ---
        BusinessTask::General(_) | BusinessTask::Other(_) => TaskBasePrice::new(
            449.99,
            679.99,
            949.99,
            Some("Servicio general o personalizado."),
        ),
    }
}
