// Importamos errores y tipos de resultado del dominio
use crate::domain::errors::{AccountError, AccountResult};
// Importación de funciones para hashing y verificación de contraseñas con bcrypt
use bcrypt::{hash, verify};
// Tipos de fecha y hora UTC para registrar marcas temporales
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

// CORREGIDO: Se hizo público (pub enum Rol) para que pueda ser utilizado desde otros módulos
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
#[ts(export)]
pub enum Rol {
    Client,
    Collaborator,
    Admin,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub rol: Rol,
    pub hash: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct UserProfile {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub rol: Rol,
    pub created_at: DateTime<Utc>,
}

impl From<User> for UserProfile {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            name: u.name,
            email: u.email,
            rol: u.rol,
            created_at: u.created_at,
        }
    }
}

impl User {
    // Constructor asíncrono para crear una entidad User validando sus datos de entrada
    pub async fn new(name: String, pass: String, email: String) -> AccountResult<User> {
        // Validamos la sintaxis del correo electrónico recibido
        Self::validate_email(&email)?;

        // Generamos el hash bcrypt seguro de la contraseña recibida
        let hash = Self::get_hash(pass)?;
        // Generamos un identificador único UUID v4
        let id = Self::create_id();
        // Obtenemos la fecha y hora de creación en UTC
        let created_at = Self::get_date();

        // Construimos y retornamos la entidad User con sus propiedades iniciales
        Ok(User {
            // Asignamos el ID único del usuario
            id,
            // Asignamos el nombre del usuario
            name,
            // Asignamos el rol Client por defecto
            rol: Rol::Client,
            // Asignamos el hash de la contraseña
            hash,
            // Asignamos el correo validado
            email,
            // Asignamos la fecha de creación
            created_at,
        })
    }

    pub fn get_hash(pass: String) -> AccountResult<String> {
        match hash(pass, 10) {
            Ok(hash) => Ok(hash),
            Err(err) => Err(AccountError::HashError(err)),
        }
    }

    fn get_date() -> DateTime<Utc> {
        Utc::now()
    }

    fn create_id() -> Uuid {
        Uuid::new_v4()
    }

    // Función pública para validar la sintaxis y estructura de un correo electrónico
    pub fn validate_email(email: &str) -> AccountResult<bool> {
        // Verificamos que el email no esté vacío y no supere el límite de 254 caracteres (RFC 5321)
        if email.is_empty() || email.len() > 254 {
            // Retornamos error indicando longitud no válida
            return Err(AccountError::InvalidEmail(
                // Mensaje de error para longitud fuera de rango
                "El correo electrónico tiene una longitud inválida.".to_string(),
            ));
        }

        // Dividimos la cadena por el carácter '@'
        let parts: Vec<&str> = email.split('@').collect();
        // Verificamos que contenga exactamente un carácter '@' (resultando en 2 segmentos)
        if parts.len() != 2 {
            // Retornamos error si faltan o sobran símbolos '@'
            return Err(AccountError::InvalidEmail(
                // Mensaje indicando la obligatoriedad de un único '@'
                "El correo electrónico debe contener un único símbolo '@'.".to_string(),
            ));
        }

        // Asignamos la parte local (nombre de usuario)
        let local = parts[0];
        // Asignamos la parte del dominio
        let domain = parts[1];

        // Validamos que la parte local tenga entre 1 y 64 caracteres
        if local.is_empty() || local.len() > 64 {
            // Retornamos error si la parte local no cumple con la longitud permitida
            return Err(AccountError::InvalidEmail(
                // Mensaje descriptivo del error en la parte local
                "La parte local del correo debe contener entre 1 y 64 caracteres.".to_string(),
            ));
        }

        // La parte local no debe comenzar, terminar con punto ni tener puntos consecutivos
        if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
            // Retornamos error si hay puntos en posiciones incorrectas
            return Err(AccountError::InvalidEmail(
                // Mensaje describiendo el error de formato con puntos en la parte local
                "La parte local no puede comenzar, terminar o contener puntos consecutivos.".to_string(),
            ));
        }

        // Verificamos que todos los caracteres de la parte local sean válidos
        let is_valid_local = local.chars().all(|c| {
            // Permitimos caracteres alfanuméricos y signos permitidos en correos
            c.is_alphanumeric() || c == '.' || c == '_' || c == '-' || c == '+' || c == '%'
        });
        // Si contiene caracteres extraños no permitidos, rechazamos
        if !is_valid_local {
            // Retornamos error de caracteres no permitidos
            return Err(AccountError::InvalidEmail(
                // Mensaje descriptivo
                "La parte local contiene caracteres no permitidos.".to_string(),
            ));
        }

        // Validamos que el dominio tenga entre 1 y 253 caracteres y contenga al menos un punto
        if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
            // Retornamos error si el dominio no es válido
            return Err(AccountError::InvalidEmail(
                // Mensaje indicando dominio incompleto
                "El dominio del correo debe contener al menos un punto separador y una extensión.".to_string(),
            ));
        }

        // El dominio no debe comenzar, terminar con punto ni tener puntos consecutivos
        if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
            // Retornamos error si hay puntos mal ubicados en el dominio
            return Err(AccountError::InvalidEmail(
                // Mensaje descriptivo del fallo en el dominio
                "El dominio no puede iniciar, terminar o contener puntos consecutivos.".to_string(),
            ));
        }

        // Separamos el dominio en sus etiquetas o subcomponentes
        let domain_labels: Vec<&str> = domain.split('.').collect();
        // Validamos individualmente cada etiqueta del dominio
        for label in &domain_labels {
            // Cada etiqueta debe tener entre 1 y 63 caracteres y no iniciar ni terminar con '-'
            if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
                // Retornamos error de etiqueta inválida
                return Err(AccountError::InvalidEmail(
                    // Mensaje descriptivo de etiqueta inválida
                    "Las etiquetas del dominio deben tener entre 1 y 63 caracteres y no iniciar con guion.".to_string(),
                ));
            }
            // Verificamos que la etiqueta solo contenga letras, números o guiones
            if !label.chars().all(|c| c.is_alphanumeric() || c == '-') {
                // Retornamos error de caracteres prohibidos en el dominio
                return Err(AccountError::InvalidEmail(
                    // Mensaje descriptivo
                    "El dominio contiene caracteres no válidos.".to_string(),
                ));
            }
        }

        // Obtenemos la última etiqueta que corresponde al TLD (.com, .org, .es, etc.)
        let tld = domain_labels.last().unwrap_or(&"");
        // El TLD debe tener al menos 2 caracteres y ser únicamente alfabético
        if tld.len() < 2 || !tld.chars().all(|c| c.is_alphabetic()) {
            // Retornamos error si la extensión TLD no es válida
            return Err(AccountError::InvalidEmail(
                // Mensaje para extensión TLD inválida
                "La extensión del dominio (TLD) debe contener al menos 2 letras.".to_string(),
            ));
        }

        // Si superó todas las validaciones sintácticas, confirmamos que es válido
        Ok(true)
    }

    // Función pública para comprobar si una contraseña coincide con el hash del usuario
    pub fn verify_pass(&self, pass: &str) -> AccountResult<bool> {
        // Comparamos la contraseña en texto plano contra el hash del usuario usando bcrypt::verify
        match verify(pass, &self.hash) {
            // Si las contraseñas coinciden, retornamos Ok(true)
            Ok(true) => Ok(true),
            // Si la contraseña es incorrecta, retornamos error de contraseña no coincidente
            Ok(false) => Err(AccountError::MissmatchedPassword),
            // Si ocurre un error al decodificar o procesar el hash, retornamos HashError
            Err(err) => Err(AccountError::HashError(err)),
        }
    }
}
