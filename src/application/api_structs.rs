use crate::domain::user::Rol;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

// PAYLOADS

// Estructura de petición para el inicio de sesión
#[derive(Serialize, Deserialize, TS)]
// Exportamos automáticamente a TypeScript
#[ts(export)]
// Definición del payload recibido en POST /login
pub struct LoginRequest {
    // Correo del usuario que intenta ingresar
    pub email: String,
    // Contraseña en texto plano para verificar
    pub password: String,
}

// Estructura de petición para el registro de un nuevo usuario
#[derive(Serialize, Deserialize, TS)]
// Exportamos automáticamente a TypeScript
#[ts(export)]
// Definición del payload recibido en POST /register
pub struct RegisterRequest {
    // Nombre del nuevo usuario
    pub name: String,
    // Correo del nuevo usuario
    pub email: String,
    // Contraseña en texto plano del nuevo usuario
    pub password: String,
}

// RESPONSE

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: String,
    pub rol: Rol,
}
