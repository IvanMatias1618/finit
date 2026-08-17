use dotenvy::dotenv;
use Finite::domain::user::{Rol, User};
use Finite::repository::user_repository::UserRepository;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use std::env;

const DEFAULT_DB_URL: &str = "postgres://postgres@localhost:5432/postgres";
const TARGET_DB_NAME: &str = "finite_test_db";

/// Función helper que asegura que la base de datos exista y crea la tabla 'users'
pub async fn setup_database() -> Result<PgPool, Box<dyn std::error::Error>> {
    dotenv().ok();
    let base_url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB_URL.to_string());

    // 1. Conectar a la base de datos principal para verificar/crear la BD de pruebas
    println!("Conectando a la base de datos principal para verificación...");
    let root_pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&base_url)
        .await?;

    // Verificar si la base de datos existe
    let query_check_db = format!(
        "SELECT 1 FROM pg_database WHERE datname = '{}'",
        TARGET_DB_NAME
    );
    let db_exists: Option<i32> = sqlx::query_scalar(&query_check_db)
        .fetch_optional(&root_pool)
        .await?;

    if db_exists.is_none() {
        println!("Creando la base de datos '{}'...", TARGET_DB_NAME);
        let create_db_sql = format!("CREATE DATABASE {}", TARGET_DB_NAME);
        root_pool.execute(create_db_sql.as_str()).await?;
        println!("Base de datos '{}' creada exitosamente.", TARGET_DB_NAME);
    } else {
        println!("La base de datos '{}' ya existe.", TARGET_DB_NAME);
    }

    root_pool.close().await;

    // 2. Conectar a la base de datos de prueba destino
    let target_url = if let Some((prefix, _)) = base_url.rsplit_once('/') {
        format!("{}/{}", prefix, TARGET_DB_NAME)
    } else {
        format!("postgres://postgres@localhost:5432/{}", TARGET_DB_NAME)
    };

    println!("Conectando a '{}'...", target_url);
    let test_pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&target_url)
        .await?;

    // 3. Crear las tablas necesarias (por ejemplo, la tabla 'users')
    println!("Creando tablas e índices necesarios...");
    let create_table_sql = r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            rol VARCHAR(50) NOT NULL,
            hash TEXT NOT NULL,
            email VARCHAR(255) NOT NULL UNIQUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );
    "#;

    test_pool.execute(create_table_sql).await?;
    println!("Esquema de tablas verificado y listo.");

    Ok(test_pool)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== INICIANDO CONFIGURACIÓN Y EJECUCIÓN DE PRUEBAS DE BASE DE DATOS PARA FINITE ===");

    let pool = setup_database().await?;
    let repo = UserRepository::new(pool.clone());

    // Limpiar registros previos de prueba
    sqlx::query("DELETE FROM users WHERE email LIKE 'test_%'").execute(&pool).await?;

    // Probar inserción
    let test_user = User {
        id: uuid::Uuid::new_v4(),
        name: "Usuario de Prueba Main".to_string(),
        rol: Rol::Admin,
        hash: "$2b$10$abcdefghijklmnopqrstuv".to_string(),
        email: "test_main@example.com".to_string(),
        created_at: chrono::Utc::now(),
    };

    println!("Guardando usuario de prueba: {} ({})", test_user.name, test_user.email);
    let created = repo.create(&test_user).await?;
    println!("Usuario guardado con ID: {}", created.id);

    // Probar búsqueda por ID
    let found = repo.find_by_id(test_user.id).await?;
    assert!(found.is_some());
    let found_user = found.unwrap();
    println!("Usuario encontrado por ID: {} - Rol: {:?}", found_user.name, found_user.rol);
    assert_eq!(found_user.email, test_user.email);

    // Probar búsqueda por email
    let found_by_email = repo.find_by_email(&test_user.email).await?;
    assert!(found_by_email.is_some());
    println!("Usuario encontrado por Email correctamente.");

    // Contar registros
    let count = repo.count().await?;
    println!("Cantidad total de usuarios en la BD: {}", count);

    println!("=== ¡TODAS LAS PRUEBAS EN MAIN COMPLETADAS CON ÉXITO! ===");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_full_database_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
        let pool = setup_database().await?;
        let repo = UserRepository::new(pool.clone());

        let user_id = uuid::Uuid::new_v4();
        let email = format!("test_{}@example.com", user_id);

        let user = User {
            id: user_id,
            name: "Integration Test User".to_string(),
            rol: Rol::Client,
            hash: "$2b$10$hashvalue".to_string(),
            email: email.clone(),
            created_at: chrono::Utc::now(),
        };

        // Create
        let created_user = repo.create(&user).await?;
        assert_eq!(created_user.id, user_id);

        // Find by ID
        let found = repo.find_by_id(user_id).await?;
        assert!(found.is_some());
        assert_eq!(found.unwrap().email, email);

        // Delete
        let deleted = repo.delete_by_id(user_id).await?;
        assert!(deleted);

        Ok(())
    }
}
