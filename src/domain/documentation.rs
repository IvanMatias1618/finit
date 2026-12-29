use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

pub const BASE_DOCS_PATH: &str = "./DOCS";
pub const MAX_DOCUMENT_SIZE_BYTES: usize = 10 * 1024 * 1024; // 10 MB

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[ts(export)]
pub enum ImageType {
    Ine,
    CartaPolicia,
    ComprobanteDomicilio,
    Selfie,
}

impl ImageType {
    pub const REQUIRED: [ImageType; 4] = [
        ImageType::Ine,
        ImageType::CartaPolicia,
        ImageType::ComprobanteDomicilio,
        ImageType::Selfie,
    ];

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

    /// Calcula qué documentos requeridos faltan dada la lista de documentos ya subidos.
    pub fn missing_from(uploaded: &[DocumentInfo]) -> Vec<ImageType> {
        Self::REQUIRED
            .iter()
            .copied()
            .filter(|req| !uploaded.iter().any(|doc| doc.image_type == *req))
            .collect()
    }

    /// Lista ordenada y sin duplicados de tipos ya subidos.
    pub fn uploaded_types(uploaded: &[DocumentInfo]) -> Vec<ImageType> {
        Self::REQUIRED
            .iter()
            .copied()
            .filter(|req| uploaded.iter().any(|doc| doc.image_type == *req))
            .collect()
    }
}

/// Detecta el formato real a partir de magic bytes (evita confiar solo en la extensión).
pub fn detect_allowed_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some("png");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.len() >= 4 && &bytes[..4] == b"%PDF" {
        return Some("pdf");
    }
    None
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

    /// Guarda el archivo en `./DOCS/{FECHA}/{USUARIO}/{TIPO}.{EXTENSION}`
    /// y elimina versiones previas del mismo tipo de documento para evitar duplicados obsoletos.
    pub async fn save(
        &self,
        image: ImageType,
        extension: &str,
        bytes: &[u8],
    ) -> Result<String, std::io::Error> {
        // Limpiar archivos anteriores del mismo tipo para este colaborador
        let existing = Self::find_collaborator_documents(self.colaborator_id).await;
        for doc in existing {
            if doc.image_type == image {
                let _ = tokio::fs::remove_file(&doc.file_path).await;
            }
        }

        let date_folder = self.date.format("%Y-%m-%d").to_string();
        let target_dir = format!("{}/{}/{}", BASE_DOCS_PATH, date_folder, self.colaborator_id);

        tokio::fs::create_dir_all(&target_dir).await?;

        let file_path = format!("{}/{}.{}", target_dir, image.as_str(), extension);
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

        if let Ok(mut date_entries) = tokio::fs::read_dir(base_path).await {
            while let Ok(Some(date_entry)) = date_entries.next_entry().await {
                let colab_dir = date_entry.path().join(colaborator_id.to_string());
                if colab_dir.is_dir() {
                    if let Ok(mut file_entries) = tokio::fs::read_dir(&colab_dir).await {
                        while let Ok(Some(file_entry)) = file_entries.next_entry().await {
                            let path = file_entry.path();
                            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                                if let Some(image_type) = ImageType::parse_str(stem) {
                                    let file_name = path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string();
                                    let file_path = path.to_string_lossy().to_string();
                                    let url = format!(
                                        "/api/admin/collaborators/{}/documents/{}",
                                        colaborator_id,
                                        image_type.as_str()
                                    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_allowed_extension_magic_bytes() {
        assert_eq!(detect_allowed_extension(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(
            detect_allowed_extension(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some("png")
        );
        assert_eq!(
            detect_allowed_extension(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("webp")
        );
        assert_eq!(detect_allowed_extension(b"%PDF-1.7"), Some("pdf"));
        assert_eq!(detect_allowed_extension(b"not an image"), None);
    }

    #[test]
    fn test_missing_documents_tracks_remaining_required() {
        let doc_ine = DocumentInfo {
            image_type: ImageType::Ine,
            file_name: "ine.jpg".to_string(),
            file_path: "./DOCS/2026-12-28/x/ine.jpg".to_string(),
            url: "/api/admin/collaborators/x/documents/ine".to_string(),
        };
        let doc_selfie = DocumentInfo {
            image_type: ImageType::Selfie,
            file_name: "selfie.png".to_string(),
            file_path: "./DOCS/2026-12-28/x/selfie.png".to_string(),
            url: "/api/admin/collaborators/x/documents/selfie".to_string(),
        };

        let uploaded = vec![doc_ine, doc_selfie];
        assert_eq!(
            ImageType::uploaded_types(&uploaded),
            vec![ImageType::Ine, ImageType::Selfie]
        );
        assert_eq!(
            ImageType::missing_from(&uploaded),
            vec![ImageType::CartaPolicia, ImageType::ComprobanteDomicilio]
        );
    }
}
