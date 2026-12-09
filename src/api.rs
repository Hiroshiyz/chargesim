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
use crate::supervisor::{
    Charger, ChargerPatch, ManagementError, Operation, RuntimeState, Simulator,
};

mod sites;

const MAX_LOG_ROWS: usize = 200;

type Shared = State<Arc<Simulator>>;

#[derive(Debug, Serialize)]
struct ChargerView {
    id: String,
    site_id: String,
    runtime: RuntimeState,
    configured_connectors: usize,
    csms_url: String,
    heartbeat_interval: u32,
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
            runtime: charger.runtime_state(),
            configured_connectors: charger.spec.connectors,
            snapshot: charger.handle.snapshot(),
            site_id: charger.site_id,
            csms_url: charger.csms_url,
            heartbeat_interval: charger.heartbeat_interval,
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
    site_id: Option<String>,
}

enum ApiError {
    UnknownCommand,
    Management(ManagementError),
}

impl From<ManagementError> for ApiError {
    fn from(error: ManagementError) -> Self {
        Self::Management(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::UnknownCommand => (StatusCode::NOT_FOUND, "沒有這個命令".to_owned()),
            Self::Management(error) => {
                let status = match &error {
                    ManagementError::UnknownSite | ManagementError::UnknownCharger => {
                        StatusCode::NOT_FOUND
                    }
                    ManagementError::Invalid(_) | ManagementError::SiteRequired => {
                        StatusCode::BAD_REQUEST
                    }
                    ManagementError::Closing | ManagementError::Control(ControlError::Stopped) => {
                        StatusCode::SERVICE_UNAVAILABLE
                    }
                    ManagementError::Timeout | ManagementError::CommandTimeout => {
                        StatusCode::GATEWAY_TIMEOUT
                    }
                    ManagementError::Task(_) => StatusCode::INTERNAL_SERVER_ERROR,
                    _ => StatusCode::CONFLICT,
                };
                (status, error.to_string())
            }
        };
        (status, message).into_response()
    }
}

/// 建立 API 與網頁控制台的路由。
pub fn router(station: Arc<Simulator>) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/console.js", get(script))
        .route("/chargers", get(list).post(create))
        .route("/chargers/{id}", get(show).delete(remove).patch(update))
        .route("/chargers/{id}/{command}", post(charger_command))
        .route(
            "/chargers/{id}/connectors/{connector}/{command}",
            post(connector_command),
        )
        .route("/logs", get(logs))
        .merge(sites::router())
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

async fn list(
    State(station): Shared,
    Query(filter): Query<LogFilter>,
) -> Result<Json<Vec<ChargerView>>, ApiError> {
    let chargers = filtered_chargers(&station, filter.site_id.as_deref())?;
    Ok(Json(chargers.into_iter().map(ChargerView::from).collect()))
}

fn filtered_chargers(
    simulator: &Simulator,
    site_id: Option<&str>,
) -> Result<Vec<Charger>, ApiError> {
    match site_id {
        None => Ok(simulator.chargers()),
        Some(id) => simulator
            .sites()
            .into_iter()
            .find(|site| site.id == id)
            .map(|site| site.chargers)
            .ok_or(ManagementError::UnknownSite.into()),
    }
}

async fn show(
    State(station): Shared,
    Path(id): Path<String>,
) -> Result<Json<ChargerView>, ApiError> {
    let charger = station.find(&id).ok_or(ManagementError::UnknownCharger)?;
    Ok(Json(charger.into()))
}

async fn create(
    State(station): Shared,
    Json(group): Json<ChargerGroup>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    let ids = station.add(None, group).await?;
    Ok((StatusCode::CREATED, Json(ids)))
}

async fn remove(State(station): Shared, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    station.remove(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update(
    State(station): Shared,
    Path(id): Path<String>,
    Json(patch): Json<ChargerPatch>,
) -> Result<StatusCode, ApiError> {
    station.update_charger(&id, patch).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn logs(State(station): Shared, Query(filter): Query<LogFilter>) -> Json<Vec<Entry>> {
    Json(station.log.filtered(
        filter.site_id.as_deref(),
        filter.charger.as_deref(),
        MAX_LOG_ROWS,
    ))
}

/// 整支樁的命令。
async fn charger_command(
    State(station): Shared,
    Path((id, command)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if let Some(operation) = match command.as_str() {
        "start" => Some(Operation::Start),
        "stop" => Some(Operation::Stop),
        "connect" => Some(Operation::Connect),
        "disconnect" => Some(Operation::Disconnect),
        _ => None,
    } {
        station.operate(&id, operation).await?;
        return Ok(StatusCode::NO_CONTENT);
    }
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
    station: &Simulator,
    id: &str,
    command: ChargerCommand,
) -> Result<StatusCode, ApiError> {
    station.send(id, command).await?;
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
