use dotenvy::dotenv;
use Finite::domain::user::{Rol, User};
use Finite::repository::user_repository::UserRepository;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use std::env;

const DEFAULT_DB_URL: &str = "postgres://postgres@localhost:5432/postgres";
const TARGET_DB_NAME: &str = "finite_test_db";

/// Función helper que asegura que la base de datos exista y crea las tablas
pub async fn setup_database() -> Result<PgPool, Box<dyn std::error::Error>> {
    dotenv().ok();
    let base_url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB_URL.to_string());

    // 1. Conectar a la base de datos principal para verificar/crear la BD de pruebas
    let root_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&base_url)
        .await?;

    // Usar advisory lock para evitar condiciones de carrera en ejecuciones paralelas de tests
    let _ = root_pool.execute("SELECT pg_advisory_lock(999999)").await;

    // Verificar si la base de datos existe
    let query_check_db = format!(
        "SELECT 1 FROM pg_database WHERE datname = '{}'",
        TARGET_DB_NAME
    );
    let db_exists: Option<i32> = sqlx::query_scalar(&query_check_db)
        .fetch_optional(&root_pool)
        .await?;

    if db_exists.is_none() {
        let create_db_sql = format!("CREATE DATABASE {}", TARGET_DB_NAME);
        let _ = root_pool.execute(create_db_sql.as_str()).await;
    }

    let _ = root_pool.execute("SELECT pg_advisory_unlock(999999)").await;
    root_pool.close().await;

    // 2. Conectar a la base de datos de prueba destino
    let target_url = if let Some((prefix, _)) = base_url.rsplit_once('/') {
        format!("{}/{}", prefix, TARGET_DB_NAME)
    } else {
        format!("postgres://postgres@localhost:5432/{}", TARGET_DB_NAME)
    };

    let test_pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&target_url)
        .await?;

    // 3. Ejecutar migraciones versionadas con advisory lock
    let _ = test_pool.execute("SELECT pg_advisory_lock(888888)").await;
    sqlx::migrate!("./migrations").run(&test_pool).await?;
    let _ = test_pool.execute("SELECT pg_advisory_unlock(888888)").await;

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
        terms_accepted_at: Some(chrono::Utc::now()),
        terms_version: Some(Finite::domain::user::CURRENT_TERMS_VERSION.to_string()),
        phone: None,
        avatar_path: None,
        avatar_updated_at: None,
        token_version: 0,
        preferences_json: sqlx::types::Json(Finite::domain::user::ClientPreferences::default()),
        failed_login_attempts: 0,
        locked_until: None,
        email_verified_at: Some(chrono::Utc::now()),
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
    use Finite::domain::bussines::{Bussines, BussinesCategory, BussinesStatus};
    use Finite::domain::colaborator::{Colaborator, VerifyStatus};
    use Finite::domain::tasks::{BusinessTask, PlumbingTask};
    use Finite::repository::bussines_repository::BussinesRepository;
    use Finite::repository::collaborator_repository::CollaboratorRepository;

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
            terms_accepted_at: Some(chrono::Utc::now()),
            terms_version: Some(Finite::domain::user::CURRENT_TERMS_VERSION.to_string()),
            phone: None,
            avatar_path: None,
            avatar_updated_at: None,
            token_version: 0,
            preferences_json: sqlx::types::Json(Finite::domain::user::ClientPreferences::default()),
            failed_login_attempts: 0,
            locked_until: None,
            email_verified_at: Some(chrono::Utc::now()),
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

    #[tokio::test]
    async fn test_collaborator_and_business_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
        let pool = setup_database().await?;
        let user_repo = UserRepository::new(pool.clone());
        let colab_repo = CollaboratorRepository::new(pool.clone());
        let business_repo = BussinesRepository::new(pool.clone());

        // 1. Crear usuario base
        let user_id = uuid::Uuid::new_v4();
        let email = format!("test_colab_{}@example.com", user_id);
        let user = User {
            id: user_id,
            name: "Colaborador de Prueba".to_string(),
            rol: Rol::Client,
            hash: "$2b$10$hashvalue".to_string(),
            email,
            created_at: chrono::Utc::now(),
            terms_accepted_at: Some(chrono::Utc::now()),
            terms_version: Some(Finite::domain::user::CURRENT_TERMS_VERSION.to_string()),
            phone: None,
            avatar_path: None,
            avatar_updated_at: None,
            token_version: 0,
            preferences_json: sqlx::types::Json(Finite::domain::user::ClientPreferences::default()),
            failed_login_attempts: 0,
            locked_until: None,
            email_verified_at: Some(chrono::Utc::now()),
        };
        user_repo.create(&user).await?;

        // 2. Iniciar onboarding de colaborador
        let mut colab = Colaborator::new(user_id);
        colab.state = VerifyStatus::BussinesLayout;
        let created_colab = colab_repo.create(&colab).await?;
        assert_eq!(created_colab.user_id, user_id);
        assert_eq!(created_colab.state, VerifyStatus::BussinesLayout);

        // 3. Registrar negocio
        let services = vec![
            BusinessTask::Plumbing(PlumbingTask::LeakRepair),
            BusinessTask::Plumbing(PlumbingTask::DrainUnclog),
        ];
        let mut business = Bussines::new(
            created_colab.id,
            "Plomería Rápida".to_string(),
            "Av. Siempre Viva 742".to_string(),
            BussinesCategory::Plumbing,
            services,
        );
        business.inventory = Some("Llaves, tuberías, cinta teflón".to_string());
        let created_business = business_repo.create(&business).await?;
        assert_eq!(created_business.colaborator_id, created_colab.id);
        assert_eq!(created_business.status, BussinesStatus::Available);

        // 4. Actualizar facilidades y horarios
        let updated_business = business_repo
            .update_facilities(
                created_business.id,
                Some("Lun-Vie 8:00 - 18:00"),
                None,
                Some("Camioneta propia"),
                Some("Van"),
                Some("Área Metropolitana"),
                Some("19.4326,-99.1332"),
                false,
                Some(19.4326),
                Some(-99.1332),
                Some(10.0),
            )
            .await?;
        assert_eq!(updated_business.schedule.as_deref(), Some("Lun-Vie 8:00 - 18:00"));

        // 5. Avanzar estados de verificación
        let waiting = colab_repo
            .update_state(created_colab.id, VerifyStatus::WaitingRevision)
            .await?;
        assert!(waiting.is_some());
        assert_eq!(waiting.unwrap().state, VerifyStatus::WaitingRevision);

        // 6. Verificar pendientes de revisión para Admin
        let pending_list = colab_repo.find_pending_review().await?;
        assert!(pending_list.iter().any(|c| c.id == created_colab.id));

        // 7. Aprobación y verificación por Admin
        let verified = colab_repo
            .update_state(created_colab.id, VerifyStatus::Verified)
            .await?;
        assert!(verified.is_some());
        assert_eq!(verified.unwrap().state, VerifyStatus::Verified);

        // 8. Actualizar rol de usuario a Collaborator
        let updated_user = user_repo.update_rol(user_id, Rol::Collaborator).await?;
        assert!(updated_user.is_some());
        assert_eq!(updated_user.unwrap().rol, Rol::Collaborator);

        // Limpieza
        user_repo.delete_by_id(user_id).await?;

        Ok(())
    }
}
