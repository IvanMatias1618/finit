// Permite que el crate use nombres en PascalCase sin emitir warnings de estilo
#![allow(non_snake_case)]

// Exporta el módulo de capa de aplicación (rutas, endpoints, jwt, etc.)
pub mod application;
// Exporta el módulo de capa de dominio (entidades, modelos y errores de negocio)
pub mod domain;
// Exporta el módulo de capa de infraestructura/repositorios (acceso a base de datos)
pub mod repository;
