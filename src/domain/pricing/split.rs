use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Política de distribución de fondos proporcional (Split Payments) para Okupo-Clic.
/// Todos los colaboradores que aceptan pedidos bajo la modalidad Okupo-Clic
/// aceptan que las ganancias se distribuyan de forma transparente bajo esta fórmula.
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct OkupoSplit {
    /// Monto total cobrado al cliente (MXN)
    pub total: f64,

    /// Ganancia bruta del Colaborador (75% del total)
    pub collaborator_gross: f64,

    /// Retención de ISR (1% del monto bruto del colaborador)
    pub tax_isr: f64,

    /// Retención de IVA (8% del monto bruto del colaborador)
    pub tax_iva: f64,

    /// Retención de IMSS / Seguro (1.5% del monto bruto del colaborador)
    pub tax_imss: f64,

    /// Total de retenciones fiscales aplicadas (10.5% sobre la parte del colaborador)
    pub total_tax_withholding: f64,

    /// Ganancia NETA final depositada al Colaborador
    pub collaborator_net: f64,

    /// Tarifa operativa de la plataforma Okupo Clic (15% del total)
    pub platform_fee: f64,

    /// Participación del Fundador / Dueño (5% del total)
    pub owner_share: f64,

    /// Participación del Socio (5% del total)
    pub partner_share: f64,
}

impl OkupoSplit {
    /// Calcula el desglose financiero proporcional exacto a partir del monto total cobrado
    pub fn calculate(total: f64) -> Self {
        // Redondeo a 2 decimales para precisión financiera
        let round = |val: f64| (val * 100.0).round() / 100.0;

        let collaborator_gross = round(total * 0.75);
        let platform_fee = round(total * 0.15);
        let owner_share = round(total * 0.05);
        let partner_share = round(total * 0.05);

        // Deducciones fiscales sobre el 75% del colaborador: 10.5% total
        let tax_isr = round(collaborator_gross * 0.010);  // 1% ISR
        let tax_iva = round(collaborator_gross * 0.080);  // 8% IVA
        let tax_imss = round(collaborator_gross * 0.015); // 1.5% IMSS
        let total_tax_withholding = round(tax_isr + tax_iva + tax_imss);

        let collaborator_net = round(collaborator_gross - total_tax_withholding);

        OkupoSplit {
            total,
            collaborator_gross,
            tax_isr,
            tax_iva,
            tax_imss,
            total_tax_withholding,
            collaborator_net,
            platform_fee,
            owner_share,
            partner_share,
        }
    }
}
