//! Request boundary for the local dashboard and opt-in authenticated server mode.
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{HeaderMap, Request, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::net::SocketAddr;
use subtle::ConstantTimeEq;
use url::Url;

#[derive(Clone)]
pub struct Policy {
    pub remote: bool,
    pub password: String,
    pub origin: String,
}
fn value<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
}
fn loopback(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().trim_matches(['[', ']']),
        "localhost" | "127.0.0.1" | "::1"
    )
}
fn authorized(input: &str, password: &str) -> bool {
    let Some((method, data)) = input.split_once([' ', '\t']) else {
        return false;
    };
    if !method.eq_ignore_ascii_case("basic") || password.is_empty() {
        return false;
    }
    let Ok(decoded) = STANDARD.decode(data.trim()) else {
        return false;
    };
    let Some(split) = decoded.iter().position(|b| *b == b':') else {
        return false;
    };
    bool::from(decoded[split + 1..].ct_eq(password.as_bytes()))
}
pub fn error(code: StatusCode, message: &str) -> Response {
    (
        code,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(json!({"error":message})),
    )
        .into_response()
}
pub async fn enforce(
    axum::extract::State(policy): axum::extract::State<Policy>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let headers = req.headers();
    let raw_host = value(headers, "host");
    let host = Url::parse(&format!("http://{raw_host}")).ok();
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let local = peer.is_some_and(|ip| ip.to_canonical().is_loopback())
        && !["x-forwarded-for", "forwarded", "x-real-ip"]
            .iter()
            .any(|k| !value(headers, k).is_empty());
    if !policy.remote && (!local || !host.as_ref().and_then(Url::host_str).is_some_and(loopback)) {
        return error(
            StatusCode::FORBIDDEN,
            "Local mode only accepts loopback Host headers",
        );
    }
    if policy.remote && !local && !authorized(value(headers, "authorization"), &policy.password) {
        let mut res = error(
            StatusCode::UNAUTHORIZED,
            "Server authentication is required",
        );
        res.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Basic realm=\"DotaStreamKit\""),
        );
        return res;
    }
    if matches!(req.method().as_str(), "POST" | "PATCH" | "PUT" | "DELETE") {
        if value(headers, "sec-fetch-site").eq_ignore_ascii_case("cross-site") {
            return error(StatusCode::FORBIDDEN, "Cross-site requests are not allowed");
        }
        let origin = value(headers, "origin");
        if !origin.is_empty() {
            let allowed = Url::parse(origin).is_ok_and(|url| {
                if policy.remote {
                    host.as_ref()
                        .is_some_and(|h| h.host_str() == url.host_str() && h.port() == url.port())
                        || url.origin().ascii_serialization() == policy.origin
                } else {
                    url.host_str().is_some_and(loopback)
                }
            });
            if !allowed {
                return error(StatusCode::FORBIDDEN, "Request origin is not allowed");
            }
        }
        let body = value(headers, "content-length")
            .parse::<usize>()
            .unwrap_or_default()
            > 0
            || headers.contains_key(header::TRANSFER_ENCODING);
        if body
            && !value(headers, "content-type")
                .to_ascii_lowercase()
                .starts_with("application/json")
        {
            return error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "JSON requests must use application/json",
            );
        }
    }
    next.run(req).await
}
