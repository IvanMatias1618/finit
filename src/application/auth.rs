use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::Rol;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::env;
use std::sync::Once;
use uuid::Uuid;

const DEV_FALLBACK_JWT_SECRET: &str = "dev-only-insecure-jwt-secret-change-me";
const MIN_PROD_JWT_SECRET_LEN: usize = 32;
const DEFAULT_JWT_TTL_MINUTES: i64 = 30;
static WARN_DEV_SECRET_ONCE: Once = Once::new();

pub fn is_production() -> bool {
    matches!(
        env::var("APP_ENV").ok().as_deref(),
        Some("production") | Some("prod")
    )
}

/// Valida y obtiene el secreto JWT desde el entorno.
/// En producción (`APP_ENV=production`) exige que exista y tenga al menos 32 caracteres.
pub fn get_jwt_secret() -> AccountResult<String> {
    match env::var("JWT_SECRET") {
        Ok(secret) if !secret.trim().is_empty() => {
            if is_production() && secret.trim().len() < MIN_PROD_JWT_SECRET_LEN {
                return Err(AccountError::InternalError(
                    "JWT_SECRET debe tener al menos 32 caracteres en producción.".to_string(),
                ));
            }
            Ok(secret)
        }
        _ => {
            if is_production() {
                Err(AccountError::InternalError(
                    "JWT_SECRET es obligatorio cuando APP_ENV=production.".to_string(),
                ))
            } else {
                WARN_DEV_SECRET_ONCE.call_once(|| {
                    eprintln!(
                        "⚠️  [WARN] JWT_SECRET no está definido; usando clave insegura solo para desarrollo."
                    );
                });
                Ok(DEV_FALLBACK_JWT_SECRET.to_string())
            }
        }
    }
}

/// Verifica la configuración de JWT al iniciar el servidor para fallar rápido en producción.
pub fn validate_jwt_config_on_startup() -> AccountResult<()> {
    let _ = get_jwt_secret()?;
    Ok(())
}

fn get_jwt_ttl_minutes() -> i64 {
    env::var("JWT_TTL_MINUTES")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|&v| (5..=24 * 60).contains(&v))
        .unwrap_or(DEFAULT_JWT_TTL_MINUTES)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub rol: Rol,
    #[serde(default)]
    pub token_version: i32,
    pub exp: usize,
}

pub fn generate_jwt_with_version(
    user_id: &str,
    rol: Rol,
    token_version: i32,
) -> AccountResult<String> {
    let ttl_minutes = get_jwt_ttl_minutes();
    let exp = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::minutes(ttl_minutes))
        .ok_or_else(|| AccountError::InternalError("Error calculando expiración del token.".to_string()))?
        .timestamp() as usize;

    let claims = Claims {
        sub: user_id.to_string(),
        rol,
        token_version,
        exp,
    };
    let secret = get_jwt_secret()?;
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AccountError::InternalError(format!("Error firmando token JWT: {}", e)))
}

pub fn generate_jwt(user_id: &str, rol: Rol) -> AccountResult<String> {
    generate_jwt_with_version(user_id, rol, 0)
}

pub fn verify_jwt(token: &str) -> AccountResult<Claims> {
    let secret = get_jwt_secret()?;
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| AccountError::Unauthorized(format!("Token JWT inválido o expirado: {}", e)))?;
    Ok(token_data.claims)
}

/// Genera un par (token en claro de 256 bits en hex, hash SHA-256 en hex) para recuperación de contraseña.
pub fn generate_reset_token() -> (String, String) {
    let raw = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let hash = hash_reset_token(&raw);
    (raw, hash)
}

/// Calcula el hash SHA-256 en hexadecimal de un token de recuperación.
pub fn hash_reset_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Extractor de Axum para autenticar rutas protegidas mediante Bearer Token JWT
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub rol: Rol,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AccountError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| {
                AccountError::Unauthorized("Cabecera Authorization no proporcionada.".to_string())
            })?;

        let token = if let Some(stripped) = auth_header.strip_prefix("Bearer ") {
            stripped.trim()
        } else {
            return Err(AccountError::Unauthorized(
                "Formato de token inválido. Se espera 'Bearer <token>'.".to_string(),
            ));
        };

        let claims = verify_jwt(token)?;

        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| {
            AccountError::Unauthorized("Identificador de usuario inválido en el token.".to_string())
        })?;

        // Valida revocación server-side (token_version) contra BD cuando UserRepository está montado
        if let Some(user_repo) = parts.extensions.get::<crate::repository::user_repository::UserRepository>() {
            let db_user = user_repo
                .find_by_id(user_id)
                .await
                .map_err(|_| AccountError::InternalError("Error validando sesión.".to_string()))?
                .ok_or_else(|| AccountError::Unauthorized("La sesión ya no es válida.".to_string()))?;

            if db_user.token_version != claims.token_version {
                return Err(AccountError::Unauthorized(
                    "Tu sesión fue revocada. Inicia sesión nuevamente.".to_string(),
                ));
            }
        }

        Ok(AuthUser {
            user_id,
            rol: claims.rol,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jwt_roundtrip_preserves_role() {
        let user_id = Uuid::new_v4().to_string();
        let token = generate_jwt_with_version(&user_id, Rol::Client, 3).expect("Debe generar JWT");
        let claims = verify_jwt(&token).expect("Debe verificar JWT");

        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.rol, Rol::Client);
        assert_eq!(claims.token_version, 3);
        assert!(claims.exp > chrono::Utc::now().timestamp() as usize);
    }

    #[test]
    fn test_verify_jwt_rejects_tampered_token() {
        let user_id = Uuid::new_v4().to_string();
        let token = generate_jwt(&user_id, Rol::Client).expect("Debe generar JWT");
        let tampered = format!("{}x", token);
        assert!(verify_jwt(&tampered).is_err());
    }

    #[test]
    fn test_reset_token_hash_is_deterministic_and_64_hex() {
        let (raw, hash) = generate_reset_token();
        assert_eq!(raw.len(), 64);
        assert_eq!(hash.len(), 64);
        assert_ne!(raw, hash);
        assert_eq!(hash_reset_token(&raw), hash);
    }
}
