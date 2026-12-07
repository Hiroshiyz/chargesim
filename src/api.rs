//! 控制 REST API 與網頁控制台（PRD §3.7）。
use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::header::{CONTENT_TYPE, HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::charger::actor::{ChargerCommand, ControlError, Snapshot};
use crate::config::{ChargerGroup, PowerKind};
use crate::ocpp_log::Entry;
use crate::supervisor::{AddError, Charger, Station};

const MAX_LOG_ROWS: usize = 200;

type Shared = State<Arc<Station>>;

#[derive(Debug, Serialize)]
struct ChargerView {
    id: String,
    url: String,
    kind: PowerKind,
    connector_type: String,
    max_power_kw: f64,
    vendor: String,
    model: String,
    #[serde(flatten)]
    snapshot: Snapshot,
}

impl From<Charger> for ChargerView {
    fn from(charger: Charger) -> Self {
        Self {
            snapshot: charger.handle.snapshot(),
            id: charger.id,
            url: charger.url,
            kind: charger.spec.kind,
            connector_type: charger.spec.connector_type,
            max_power_kw: charger.spec.max_power_kw,
            vendor: charger.spec.vendor,
            model: charger.spec.model,
        }
    }
}

#[derive(Debug, Deserialize)]
struct LogFilter {
    charger: Option<String>,
}

enum ApiError {
    UnknownCharger,
    UnknownCommand,
    Add(AddError),
    Control(ControlError),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::UnknownCharger => (StatusCode::NOT_FOUND, "找不到這支樁".to_owned()),
            Self::UnknownCommand => (StatusCode::NOT_FOUND, "沒有這個命令".to_owned()),
            Self::Add(error @ AddError::Invalid(_)) => (StatusCode::BAD_REQUEST, error.to_string()),
            Self::Add(error) => (StatusCode::CONFLICT, error.to_string()),
            Self::Control(error @ ControlError::Stopped) => {
                (StatusCode::SERVICE_UNAVAILABLE, error.to_string())
            }
            Self::Control(error) => (StatusCode::CONFLICT, error.to_string()),
        };
        (status, message).into_response()
    }
}

/// 建立 API 與網頁控制台的路由。
pub fn router(station: Arc<Station>) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/console.js", get(script))
        .route("/chargers", get(list).post(create))
        .route("/chargers/{id}", get(show).delete(remove))
        .route("/chargers/{id}/{command}", post(charger_command))
        .route(
            "/chargers/{id}/connectors/{connector}/{command}",
            post(connector_command),
        )
        .route("/logs", get(logs))
        .layer(middleware::from_fn(same_origin))
        .with_state(station)
}

/// API 沒有登入機制，因此拒絕其他網站透過使用者的瀏覽器送來的請求。
async fn same_origin(request: Request, next: Next) -> Response {
    if is_same_origin(request.headers()) {
        next.run(request).await
    } else {
        (StatusCode::FORBIDDEN, "不接受跨網站請求").into_response()
    }
}

/// 瀏覽器跨網站送出會修改資料的請求時一定會帶 Origin；curl 等工具沒有 Origin，可以放行。
fn is_same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let host = headers.get(HOST).map(|host| host.as_bytes());
    host.is_some() && origin.as_bytes().strip_prefix(b"http://") == host
}

async fn page() -> Html<&'static str> {
    Html(include_str!("../web/index.html"))
}

async fn script() -> impl IntoResponse {
    (
        [(CONTENT_TYPE, "text/javascript")],
        include_str!("../web/console.js"),
    )
}

async fn list(State(station): Shared) -> Json<Vec<ChargerView>> {
    let chargers = station.chargers();
    Json(chargers.into_iter().map(ChargerView::from).collect())
}

async fn show(
    State(station): Shared,
    Path(id): Path<String>,
) -> Result<Json<ChargerView>, ApiError> {
    let charger = station.find(&id).ok_or(ApiError::UnknownCharger)?;
    Ok(Json(charger.into()))
}

async fn create(
    State(station): Shared,
    Json(group): Json<ChargerGroup>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    let ids = station.add(&group).await.map_err(ApiError::Add)?;
    Ok((StatusCode::CREATED, Json(ids)))
}

async fn remove(State(station): Shared, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    if station.remove(&id).await {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::UnknownCharger)
    }
}

async fn logs(State(station): Shared, Query(filter): Query<LogFilter>) -> Json<Vec<Entry>> {
    Json(station.log.recent(filter.charger.as_deref(), MAX_LOG_ROWS))
}

/// 整支樁的命令。
async fn charger_command(
    State(station): Shared,
    Path((id, command)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let command = match command.as_str() {
        "fault" => ChargerCommand::Fault,
        "clear-fault" => ChargerCommand::ClearFault,
        "disconnect" => ChargerCommand::Disconnect,
        "connect" => ChargerCommand::Connect,
        _ => return Err(ApiError::UnknownCommand),
    };
    send(&station, &id, command).await
}

/// 單一槍口的命令。
async fn connector_command(
    State(station): Shared,
    Path((id, connector, command)): Path<(String, usize, String)>,
) -> Result<StatusCode, ApiError> {
    let command = match command.as_str() {
        "plug" => ChargerCommand::Plug(connector),
        "unplug" => ChargerCommand::Unplug(connector),
        "fault" => ChargerCommand::FaultConnector(connector),
        "clear-fault" => ChargerCommand::ClearConnectorFault(connector),
        _ => return Err(ApiError::UnknownCommand),
    };
    send(&station, &id, command).await
}

async fn send(
    station: &Station,
    id: &str,
    command: ChargerCommand,
) -> Result<StatusCode, ApiError> {
    let charger = station.find(id).ok_or(ApiError::UnknownCharger)?;
    let result = charger.handle.send(command).await;
    result.map_err(ApiError::Control)?;
    Ok(StatusCode::NO_CONTENT)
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
