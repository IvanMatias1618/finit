// Importamos las estructuras de solicitud y respuesta de la capa de aplicación
use crate::application::api_structs::{AuthResponse, RegisterRequest};
// Importamos la función auxiliar para generar tokens JWT
use crate::application::auth::generate_jwt;
// Importamos los tipos de error y resultado del dominio
use crate::domain::errors::{AccountError, AccountResult};
// Importamos la entidad de usuario del dominio
use crate::domain::user::User;
// Importamos el repositorio de usuarios para persistencia
use crate::repository::user_repository::UserRepository;
// Trait de Axum para transformar tipos en respuestas HTTP
use axum::response::IntoResponse;
// Extractores de Axum para inyección de dependencias y deserialización JSON
use axum::{Extension, extract::Json};

// Macro de depuración de Axum para verificar las firmas de tipo del handler
#[axum::debug_handler]
// Handler asíncrono para procesar solicitudes de registro de nuevos usuarios
pub async fn register_handler(
    // Extractor para acceder a la instancia del repositorio de usuarios
    Extension(repository): Extension<UserRepository>,
    // Extractor para obtener el cuerpo de la petición deserializado como RegisterRequest
    Json(payload): Json<RegisterRequest>,
// Retorna un AccountResult conteniendo la respuesta HTTP con el AuthResponse en JSON
) -> AccountResult<impl IntoResponse> {
    // Verificamos si ya existe algún usuario registrado con el mismo correo electrónico
    let existing_user = repository
        // Consultamos en la base de datos por email
        .find_by_email(&payload.email)
        // Esperamos la resolución de la consulta asíncrona
        .await
        // Mapeamos cualquier error de base de datos a un error de infraestructura
        .map_err(|_| AccountError::NewAccountError("Error consultando la base de datos.".to_string()))?;

    // Si ya existe un usuario con este correo, rechazamos el registro con conflicto 409
    if existing_user.is_some() {
        // Retornamos error indicando que la cuenta ya existe
        return Err(AccountError::InvalidAccount(
            // Mensaje descriptivo indicando duplicidad de email
            "Ya existe una cuenta registrada con este correo electrónico.".to_string(),
        ));
    }

    // Instanciamos una nueva entidad User aplicando validación de email y hash de contraseña
    let new_user = User::new(payload.name, payload.password, payload.email)
        // Esperamos la creación y validación de la entidad
        .await?;

    // Persistimos el nuevo usuario en la base de datos a través del repositorio
    let created_user = repository
        // Ejecutamos la inserción en la tabla users
        .create(&new_user)
        // Esperamos que la inserción finalice
        .await
        // Mapeamos posibles errores de inserción en base de datos
        .map_err(|_| AccountError::NewAccountError("No se pudo guardar el usuario en la base de datos.".to_string()))?;

    // Convertimos el UUID generado del usuario a cadena de texto
    let id_str = created_user.id.to_string();
    // Generamos el token JWT firmado con el ID del nuevo usuario
    let token = generate_jwt(&id_str);

    // Retornamos código HTTP 201 Created con el token y datos del usuario creado
    Ok((
        // Código de estado HTTP 201 Created para creación de recursos
        axum::http::StatusCode::CREATED,
        // Payload JSON con el token de acceso, ID y rol asignado
        Json(AuthResponse {
            // Asignamos el ID del usuario en formato String
            user_id: id_str,
            // Asignamos el token JWT
            token,
            // Asignamos el rol asignado por defecto (Client)
            rol: created_user.rol,
        }),
    ))
}
