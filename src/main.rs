// Cargamos variables de entorno desde el archivo .env si existe
use dotenvy::dotenv;
// Importamos las rutas de autenticación (login y registro) desde la capa de aplicación
use Finite::application::router::auth_routes;
// Importamos el repositorio de usuarios desde la capa de infraestructura/repositorio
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

    // Aseguramos que la tabla 'users' exista en la base de datos antes de recibir peticiones
    sqlx::query(
        // Sentencia SQL DDL para crear la tabla de usuarios si aún no existe
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            rol VARCHAR(50) NOT NULL,
            hash TEXT NOT NULL,
            email VARCHAR(255) NOT NULL UNIQUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );
        "#,
    )
    // Ejecutamos la consulta en el pool de conexiones
    .execute(&pool)
    // Esperamos que la creación de la tabla finalice
    .await?;

    // Mensaje en consola indicando que el esquema de la base de datos está listo
    println!("Database schema verified.");

    // Instanciamos el repositorio de usuarios pasando el pool de conexiones clonado
    let user_repo = UserRepository::new(pool);

    // Configuramos la capa CORS permisiva para permitir peticiones desde cualquier origen frontend
    let cors = CorsLayer::permissive();

    // Construimos la aplicación de Axum conectando el enrutador de autenticación y la capa de CORS
    let app = auth_routes(user_repo).layer(cors);

    // Definimos la dirección IP y el puerto donde escuchará el servidor HTTP
    let addr = "0.0.0.0:3000";
    // Mensaje en consola indicando la dirección del servidor activo
    println!("Server running on http://{}", addr);

    // Creamos el listener TCP de Tokio en la dirección y puerto especificados
    let listener = TcpListener::bind(addr)
        // Esperamos asíncronamente a que se enlace el socket de red
        .await?;

    // Iniciamos el servicio HTTP de Axum atendiendo las peticiones entrantes
    axum::serve(listener, app)
        // Mantenemos el servidor corriendo asíncronamente hasta recibir señal de parada
        .await?;

    // Retornamos Ok si el servidor termina limpiamente
    Ok(())
}
