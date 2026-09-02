use chrono::{DateTime, Datelike, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Nivel de urgencia tarifaria según horario, día y demanda
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UrgencyTier {
    /// Horario habitual diurno (Lunes a Viernes 08:00 - 17:59)
    Normal,
    /// Horario vespertino (18:00 - 22:59), fines de semana o días festivos
    Medium,
    /// Horario nocturno (23:00 - 07:59) o botón de emergencia Okupo-Clic
    Urgent,
}

/// Días festivos oficiales y de alta demanda en México (día, mes)
const DIAS_FESTIVOS_MEXICO: &[(u32, u32)] = &[
    (1, 1),   // Año Nuevo
    (5, 2),   // Día de la Constitución
    (21, 3),  // Natalicio de Benito Juárez
    (1, 5),   // Día del Trabajo
    (16, 9),  // Día de la Independencia
    (20, 11), // Revolución Mexicana
    (24, 12), // Nochebuena
    (25, 12), // Navidad
    (31, 12), // Fin de Año
];

/// Determina el nivel de urgencia actual en tiempo real usando la zona horaria CDMX (UTC-6)
pub fn calculate_urgency_tier(now_utc: DateTime<Utc>, force_urgent: bool) -> UrgencyTier {
    if force_urgent {
        return UrgencyTier::Urgent;
    }

    // Convertir a horario CDMX (UTC-6)
    let cdmx_offset = FixedOffset::west_opt(6 * 3600).unwrap_or(FixedOffset::east_opt(0).unwrap());
    let cdmx_time = now_utc.with_timezone(&cdmx_offset);

    let hour = cdmx_time.hour();
    let weekday = cdmx_time.weekday().num_days_from_monday(); // 0 = Lunes, 5 = Sábado, 6 = Domingo
    let day = cdmx_time.day();
    let month = cdmx_time.month();

    let is_holiday = DIAS_FESTIVOS_MEXICO.iter().any(|&(d, m)| d == day && m == month);

    // 1. Tarifa Urgente: Entre las 23:00 y las 07:59
    if hour >= 23 || hour < 8 {
        return UrgencyTier::Urgent;
    }

    // 2. Tarifa Media: Sábados, Domingos, Festivos o tarde (18:00 a 22:59)
    if weekday >= 5 || is_holiday || (hour >= 18 && hour < 23) {
        return UrgencyTier::Medium;
    }

    // 3. Tarifa Normal
    UrgencyTier::Normal
}
