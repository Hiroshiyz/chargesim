//! Site 管理路由與統計；功率沒有真實量測前回 null。
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;

use super::{ApiError, ChargerView, Shared, filtered_chargers};
use crate::charger::session::Registration;
use crate::config::{ChargerGroup, Station as SiteConfig};
use crate::ocpp::status_notification::ChargePointStatus;
use crate::supervisor::{
    CommandResult, ManagementError, Operation, RuntimeState, Simulator, Site, SitePatch,
};

#[derive(Serialize)]
struct SiteView {
    id: String,
    name: String,
    description: String,
    created_at: String,
    updated_at: String,
    heartbeat_interval: u32,
    charger_count: usize,
    connected_count: usize,
    accepted_count: usize,
    running_count: usize,
    stopped_count: usize,
    failed_count: usize,
    stopping_count: usize,
    faulted_count: usize,
    total_power_kw: Option<f64>,
    stopping: bool,
}

impl From<Site> for SiteView {
    fn from(site: Site) -> Self {
        let snapshots: Vec<_> = site.chargers.iter().map(|c| c.handle.snapshot()).collect();
        let runtime: Vec<_> = site.chargers.iter().map(|c| c.runtime_state()).collect();
        Self {
            charger_count: site.chargers.len(),
            connected_count: snapshots.iter().filter(|s| s.connected).count(),
            accepted_count: snapshots
                .iter()
                .filter(|s| s.connected && s.registration == Registration::Accepted)
                .count(),
            running_count: runtime
                .iter()
                .filter(|s| **s == RuntimeState::Running)
                .count(),
            stopped_count: runtime
                .iter()
                .filter(|s| **s == RuntimeState::Stopped)
                .count(),
            stopping_count: runtime
                .iter()
                .filter(|s| **s == RuntimeState::Stopping)
                .count(),
            failed_count: runtime
                .iter()
                .filter(|s| **s == RuntimeState::Failed)
                .count(),
            faulted_count: snapshots
                .iter()
                .filter(|s| {
                    s.status == ChargePointStatus::Faulted
                        || s.connectors.contains(&ChargePointStatus::Faulted)
                })
                .count(),
            total_power_kw: None,
            id: site.id,
            name: site.name,
            description: site.description,
            created_at: site.created_at,
            updated_at: site.updated_at,
            heartbeat_interval: site.heartbeat_interval,
            stopping: site.stopping,
        }
    }
}

pub(super) fn router() -> Router<Arc<Simulator>> {
    Router::new()
        .route("/sites", get(list).post(create))
        .route("/sites/{site}", get(show).patch(update).delete(remove))
        .route("/sites/{site}/chargers", get(chargers).post(add))
        .route("/sites/{site}/{operation}", post(batch))
}

async fn list(State(simulator): Shared) -> Json<Vec<SiteView>> {
    Json(simulator.sites().into_iter().map(SiteView::from).collect())
}

async fn show(
    State(simulator): Shared,
    Path(id): Path<String>,
) -> Result<Json<SiteView>, ApiError> {
    let site = simulator
        .sites()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(ManagementError::UnknownSite)?;
    Ok(Json(site.into()))
}

async fn create(
    State(simulator): Shared,
    Json(site): Json<SiteConfig>,
) -> Result<StatusCode, ApiError> {
    simulator.create_site(site).await?;
    Ok(StatusCode::CREATED)
}

async fn update(
    State(simulator): Shared,
    Path(id): Path<String>,
    Json(patch): Json<SitePatch>,
) -> Result<StatusCode, ApiError> {
    simulator.update_site(&id, patch).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(simulator): Shared, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    simulator.remove_site(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn chargers(
    State(simulator): Shared,
    Path(id): Path<String>,
) -> Result<Json<Vec<ChargerView>>, ApiError> {
    Ok(Json(
        filtered_chargers(&simulator, Some(&id))?
            .into_iter()
            .map(ChargerView::from)
            .collect(),
    ))
}

async fn add(
    State(simulator): Shared,
    Path(id): Path<String>,
    Json(group): Json<ChargerGroup>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    let ids = simulator.add(Some(&id), group).await?;
    Ok((StatusCode::CREATED, Json(ids)))
}

async fn batch(
    State(simulator): Shared,
    Path((id, operation)): Path<(String, Operation)>,
) -> Result<Json<Vec<CommandResult>>, ApiError> {
    Ok(Json(simulator.batch(&id, operation).await?))
}
