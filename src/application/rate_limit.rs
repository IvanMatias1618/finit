use crate::domain::errors::ErrorResponse;
use axum::extract::{ConnectInfo, Request};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use std::collections::{HashMap, VecDeque};
use std::env;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Regla de límite de tasa para una ruta sensible (ventana deslizante).
#[derive(Debug, Clone, Copy)]
pub struct RateRule {
    pub bucket: &'static str,
    pub max_requests: usize,
    pub window: Duration,
}

#[derive(Default)]
struct LimiterState {
    entries: HashMap<String, VecDeque<Instant>>,
    ops_since_prune: usize,
}

/// Limitador de tasa en memoria sin dependencias externas (REQ-NET-03).
/// En despliegues multi-instancia se recomienda complementar en proxy/Redis.
#[derive(Clone, Default)]
pub struct RateLimiter {
    inner: Arc<Mutex<LimiterState>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra una solicitud para `key`.
    /// Devuelve `Ok(())` si está permitida o `Err(retry_after_secs)` si excede el límite.
    pub fn check_and_record(
        &self,
        key: &str,
        max_requests: usize,
        window: Duration,
        now: Instant,
    ) -> Result<(), u64> {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.ops_since_prune += 1;

        // Poda periódica para acotar el uso de memoria en producción.
        if state.ops_since_prune >= 512 {
            state.ops_since_prune = 0;
            let max_keep = Duration::from_secs(300);
            state.entries.retain(|_, q| {
                while let Some(&front) = q.front() {
                    if now.saturating_duration_since(front) > max_keep {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                !q.is_empty()
            });
        }

        let queue = state.entries.entry(key.to_string()).or_default();
        while let Some(&front) = queue.front() {
            if now.saturating_duration_since(front) >= window {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= max_requests {
            let oldest = queue.front().copied().unwrap_or(now);
            let elapsed = now.saturating_duration_since(oldest);
            let retry_after = window.saturating_sub(elapsed).as_secs().max(1);
            return Err(retry_after);
        }

        queue.push_back(now);
        Ok(())
    }
}

/// Determina si una petición coincide con una ruta protegida por rate limit.
pub fn match_rate_rule(method: &Method, path: &str) -> Option<RateRule> {
    if *method != Method::POST {
        return None;
    }

    let p = path.trim_end_matches('/');
    match p {
        "/api/auth/login" => Some(RateRule {
            bucket: "auth_login",
            max_requests: 10,
            window: Duration::from_secs(60),
        }),
        "/api/auth/register" => Some(RateRule {
            bucket: "auth_register",
            max_requests: 5,
            window: Duration::from_secs(60),
        }),
        "/api/auth/forgot-password" => Some(RateRule {
            bucket: "auth_forgot",
            max_requests: 5,
            window: Duration::from_secs(60),
        }),
        "/api/auth/reset-password" => Some(RateRule {
            bucket: "auth_reset",
            max_requests: 10,
            window: Duration::from_secs(60),
        }),
        "/api/auth/verify-email" => Some(RateRule {
            bucket: "auth_verify_email",
            max_requests: 10,
            window: Duration::from_secs(60),
        }),
        "/api/auth/resend-verification" => Some(RateRule {
            bucket: "auth_resend_verify",
            max_requests: 3,
            window: Duration::from_secs(60),
        }),
        "/api/pricing/quote" => Some(RateRule {
            bucket: "pricing_quote",
            max_requests: 30,
            window: Duration::from_secs(60),
        }),
        "/api/support/tickets" => Some(RateRule {
            bucket: "support_tickets",
            max_requests: 10,
            window: Duration::from_secs(60),
        }),
        "/api/collaborator/documents"
        | "/api/collaborator/portfolio"
        | "/api/profile/avatar" => Some(RateRule {
            bucket: "upload_multipart",
            max_requests: 15,
            window: Duration::from_secs(60),
        }),
        _ if p.starts_with("/api/requests/") && p.ends_with("/evidence") => Some(RateRule {
            bucket: "upload_multipart",
            max_requests: 15,
            window: Duration::from_secs(60),
        }),
        _ => None,
    }
}

/// Indica si se debe confiar en `X-Forwarded-For` / `X-Real-IP`.
/// Solo activar (`TRUST_PROXY=true`) cuando el backend corra detrás de un proxy inverso
/// que sobrescriba dichos encabezados (P1.3).
pub fn trust_proxy_enabled() -> bool {
    matches!(
        env::var("TRUST_PROXY")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes"
    )
}

fn extract_client_ip(req: &Request) -> String {
    if trust_proxy_enabled() {
        if let Some(xff) = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
        {
            if let Some(first) = xff.split(',').next().map(str::trim) {
                if !first.is_empty() {
                    return first.to_string();
                }
            }
        }
        if let Some(real_ip) = req.headers().get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let trimmed = real_ip.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    if let Some(ConnectInfo(addr)) = req.extensions().get::<ConnectInfo<SocketAddr>>() {
        return addr.ip().to_string();
    }
    "unknown".to_string()
}

pub fn rate_limit_disabled() -> bool {
    matches!(
        env::var("RATE_LIMIT_DISABLED")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes"
    )
}

pub async fn rate_limit_middleware(
    limiter: axum::extract::State<RateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    if rate_limit_disabled() {
        return next.run(req).await;
    }

    if let Some(rule) = match_rate_rule(req.method(), req.uri().path()) {
        let ip = extract_client_ip(&req);
        let key = format!("{}:{}", rule.bucket, ip);
        if let Err(retry_after) =
            limiter.check_and_record(&key, rule.max_requests, rule.window, Instant::now())
        {
            let mut res = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(ErrorResponse {
                    error: format!(
                        "Demasiadas solicitudes. Espera {} segundos antes de volver a intentarlo.",
                        retry_after
                    ),
                }),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, val);
            }
            return res;
        }
    }

    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sliding_window_blocks_and_recovers() {
        let limiter = RateLimiter::new();
        let t0 = Instant::now();
        let w = Duration::from_secs(60);

        assert!(limiter.check_and_record("auth_login:1.2.3.4", 2, w, t0).is_ok());
        assert!(limiter
            .check_and_record("auth_login:1.2.3.4", 2, w, t0 + Duration::from_secs(10))
            .is_ok());
        // Tercera petición en la misma ventana debe bloquearse
        let blocked = limiter.check_and_record("auth_login:1.2.3.4", 2, w, t0 + Duration::from_secs(20));
        assert!(blocked.is_err());
        assert!(blocked.unwrap_err() >= 1);

        // Otra IP no se ve afectada
        assert!(limiter
            .check_and_record("auth_login:5.6.7.8", 2, w, t0 + Duration::from_secs(20))
            .is_ok());

        // Al expirar la ventana vuelve a permitir
        assert!(limiter
            .check_and_record("auth_login:1.2.3.4", 2, w, t0 + Duration::from_secs(61))
            .is_ok());
    }

    #[test]
    fn test_match_rate_rule_targets_sensitive_posts_only() {
        assert!(match_rate_rule(&Method::POST, "/api/auth/login").is_some());
        assert!(match_rate_rule(&Method::POST, "/api/auth/register").is_some());
        assert!(match_rate_rule(&Method::POST, "/api/auth/forgot-password").is_some());
        assert!(match_rate_rule(&Method::POST, "/api/requests/abc/evidence").is_some());
        assert!(match_rate_rule(&Method::GET, "/api/auth/me").is_none());
        assert!(match_rate_rule(&Method::GET, "/api/catalog").is_none());
    }
}
