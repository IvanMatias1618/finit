use crate::domain::pricing::OkupoSplit;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PaymentStatus {
    Pending,
    Authorized,
    Paid,
    Failed,
    Refunded,
}

impl PaymentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Authorized => "authorized",
            Self::Paid => "paid",
            Self::Failed => "failed",
            Self::Refunded => "refunded",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "authorized" => Some(Self::Authorized),
            "paid" => Some(Self::Paid),
            "failed" => Some(Self::Failed),
            "refunded" => Some(Self::Refunded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InvoiceStatus {
    Requested,
    Issued,
    Rejected,
}

impl InvoiceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Issued => "issued",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "requested" => Some(Self::Requested),
            "issued" => Some(Self::Issued),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PaymentRecord {
    pub id: Uuid,
    pub request_id: Uuid,
    pub client_id: Uuid,
    pub amount: f64,
    pub currency: String,
    pub provider: String,
    pub provider_ref: Option<String>,
    pub status: PaymentStatus,
    pub split: OkupoSplit,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreatePaymentIntentResponse {
    pub payment: PaymentRecord,
    pub sandbox_mode: bool,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InvoiceRecord {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub user_id: Uuid,
    pub rfc: String,
    pub razon_social: String,
    pub regimen_fiscal: String,
    pub uso_cfdi: String,
    pub codigo_postal: String,
    pub email: String,
    pub status: InvoiceStatus,
    pub pdf_url: Option<String>,
    pub xml_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateInvoiceRequestPayload {
    pub payment_id: Uuid,
    pub rfc: String,
    pub razon_social: String,
    pub regimen_fiscal: String,
    pub uso_cfdi: String,
    pub codigo_postal: String,
    pub email: String,
}

pub fn validate_invoice_payload(
    payload: &CreateInvoiceRequestPayload,
) -> Result<(String, String, String, String, String, String), String> {
    let rfc = payload.rfc.trim().to_uppercase();
    if !(rfc.len() == 12 || rfc.len() == 13) || !rfc.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("El RFC debe tener 12 o 13 caracteres alfanuméricos.".to_string());
    }
    let razon = payload.razon_social.trim().to_string();
    if razon.len() < 3 {
        return Err("La razón social es obligatoria.".to_string());
    }
    let regimen = payload.regimen_fiscal.trim().to_string();
    if regimen.len() != 3 || !regimen.chars().all(|c| c.is_ascii_digit()) {
        return Err("El régimen fiscal debe ser una clave SAT de 3 dígitos (ej: 601, 612, 626).".to_string());
    }
    let uso = payload.uso_cfdi.trim().to_uppercase();
    if uso.len() < 3 || uso.len() > 5 {
        return Err("El uso de CFDI no es válido (ej: G03, S01).".to_string());
    }
    let cp = payload.codigo_postal.trim().to_string();
    if cp.len() != 5 || !cp.chars().all(|c| c.is_ascii_digit()) {
        return Err("El código postal fiscal debe tener 5 dígitos.".to_string());
    }
    let email = payload.email.trim().to_lowercase();
    if !email.contains('@') || !email.contains('.') {
        return Err("El correo para envío de factura no es válido.".to_string());
    }
    Ok((rfc, razon, regimen, uso, cp, email))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_invoice_payload() {
        let ok = CreateInvoiceRequestPayload {
            payment_id: Uuid::new_v4(),
            rfc: "xaXX010101000".to_string(),
            razon_social: "Público en General".to_string(),
            regimen_fiscal: "616".to_string(),
            uso_cfdi: "s01".to_string(),
            codigo_postal: "06600".to_string(),
            email: "CLIENTE@OK.MX".to_string(),
        };
        let (rfc, _, _, uso, _, email) = validate_invoice_payload(&ok).unwrap();
        assert_eq!(rfc, "XAXX010101000");
        assert_eq!(uso, "S01");
        assert_eq!(email, "cliente@ok.mx");

        let bad_rfc = CreateInvoiceRequestPayload {
            rfc: "123".to_string(),
            ..ok.clone()
        };
        assert!(validate_invoice_payload(&bad_rfc).is_err());

        let bad_cp = CreateInvoiceRequestPayload {
            codigo_postal: "123".to_string(),
            ..ok
        };
        assert!(validate_invoice_payload(&bad_cp).is_err());
    }
}
