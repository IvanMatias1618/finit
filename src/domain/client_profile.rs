use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::ClientPreferences;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

pub const MAX_AVATAR_SIZE_BYTES: usize = 5 * 1024 * 1024; // 5 MB

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateProfilePayload {
    pub name: Option<String>,
    pub phone: Option<String>,
    pub preferences: Option<ClientPreferences>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct SavedAddress {
    pub id: Uuid,
    pub user_id: Uuid,
    pub label: String,
    pub address_line: String,
    pub reference: Option<String>,
    pub postal_code: Option<String>,
    pub coordinates: Option<String>,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertAddressPayload {
    pub label: String,
    pub address_line: String,
    pub reference: Option<String>,
    pub postal_code: Option<String>,
    pub coordinates: Option<String>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct FavoriteCollaboratorSummary {
    pub collaborator_id: Uuid,
    pub user_id: Uuid,
    pub display_name: String,
    pub business_name: Option<String>,
    pub category: Option<String>,
    pub average_rating: f64,
    pub total_reviews: i64,
    pub created_at: DateTime<Utc>,
}

pub fn normalize_optional_phone(raw: Option<String>) -> AccountResult<Option<String>> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 30 {
        return Err(AccountError::BadRequest(
            "El teléfono es demasiado largo.".to_string(),
        ));
    }
    let digit_count = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
    let valid_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')'));
    if !valid_chars || !(7..=15).contains(&digit_count) {
        return Err(AccountError::BadRequest(
            "Ingresa un número telefónico válido (7 a 15 dígitos).".to_string(),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

pub struct CleanAddressInput {
    pub label: String,
    pub address_line: String,
    pub reference: Option<String>,
    pub postal_code: Option<String>,
    pub coordinates: Option<String>,
    pub is_default: Option<bool>,
}

pub fn validate_address_payload(payload: &UpsertAddressPayload) -> AccountResult<CleanAddressInput> {
    let label = payload.label.trim();
    if label.chars().count() < 2 {
        return Err(AccountError::BadRequest(
            "La etiqueta debe tener al menos 2 caracteres (ej. Casa, Oficina).".to_string(),
        ));
    }
    let address_line = payload.address_line.trim();
    if address_line.chars().count() < 6 {
        return Err(AccountError::BadRequest(
            "La dirección debe tener al menos 6 caracteres.".to_string(),
        ));
    }

    let reference = payload
        .reference
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(255).collect());

    let postal_code = match payload.postal_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(cp) => {
            if cp.len() < 4 || cp.len() > 10 || !cp.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(AccountError::BadRequest(
                    "Código postal inválido.".to_string(),
                ));
            }
            Some(cp.to_string())
        }
        None => None,
    };

    let coordinates = payload
        .coordinates
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(100).collect());

    Ok(CleanAddressInput {
        label: label.chars().take(80).collect(),
        address_line: address_line.chars().take(255).collect(),
        reference,
        postal_code,
        coordinates,
        is_default: payload.is_default,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phone_validation() {
        assert_eq!(normalize_optional_phone(None).unwrap(), None);
        assert_eq!(normalize_optional_phone(Some("   ".into())).unwrap(), None);
        assert_eq!(
            normalize_optional_phone(Some("+52 55 1234-5678".into())).unwrap(),
            Some("+52 55 1234-5678".into())
        );
        assert!(normalize_optional_phone(Some("123".into())).is_err());
        assert!(normalize_optional_phone(Some("55abc12345".into())).is_err());
    }

    #[test]
    fn test_address_validation() {
        let valid = UpsertAddressPayload {
            label: "Casa".into(),
            address_line: "Av. Reforma 250, Juárez, CDMX".into(),
            reference: Some("Portón negro".into()),
            postal_code: Some("06600".into()),
            coordinates: None,
            is_default: Some(true),
        };
        let clean = validate_address_payload(&valid).unwrap();
        assert_eq!(clean.label, "Casa");
        assert_eq!(clean.postal_code.as_deref(), Some("06600"));

        let short = UpsertAddressPayload {
            label: "A".into(),
            address_line: "Av. Reforma 250".into(),
            reference: None,
            postal_code: None,
            coordinates: None,
            is_default: None,
        };
        assert!(validate_address_payload(&short).is_err());
    }
}
