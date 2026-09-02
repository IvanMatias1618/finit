use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
#[ts(export)]
pub enum VerifyStatus {
    UserOnly,
    BussinesLayout,
    ScheduleLayout,
    InformationLayout,
    WaitingRevision,
    OnRevision,
    Verified,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct Colaborator {
    pub id: Uuid,
    pub user_id: Uuid,
    pub registrated_at: DateTime<Utc>,
    pub state: VerifyStatus,
}

impl Colaborator {
    pub fn new(user_id: Uuid) -> Self {
        Colaborator {
            id: Uuid::new_v4(),
            user_id,
            registrated_at: Utc::now(),
            state: VerifyStatus::UserOnly,
        }
    }
}


/*
 TABLA COLABORADOR

 CORABORADOR_ID | Usuario_id | Fecha de registro | ID DE NEGOCIO(s) | INE | COMPROBANTE | CARTA POLICIA | FOTOSELFIE
TABLA DE NEGOCIOS:

 NEGOCIO_ID | HORARIO | CATEGORIA | DIRECCION | NOMBRE | TRANSPORTE | COORDENADAS

PROCESO DE REGISTRO:

- Se inicia sesion como usuario.
- Se manda info del negocio:
    * Nombre de negocio.
    * Direccion del negocio.
    * Categoria y Tareas (Precios.)
    * Maletin

- Se manda info de Horarios Y facilidades.


- Se manda informacion de verificacion:
  * INE
  * COMPROBANTE DE DOMICILIO.
  * CARTA POLICIA.
  * FOTO

- REVISION MANUAL

 */
