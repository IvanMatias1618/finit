use crate::domain::errors::{AccountError, AccountResult};
use bcrypt::{hash, verify};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

pub const CURRENT_TERMS_VERSION: &str = "2026-12-v2";
pub const MIN_PASSWORD_LENGTH: usize = 8;
pub const MAX_PASSWORD_LENGTH: usize = 128;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
#[ts(export)]
pub enum Rol {
    Client,
    Collaborator,
    Admin,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq, Default)]
#[ts(export)]
pub struct ClientPreferences {
    #[serde(default)]
    pub prefers_invoice: bool,
    #[serde(default)]
    pub has_pets: bool,
    #[serde(default)]
    pub preferred_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub rol: Rol,
    pub hash: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
    pub terms_accepted_at: Option<DateTime<Utc>>,
    pub terms_version: Option<String>,
    pub phone: Option<String>,
    pub avatar_path: Option<String>,
    pub avatar_updated_at: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub token_version: i32,
    #[sqlx(default)]
    pub preferences_json: sqlx::types::Json<ClientPreferences>,
    #[sqlx(default)]
    pub failed_login_attempts: i32,
    #[sqlx(default)]
    pub locked_until: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub email_verified_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct UserProfile {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub rol: Rol,
    pub created_at: DateTime<Utc>,
    pub terms_accepted_at: Option<DateTime<Utc>>,
    pub terms_version: Option<String>,
    pub phone: Option<String>,
    pub avatar_url: Option<String>,
    pub preferences: ClientPreferences,
    pub client_rating_avg: Option<f64>,
    #[ts(type = "number")]
    pub client_rating_count: i64,
    pub email_verified_at: Option<DateTime<Utc>>,
}

impl From<User> for UserProfile {
    fn from(u: User) -> Self {
        let avatar_url = u.avatar_path.as_ref().map(|_| {
            let v = u
                .avatar_updated_at
                .map(|dt| dt.timestamp())
                .unwrap_or_else(|| u.created_at.timestamp());
            format!("/api/users/{}/avatar?v={}", u.id, v)
        });
        Self {
            id: u.id,
            name: u.name,
            email: u.email,
            rol: u.rol,
            created_at: u.created_at,
            terms_accepted_at: u.terms_accepted_at,
            terms_version: u.terms_version,
            phone: u.phone,
            avatar_url,
            preferences: u.preferences_json.0,
            client_rating_avg: None,
            client_rating_count: 0,
            email_verified_at: u.email_verified_at,
        }
    }
}

impl User {
    /// Crea un nuevo usuario con rol `Client` por defecto.
    /// Nota: los administradores solo se crean vía okupoadmin o bootstrap inicial;
    /// los colaboradores obtienen el rol tras completar verificación.
    pub async fn new(name: String, pass: String, email: String) -> AccountResult<User> {
        let clean_name = Self::validate_name(&name)?;
        let clean_email = Self::normalize_email(&email);
        Self::validate_email(&clean_email)?;
        Self::validate_password(&pass)?;

        let hash = Self::hash_password_async(pass).await?;
        let id = Self::create_id();
        let created_at = Self::get_date();

        Ok(User {
            id,
            name: clean_name,
            rol: Rol::Client,
            hash,
            email: clean_email,
            created_at,
            terms_accepted_at: None,
            terms_version: None,
            phone: None,
            avatar_path: None,
            avatar_updated_at: None,
            token_version: 0,
            preferences_json: sqlx::types::Json(ClientPreferences::default()),
            failed_login_attempts: 0,
            locked_until: None,
            email_verified_at: None,
        })
    }

    /// Crea un nuevo usuario cliente registrando la aceptación de documentos legales.
    pub async fn new_with_terms(
        name: String,
        pass: String,
        email: String,
        terms_version: &str,
    ) -> AccountResult<User> {
        let mut user = Self::new(name, pass, email).await?;
        user.terms_accepted_at = Some(Utc::now());
        user.terms_version = Some(terms_version.to_string());
        Ok(user)
    }

    pub fn normalize_email(email: &str) -> String {
        email.trim().to_lowercase()
    }

    /// Calcula los minutos de bloqueo temporal progresivo según intentos fallidos consecutivos.
    pub fn lockout_minutes_for_attempts(attempts: i32) -> Option<i64> {
        if attempts >= 10 {
            Some(30)
        } else if attempts >= 8 {
            Some(15)
        } else if attempts >= 5 {
            Some(5)
        } else {
            None
        }
    }

    pub fn validate_name(name: &str) -> AccountResult<String> {
        let trimmed = name.trim();
        let char_count = trimmed.chars().count();
        if char_count < 2 || char_count > 120 {
            return Err(AccountError::BadRequest(
                "El nombre completo debe tener entre 2 y 120 caracteres.".to_string(),
            ));
        }
        Ok(trimmed.to_string())
    }

    pub fn validate_password(pass: &str) -> AccountResult<()> {
        let char_count = pass.chars().count();
        if char_count < MIN_PASSWORD_LENGTH {
            return Err(AccountError::InvalidPassword(format!(
                "La contraseña debe tener al menos {} caracteres.",
                MIN_PASSWORD_LENGTH
            )));
        }
        if char_count > MAX_PASSWORD_LENGTH {
            return Err(AccountError::InvalidPassword(format!(
                "La contraseña no puede superar los {} caracteres.",
                MAX_PASSWORD_LENGTH
            )));
        }
        Ok(())
    }

    pub fn get_hash(pass: String) -> AccountResult<String> {
        hash(pass, 10).map_err(AccountError::HashError)
    }

    /// Ejecuta el hashing de bcrypt en un hilo bloqueante para no frenar el runtime de Tokio.
    pub async fn hash_password_async(pass: String) -> AccountResult<String> {
        tokio::task::spawn_blocking(move || Self::get_hash(pass))
            .await
            .map_err(|e| AccountError::InternalError(format!("Error en tarea de hashing: {}", e)))?
    }

    fn get_date() -> DateTime<Utc> {
        Utc::now()
    }

    fn create_id() -> Uuid {
        Uuid::new_v4()
    }

    pub fn validate_email(email: &str) -> AccountResult<bool> {
        if email.is_empty() || email.len() > 254 {
            return Err(AccountError::InvalidEmail(
                "El correo electrónico tiene una longitud inválida.".to_string(),
            ));
        }

        let parts: Vec<&str> = email.split('@').collect();
        if parts.len() != 2 {
            return Err(AccountError::InvalidEmail(
                "El correo electrónico debe contener un único símbolo '@'.".to_string(),
            ));
        }

        let local = parts[0];
        let domain = parts[1];

        if local.is_empty() || local.len() > 64 {
            return Err(AccountError::InvalidEmail(
                "La parte local del correo debe contener entre 1 y 64 caracteres.".to_string(),
            ));
        }

        if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
            return Err(AccountError::InvalidEmail(
                "La parte local no puede comenzar, terminar o contener puntos consecutivos.".to_string(),
            ));
        }

        let is_valid_local = local.chars().all(|c| {
            c.is_alphanumeric() || c == '.' || c == '_' || c == '-' || c == '+' || c == '%'
        });
        if !is_valid_local {
            return Err(AccountError::InvalidEmail(
                "La parte local contiene caracteres no permitidos.".to_string(),
            ));
        }

        if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
            return Err(AccountError::InvalidEmail(
                "El dominio del correo debe contener al menos un punto separador y una extensión.".to_string(),
            ));
        }

        if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
            return Err(AccountError::InvalidEmail(
                "El dominio no puede iniciar, terminar o contener puntos consecutivos.".to_string(),
            ));
        }

        let domain_labels: Vec<&str> = domain.split('.').collect();
        for label in &domain_labels {
            if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
                return Err(AccountError::InvalidEmail(
                    "Las etiquetas del dominio deben tener entre 1 y 63 caracteres y no iniciar con guion.".to_string(),
                ));
            }
            if !label.chars().all(|c| c.is_alphanumeric() || c == '-') {
                return Err(AccountError::InvalidEmail(
                    "El dominio contiene caracteres no válidos.".to_string(),
                ));
            }
        }

        let tld = domain_labels.last().unwrap_or(&"");
        if tld.len() < 2 || !tld.chars().all(|c| c.is_alphabetic()) {
            return Err(AccountError::InvalidEmail(
                "La extensión del dominio (TLD) debe contener al menos 2 letras.".to_string(),
            ));
        }

        Ok(true)
    }

    pub fn verify_pass(&self, pass: &str) -> AccountResult<bool> {
        match verify(pass, &self.hash) {
            Ok(true) => Ok(true),
            Ok(false) => Err(AccountError::MissmatchedPassword),
            Err(err) => Err(AccountError::HashError(err)),
        }
    }

    /// Verifica la contraseña usando `spawn_blocking` para no bloquear el executor de Tokio.
    pub async fn verify_pass_async(&self, pass: String) -> AccountResult<bool> {
        let hash = self.hash.clone();
        tokio::task::spawn_blocking(move || match verify(pass, &hash) {
            Ok(true) => Ok(true),
            Ok(false) => Err(AccountError::MissmatchedPassword),
            Err(err) => Err(AccountError::HashError(err)),
        })
        .await
        .map_err(|e| AccountError::InternalError(format!("Error en verificación de contraseña: {}", e)))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_email() {
        assert_eq!(User::normalize_email("  UsEr@OkUpO.MX "), "user@okupo.mx");
    }

    #[test]
    fn test_validate_password_policy() {
        assert!(User::validate_password("1234567").is_err());
        assert!(User::validate_password("").is_err());
        assert!(User::validate_password("segura123").is_ok());
        assert!(User::validate_password(&"a".repeat(129)).is_err());
    }

    #[test]
    fn test_validate_name() {
        assert!(User::validate_name(" ").is_err());
        assert!(User::validate_name("A").is_err());
        assert_eq!(User::validate_name("  Juan Pérez  ").unwrap(), "Juan Pérez");
    }

    #[tokio::test]
    async fn test_new_user_always_client_and_verifies_async() {
        let user = User::new_with_terms(
            "  Ana López ".to_string(),
            "ClaveSegura123".to_string(),
            "  ANA@Okupo.MX ".to_string(),
            CURRENT_TERMS_VERSION,
        )
        .await
        .expect("Debe crear usuario");

        assert_eq!(user.rol, Rol::Client);
        assert_eq!(user.name, "Ana López");
        assert_eq!(user.email, "ana@okupo.mx");
        assert!(user.terms_accepted_at.is_some());
        assert_eq!(user.terms_version.as_deref(), Some(CURRENT_TERMS_VERSION));
        assert!(user.verify_pass_async("ClaveSegura123".to_string()).await.is_ok());
        assert!(user.verify_pass_async("OtraClave".to_string()).await.is_err());
    }

    #[test]
    fn test_lockout_minutes_for_attempts() {
        assert_eq!(User::lockout_minutes_for_attempts(0), None);
        assert_eq!(User::lockout_minutes_for_attempts(4), None);
        assert_eq!(User::lockout_minutes_for_attempts(5), Some(5));
        assert_eq!(User::lockout_minutes_for_attempts(7), Some(5));
        assert_eq!(User::lockout_minutes_for_attempts(8), Some(15));
        assert_eq!(User::lockout_minutes_for_attempts(10), Some(30));
    }
}
