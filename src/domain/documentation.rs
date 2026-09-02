use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

pub const BASE_DOCS_PATH: &str = "./DOCS";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub enum ImageType {
    Ine,
    CartaPolicia,
    ComprobanteDomicilio,
    Selfie,
}

impl ImageType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ImageType::Ine => "ine",
            ImageType::CartaPolicia => "carta_policia",
            ImageType::ComprobanteDomicilio => "comprobante_domicilio",
            ImageType::Selfie => "selfie",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        s.parse().ok()
    }
}

impl std::str::FromStr for ImageType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().replace(['-', ' '], "_").as_str() {
            "ine" => Ok(ImageType::Ine),
            "carta_policia" | "cartapolicia" => Ok(ImageType::CartaPolicia),
            "comprobante_domicilio" | "comprobantedomicilio" => Ok(ImageType::ComprobanteDomicilio),
            "selfie" | "foto" => Ok(ImageType::Selfie),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub struct DocumentInfo {
    pub image_type: ImageType,
    pub file_name: String,
    pub file_path: String,
    pub url: String,
}

pub struct Writter {
    pub date: DateTime<Utc>,
    pub colaborator_id: Uuid,
}

impl Writter {
    pub fn new(colaborator_id: Uuid) -> Self {
        Writter {
            date: Utc::now(),
            colaborator_id,
        }
    }

    /// Guarda el archivo en la estructura: `./DOCS/{FECHA}/{USUARIO}/{TIPO}.{EXTENSION}`
    /// Ejemplo: `./DOCS/2026-08-20/550e8400-e29b-41d4-a716-446655440000/ine.jpg`
    pub async fn save(
        &self,
        image: ImageType,
        extension: &str,
        bytes: &[u8],
    ) -> Result<String, std::io::Error> {
        let date_folder = self.date.format("%Y-%m-%d").to_string();
        let target_dir = format!("{}/{}/{}", BASE_DOCS_PATH, date_folder, self.colaborator_id);

        // Crea la estructura DOCS/FECHA/USUARIO/ si no existe
        tokio::fs::create_dir_all(&target_dir).await?;

        let file_path = format!("{}/{}.{}", target_dir, image.as_str(), extension);

        // Escritura asíncrona en disco
        tokio::fs::write(&file_path, bytes).await?;

        Ok(file_path)
    }

    /// Busca todos los documentos subidos para un colaborador en la carpeta ./DOCS
    pub async fn find_collaborator_documents(colaborator_id: Uuid) -> Vec<DocumentInfo> {
        let mut docs = Vec::new();
        let base_path = Path::new(BASE_DOCS_PATH);
        if !base_path.exists() {
            return docs;
        }

        // Leer carpetas de fechas (ej. ./DOCS/2026-08-25/)
        if let Ok(mut date_entries) = tokio::fs::read_dir(base_path).await {
            while let Ok(Some(date_entry)) = date_entries.next_entry().await {
                let colab_dir = date_entry.path().join(colaborator_id.to_string());
                if colab_dir.is_dir() {
                    if let Ok(mut file_entries) = tokio::fs::read_dir(&colab_dir).await {
                        while let Ok(Some(file_entry)) = file_entries.next_entry().await {
                            let path = file_entry.path();
                            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                                if let Some(image_type) = ImageType::parse_str(stem) {
                                    let file_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                    let file_path = path.to_string_lossy().to_string();
                                    let url = format!("/api/admin/collaborators/{}/documents/{}", colaborator_id, image_type.as_str());
                                    docs.push(DocumentInfo {
                                        image_type,
                                        file_name,
                                        file_path,
                                        url,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        docs
    }

    /// Busca el archivo específico de un tipo de documento para un colaborador
    pub async fn find_document_file(colaborator_id: Uuid, image_type: ImageType) -> Option<PathBuf> {
        let docs = Self::find_collaborator_documents(colaborator_id).await;
        for doc in docs {
            if doc.image_type == image_type {
                return Some(PathBuf::from(doc.file_path));
            }
        }
        None
    }
}
