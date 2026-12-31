// Importación del tipo de error de bcrypt para conversiones de error
use bcrypt::BcryptError;
// Macro derive de thiserror para implementar std::error::Error fácilmente
use thiserror::Error;

// CORREGIDO: Corregido error ortográfico de AccountRessult a AccountResult
pub type AccountResult<T> = Result<T, AccountError>;

// Alias por compatibilidad
pub type AccountRessult<T> = AccountResult<T>;
pub type InfraestructureResult<T> = Result<T, InfraestructureError>;

#[derive(Error, Debug)]
pub enum AccountError {
    #[error("Error hashing")]
    HashError(#[from] BcryptError),

    #[error("User not found")]
    NotFound,

    #[error("Invalid Email: {0}")]
    InvalidEmail(String),

    #[error("Invalid Password: {0}")]
    InvalidPassword(String),

    #[error("Account Already Exists: {0}")]
    InvalidAccount(String),

    #[error("Account not created: {0}")]
    NewAccountError(String),

    #[error("Login Error: {0}")]
    LoginError(String),

    #[error("Missmatched Password")]
    MissmatchedPassword,

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Too many requests: {0}")]
    TooManyRequests(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Collaborator error: {0}")]
    CollaboratorError(String),

    #[error("Business error: {0}")]
    BusinessError(String),

    #[error("Document error: {0}")]
    DocumentError(String),

    #[error("Internal server error: {0}")]
    InternalError(String),
}

// Estructura serializable y exportable a TypeScript para responder errores en formato JSON
#[derive(serde::Serialize, ts_rs::TS)]
// Atributo para exportar automáticamente los tipos a archivos .ts
#[ts(export)]
// Definición del struct público de respuesta de error
pub struct ErrorResponse {
    // Mensaje descriptivo del error en texto
    pub error: String,
}

// Implementación del trait IntoResponse de Axum para transformar AccountError en respuestas HTTP
impl axum::response::IntoResponse for AccountError {
    // Método que convierte el error en una respuesta HTTP completa
    fn into_response(self) -> axum::response::Response {
        // Seleccionamos el código de estado HTTP según el tipo de error
        let status = match &self {
            // Error en hashing o interno: 500 Internal Server Error
            AccountError::HashError(_) | AccountError::InternalError(_) => {
                axum::http::StatusCode::INTERNAL_SERVER_ERROR
            }
            // Usuario o recurso no encontrado: 404 Not Found
            AccountError::NotFound => axum::http::StatusCode::NOT_FOUND,
            // Errores de validación o entrada incorrecta: 400 Bad Request
            AccountError::InvalidEmail(_)
            | AccountError::InvalidPassword(_)
            | AccountError::NewAccountError(_)
            | AccountError::BadRequest(_)
            | AccountError::CollaboratorError(_)
            | AccountError::BusinessError(_)
            | AccountError::DocumentError(_) => axum::http::StatusCode::BAD_REQUEST,
            // Cuenta ya registrada o conflicto: 409 Conflict
            AccountError::InvalidAccount(_) => axum::http::StatusCode::CONFLICT,
            // Fallo de autenticación: 401 Unauthorized
            AccountError::LoginError(_)
            | AccountError::MissmatchedPassword
            | AccountError::Unauthorized(_) => axum::http::StatusCode::UNAUTHORIZED,
            // Permisos denegados: 403 Forbidden
            AccountError::Forbidden(_) => axum::http::StatusCode::FORBIDDEN,
            // Límite de tasa o bloqueo temporal: 429 Too Many Requests
            AccountError::TooManyRequests(_) => axum::http::StatusCode::TOO_MANY_REQUESTS,
        };
        // Construimos el cuerpo de la respuesta con el JSON de error
        let body = axum::Json(ErrorResponse {
            // Obtenemos el mensaje de error formateado como String
            error: self.to_string(),
        });
        // Retornamos la tupla (status, body) convertida a Response
        (status, body).into_response()
    }
}

#[derive(Error, Debug)]
//#[ts(export)]
pub enum InfraestructureError {
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
}

#[derive(Error, Debug)]
pub enum DependencieError {
    #[error("Error hashing")]
    HashError(#[from] BcryptError),
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
}
