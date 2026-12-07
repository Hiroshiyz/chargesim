//! 控制 REST API 與網頁介面（PRD §3.7）。
use std::sync::Arc;

use axum::extract::{Path, Request, State};
use axum::http::header::{CONTENT_TYPE, HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;

use crate::charger::actor::{ChargerCommand, ControlError, Snapshot};
use crate::config::PowerKind;
use crate::supervisor::Charger;

type Chargers = Arc<[Charger]>;

#[derive(Debug, Serialize)]
struct ChargerView<'a> {
    id: &'a str,
    kind: PowerKind,
    connector_type: &'a str,
    max_power_kw: f64,
    #[serde(flatten)]
    snapshot: Snapshot,
}

impl<'a> From<&'a Charger> for ChargerView<'a> {
    fn from(charger: &'a Charger) -> Self {
        Self {
            id: &charger.id,
            kind: charger.spec.kind,
            connector_type: &charger.spec.connector_type,
            max_power_kw: charger.spec.max_power_kw,
            snapshot: charger.handle.snapshot(),
        }
    }
}

enum ApiError {
    UnknownCharger,
    Control(ControlError),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::UnknownCharger => (StatusCode::NOT_FOUND, "找不到這支樁".to_owned()),
            Self::Control(error @ ControlError::Stopped) => {
                (StatusCode::SERVICE_UNAVAILABLE, error.to_string())
            }
            Self::Control(error) => (StatusCode::CONFLICT, error.to_string()),
        };
        (status, message).into_response()
    }
}

/// 建立 API 與網頁介面的路由。
pub fn router(chargers: Chargers) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/scene.js",
            get(|| async {
                (
                    [(CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/scene.js"),
                )
            }),
        )
        .route("/chargers", get(list))
        .route("/chargers/{id}", get(show))
        .route("/chargers/{id}/connectors/{connector}/plug", post(plug))
        .route("/chargers/{id}/connectors/{connector}/unplug", post(unplug))
        .route("/chargers/{id}/fault", post(fault))
        .route("/chargers/{id}/clear-fault", post(clear_fault))
        .route("/chargers/{id}/disconnect", post(disconnect))
        .layer(middleware::from_fn(same_origin))
        .with_state(chargers)
}

/// API 沒有登入機制，因此拒絕其他網站透過使用者的瀏覽器送來的請求。
async fn same_origin(request: Request, next: Next) -> Response {
    if is_same_origin(request.headers()) {
        next.run(request).await
    } else {
        (StatusCode::FORBIDDEN, "不接受跨網站請求").into_response()
    }
}

/// 瀏覽器跨網站送 POST 時一定會帶 Origin；curl 等工具沒有 Origin，可以放行。
fn is_same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let host = headers.get(HOST).map(|host| host.as_bytes());
    host.is_some() && origin.as_bytes().strip_prefix(b"http://") == host
}

fn find<'a>(chargers: &'a [Charger], id: &str) -> Result<&'a Charger, ApiError> {
    chargers
        .iter()
        .find(|charger| charger.id == id)
        .ok_or(ApiError::UnknownCharger)
}

async fn send(
    chargers: &[Charger],
    id: &str,
    command: ChargerCommand,
) -> Result<StatusCode, ApiError> {
    let charger = find(chargers, id)?;
    charger
        .handle
        .send(command)
        .await
        .map_err(ApiError::Control)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(State(chargers): State<Chargers>) -> Response {
    let views: Vec<_> = chargers.iter().map(ChargerView::from).collect();
    Json(views).into_response()
}

async fn show(
    State(chargers): State<Chargers>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    Ok(Json(ChargerView::from(find(&chargers, &id)?)).into_response())
}

async fn plug(
    State(chargers): State<Chargers>,
    Path((id, connector)): Path<(String, usize)>,
) -> Result<StatusCode, ApiError> {
    send(&chargers, &id, ChargerCommand::Plug(connector)).await
}

async fn unplug(
    State(chargers): State<Chargers>,
    Path((id, connector)): Path<(String, usize)>,
) -> Result<StatusCode, ApiError> {
    send(&chargers, &id, ChargerCommand::Unplug(connector)).await
}

async fn fault(
    State(chargers): State<Chargers>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    send(&chargers, &id, ChargerCommand::Fault).await
}

async fn clear_fault(
    State(chargers): State<Chargers>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    send(&chargers, &id, ChargerCommand::ClearFault).await
}

async fn disconnect(
    State(chargers): State<Chargers>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    send(&chargers, &id, ChargerCommand::Disconnect).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn only_same_origin_browser_requests_pass() {
        let cases = [
            (None, true),
            (Some("http://127.0.0.1:8090"), true),
            (Some("http://evil.example"), false),
            (Some("null"), false),
        ];
        for (origin, expected) in cases {
            let mut headers = HeaderMap::new();
            headers.insert(HOST, HeaderValue::from_static("127.0.0.1:8090"));
            if let Some(origin) = origin {
                headers.insert(ORIGIN, HeaderValue::from_static(origin));
            }
            assert_eq!(is_same_origin(&headers), expected, "{origin:?}");
        }
    }
}
