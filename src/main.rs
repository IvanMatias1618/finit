// Cargamos variables de entorno desde el archivo .env si existe
use dotenvy::dotenv;
// Importamos la función de creación de aplicación con todas las rutas
use Finite::application::router::create_app;
use Finite::domain::user::{Rol, User};
// Importamos los repositorios
use Finite::repository::bussines_repository::BussinesRepository;
use Finite::repository::collaborator_repository::CollaboratorRepository;
use Finite::repository::user_repository::UserRepository;
// Opciones para configurar el pool de conexiones de Postgres con sqlx
use sqlx::postgres::PgPoolOptions;
// Acceso a variables de entorno del sistema operativo
use std::env;
// Listener TCP asíncrono de Tokio para escuchar conexiones de red
use tokio::net::TcpListener;
// Importamos CorsLayer de tower_http para habilitar CORS hacia clientes frontend
use tower_http::cors::CorsLayer;

// Macro que inicializa el runtime asíncrono multihilo de Tokio para la función principal
#[tokio::main]
// Punto de entrada principal del servidor backend
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Intentamos cargar las variables del archivo .env sin fallar si no existe
    dotenv().ok();

    // Mensaje de bienvenida en consola al arrancar el servicio
    println!("Starting Finite backend server...");

    // Obtenemos la URL de conexión a la base de datos de PostgreSQL desde el entorno
    let database_url = env::var("DATABASE_URL")
        // Si no está definida en .env, usamos un valor por defecto local
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/postgres".to_string());

    // Imprimimos la URL objetivo a la que intentaremos conectar
    println!("Connecting to database at: {}", database_url);

    // Creamos y configuramos el pool de conexiones asíncronas de PostgreSQL
    let pool = PgPoolOptions::new()
        // Establecemos un máximo de 5 conexiones simultáneas en el pool
        .max_connections(5)
        // Conectamos a la base de datos usando la URL provista
        .connect(&database_url)
        // Esperamos asíncronamente a que se establezca la conexión
        .await?;

    // Mensaje de confirmación cuando la conexión a la base de datos es exitosa
    println!("Database connected successfully.");

    // Aseguramos que las tablas existan en la base de datos antes de recibir peticiones
    sqlx::raw_sql(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            rol VARCHAR(50) NOT NULL,
            hash TEXT NOT NULL,
            email VARCHAR(255) NOT NULL UNIQUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );

        CREATE TABLE IF NOT EXISTS collaborators (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
            registrated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            state VARCHAR(50) NOT NULL
        );

        CREATE TABLE IF NOT EXISTS businesses (
            id UUID PRIMARY KEY,
            colaborator_id UUID NOT NULL UNIQUE REFERENCES collaborators(id) ON DELETE CASCADE,
            name VARCHAR(255) NOT NULL,
            address VARCHAR(255) NOT NULL,
            category VARCHAR(50) NOT NULL,
            status VARCHAR(50) NOT NULL,
            services JSONB NOT NULL DEFAULT '[]',
            inventory TEXT,
            schedule TEXT,
            transport TEXT,
            coverage TEXT,
            coordinates TEXT
        );
        "#,
    )
    .execute(&pool)
    .await?;

    // Mensaje en consola indicando que el esquema de la base de datos está listo
    println!("Database schema verified.");

    // Instanciamos los repositorios pasando el pool de conexiones
    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool);

    // Verificamos o creamos el usuario Administrador por defecto
    let admin_email = env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@okupo.com".to_string());
    let admin_pass = env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "admin123".to_string());

    if let Ok(None) = user_repo.find_by_email(&admin_email).await {
        let mut admin_user = User::new(
            "Administrador Okupo".to_string(),
            admin_pass,
            admin_email.clone(),
        ).await?;
        admin_user.rol = Rol::Admin;
        user_repo.create(&admin_user).await?;
        println!("👑 Usuario Administrador inicializado: {}", admin_email);
    }

    // Configuramos la capa CORS permisiva para permitir peticiones desde cualquier origen frontend
    let cors = CorsLayer::permissive();

    // Construimos la aplicación de Axum conectando todas las rutas y la capa de CORS
    let app = create_app(user_repo, colab_repo, business_repo).layer(cors);

    // Definimos la dirección IP y el puerto donde escuchará el servidor HTTP
    let addr = "0.0.0.0:3000";
    // Mensaje en consola indicando la dirección del servidor activo
    println!("Server running on http://{}", addr);

    // Creamos el listener TCP de Tokio en la dirección y puerto especificados
    let listener = TcpListener::bind(addr)
        .await?;

    // Iniciamos el servicio HTTP de Axum atendiendo las peticiones entrantes
    axum::serve(listener, app)
        .await?;

    Ok(())
}
