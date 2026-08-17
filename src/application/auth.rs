use jsonwebtoken::{EncodingKey, Header, encode};
use serde::Serialize;

const SECRETO: &str = "Secret";

#[derive(Serialize)]
struct Claims {
    sub: String,
    exp: usize,
}

pub fn generate_jwt(user_id: &str) -> String {
    let claims = Claims {
        sub: user_id.to_string(),
        exp: chrono::Utc::now()
            .checked_add_signed(chrono::Duration::hours(24))
            .unwrap()
            .timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(SECRETO.as_ref()),
    )
    .unwrap()
}
