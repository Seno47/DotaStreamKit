//! Bounded HTTPS client for Twitch OAuth and Helix. Credentials never enter URLs or diagnostics.
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use reqwest::{Client, Method, RequestBuilder};
use serde_json::{Value, json};
use std::{fmt, io, time::Duration};
#[derive(Debug)]
pub struct Failure(pub StatusCode, pub String);
impl Failure {
    pub fn bad(s: &str) -> Self {
        Self(StatusCode::BAD_REQUEST, s.into())
    }
    pub fn conflict(s: &str) -> Self {
        Self(StatusCode::CONFLICT, s.into())
    }
    pub fn disconnected() -> Self {
        Self(
            StatusCode::UNAUTHORIZED,
            "Twitch is not authenticated. Connect Twitch from the dashboard.".into(),
        )
    }
    pub fn credential(&self) -> bool {
        matches!(self.0, StatusCode::UNAUTHORIZED | StatusCode::BAD_REQUEST)
    }
}
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.1)
    }
}
impl std::error::Error for Failure {}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        eprintln!("Twitch storage: {e}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not persist Twitch settings".into(),
        )
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        crate::error(self.0, &self.1)
    }
}
pub type Result<T> = std::result::Result<T, Failure>;
pub struct Twitch {
    client: Client,
    pub identity: String,
    api: String,
}
impl Twitch {
    pub fn new() -> std::result::Result<Self, reqwest::Error> {
        Self::at("https://id.twitch.tv/oauth2", "https://api.twitch.tv/helix")
    }
    pub(crate) fn at(identity: &str, api: &str) -> std::result::Result<Self, reqwest::Error> {
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            client,
            identity: identity.into(),
            api: api.into(),
        })
    }
    async fn read(request: RequestBuilder) -> Result<Value> {
        fn transport(e: reqwest::Error) -> Failure {
            if e.is_timeout() {
                Failure(
                    StatusCode::GATEWAY_TIMEOUT,
                    "Twitch request timed out".into(),
                )
            } else {
                Failure(
                    StatusCode::BAD_GATEWAY,
                    "Twitch could not be reached".into(),
                )
            }
        }
        let mut res = request.send().await.map_err(transport)?;
        let status = res.status();
        let mut bytes = vec![];
        while let Some(chunk) = res.chunk().await.map_err(transport)? {
            if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                return Err(Failure(
                    StatusCode::BAD_GATEWAY,
                    "Twitch returned an oversized response".into(),
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        let doc: Option<Value> = serde_json::from_slice(&bytes).ok();
        if !status.is_success() {
            let message = doc
                .as_ref()
                .and_then(|v| v["message"].as_str().or_else(|| v["error"].as_str()))
                .unwrap_or("Request failed");
            return Err(Failure(
                status,
                format!("Twitch {}: {}", status.as_u16(), message),
            ));
        }
        if bytes.is_empty() {
            return Ok(json!({}));
        }
        doc.ok_or_else(|| {
            Failure(
                StatusCode::BAD_GATEWAY,
                "Twitch returned an invalid response".into(),
            )
        })
    }
    pub async fn validate(&self, access: &str, client: &str) -> Result<Value> {
        let detail = Self::read(
            self.client
                .get(format!("{}/validate", self.identity))
                .header("Authorization", format!("OAuth {access}")),
        )
        .await?;
        if detail["client_id"] != client || detail["user_id"].as_str().is_none_or(str::is_empty) {
            return Err(Failure(
                StatusCode::UNAUTHORIZED,
                "Twitch token belongs to another client or has no broadcaster".into(),
            ));
        }
        Ok(detail)
    }
    pub async fn token(&self, params: &[(&str, &str)]) -> Result<Value> {
        Self::read(
            self.client
                .post(format!("{}/token", self.identity))
                .form(params),
        )
        .await
    }
    pub async fn helix(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
        client: &str,
        access: &str,
    ) -> Result<Value> {
        let mut req = self
            .client
            .request(method, format!("{}/{}", self.api, path))
            .query(query)
            .bearer_auth(access)
            .header("Client-Id", client);
        if let Some(v) = body {
            req = req.json(v);
        }
        Self::read(req).await
    }
}
