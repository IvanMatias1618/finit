// Importación de estructuras de petición y respuesta para la autenticación
use crate::application::api_structs::{AuthResponse, LoginRequest};
// Función para generar tokens JWT
use crate::application::auth::generate_jwt;
// Importación de tipos de error y resultado del dominio
use crate::domain::errors::{AccountError, AccountResult};
// Repositorio de usuarios para consultar la base de datos
use crate::repository::user_repository::UserRepository;
// Trait de Axum para convertir estructuras en respuestas HTTP
use axum::response::IntoResponse;
// Extractores de Axum para obtener el repositorio (Extension) y el payload JSON
use axum::{Extension, extract::Json};

// Macro de depuración de Axum para verificar que los tipos del handler cumplan los traits requeridos
#[axum::debug_handler]
// Función asíncrona handler para procesar solicitudes de inicio de sesión
pub async fn login_handler(
    // Extractor para acceder a la instancia inyectada de UserRepository
    Extension(repository): Extension<UserRepository>,
    // Extractor para deserializar el cuerpo de la petición en la estructura LoginRequest
    Json(user_info): Json<LoginRequest>,
// Retorna un AccountResult con un tipo que implementa IntoResponse (Json<AuthResponse>)
) -> AccountResult<impl IntoResponse> {
    // Buscamos en la base de datos si existe un usuario con el email proporcionado
    let user_opt = repository
        // Ejecución de la consulta asíncrona por email
        .find_by_email(&user_info.email)
        // Esperamos la finalización de la consulta asíncrona
        .await
        // Si la base de datos falla, transformamos el error de infraestructura a un AccountError::LoginError
        .map_err(|_| AccountError::LoginError("Database error.".to_string()))?;

    // Desempaquetamos el Option<User> obtenido de la base de datos
    let user = match user_opt {
        // Si el usuario existe, continuamos con su instancia
        Some(u) => u,
        // Si no existe ningún usuario registrado con ese email, retornamos error 401
        None => return Err(AccountError::LoginError("User not found.".to_string())),
    };

    // Verificamos si la contraseña provista coincide con el hash del usuario
    if user.verify_pass(&user_info.password)? {
        // Convertimos el identificador UUID del usuario a String
        let id = user.id.to_string();
        // Generamos el token JWT firmado con el ID del usuario
        let token = generate_jwt(&id);

        // Retornamos una respuesta HTTP exitosa con el payload de autenticación en formato JSON
        Ok(Json(AuthResponse {
            // Asignamos el ID del usuario como cadena
            user_id: id,
            // Asignamos el token JWT generado
            token,
            // Asignamos el rol del usuario autenticado
            rol: user.rol,
        }))
    // En caso de que no verifique la contraseña
    } else {
        // Retornamos un error de autenticación con mensaje descriptivo
        Err(AccountError::LoginError(
            // Mensaje que describe el fallo al verificar la cuenta
            "Something went wrong trying to verify the account".to_string(),
        ))
    }
}
