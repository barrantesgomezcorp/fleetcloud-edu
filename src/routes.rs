use crate::models::*;
use crate::service::{FleetService, ServiceError};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, patch, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;
use tower_http::cors::CorsLayer;

#[derive(Clone)]
pub struct AppState {
    pub service: FleetService,
    pub frontend_dir: PathBuf,
}

impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            ServiceError::NotFound(m) => (StatusCode::NOT_FOUND, m),
            ServiceError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            ServiceError::Db(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

#[derive(Deserialize)]
pub struct VehicleFilter {
    pub vehicle_id: Option<i64>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // Vistas Frontend
        .route("/", get(serve_index))
        .route("/index.html", get(serve_index))
        .route("/llantas", get(serve_llantas))
        .route("/llantas.html", get(serve_llantas))
        // Dashboard
        .route("/api/dashboard", get(get_dashboard))
        // Vehículos y Documentos
        .route("/api/vehicles", get(list_vehicles).post(create_vehicle))
        .route("/api/vehicles/{id}/odometer", patch(update_odometer))
        .route("/api/documents", get(list_documents).post(create_document))
        // Mantenimiento
        .route("/api/preventive-plans", get(list_preventive_plans))
        .route("/api/work-orders", get(list_work_orders).post(create_work_order))
        .route("/api/work-orders/{id}/parts", post(add_wo_part))
        .route("/api/work-orders/{id}/close", post(close_wo))
        // Combustible
        .route("/api/fuel-logs", get(list_fuel_logs).post(create_fuel_log))
        // Checklists
        .route("/api/checklists", get(list_checklists).post(create_checklist))
        .route("/api/checklists/items/{id}/create-wo", post(create_wo_from_item))
        // Llantas (6 movimientos completos)
        .route("/api/tires", get(list_tires))
        .route("/api/tires/mount", post(mount_tire))
        .route("/api/tires/dismount", post(dismount_tire))
        .route("/api/tires/inspect", post(inspect_tire))
        .route("/api/tires/inspections", get(list_tire_inspections))
        .route("/api/tires/inspections/{id}", put(update_inspection).delete(delete_inspection))
        .route("/api/tires/rotate", post(rotate_tires))
        .route("/api/tires/alignments", get(list_alignments).post(create_alignment))
        // Inventario
        .route("/api/inventory", get(list_inventory))
        .route("/api/inventory/{id}/purchase", post(purchase_part))
        // Viajes
        .route("/api/trips", get(list_trips).post(create_trip))
        .route("/api/trips/{id}/expenses", post(add_trip_expense))
        .route("/api/trips/{id}/settle", post(settle_trip))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn serve_index(State(st): State<AppState>) -> impl IntoResponse {
    match std::fs::read_to_string(st.frontend_dir.join("index.html")) {
        Ok(html) => (StatusCode::OK, Html(html)),
        Err(_) => (StatusCode::NOT_FOUND, Html("<h1>index.html no encontrado</h1>".into())),
    }
}

async fn serve_llantas(State(st): State<AppState>) -> impl IntoResponse {
    match std::fs::read_to_string(st.frontend_dir.join("llantas.html")) {
        Ok(html) => (StatusCode::OK, Html(html)),
        Err(_) => (StatusCode::NOT_FOUND, Html("<h1>llantas.html no encontrado</h1>".into())),
    }
}

async fn get_dashboard(State(st): State<AppState>) -> Result<Json<DashboardResponse>, ServiceError> {
    Ok(Json(st.service.get_dashboard()?))
}

async fn list_vehicles(State(st): State<AppState>) -> Result<Json<Vec<Vehicle>>, ServiceError> {
    Ok(Json(st.service.list_vehicles()?))
}

async fn create_vehicle(State(st): State<AppState>, Json(req): Json<CreateVehicleReq>) -> Result<(StatusCode, Json<Vehicle>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_vehicle(req)?)))
}

async fn update_odometer(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<UpdateOdometerReq>) -> Result<Json<Vehicle>, ServiceError> {
    Ok(Json(st.service.update_odometer(id, req.odometer_km)?))
}

async fn list_documents(State(st): State<AppState>) -> Result<Json<Vec<VehicleDocument>>, ServiceError> {
    Ok(Json(st.service.list_documents()?))
}

async fn create_document(State(st): State<AppState>, Json(req): Json<CreateDocumentReq>) -> Result<(StatusCode, Json<VehicleDocument>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_document(req)?)))
}

async fn list_preventive_plans(State(st): State<AppState>) -> Result<Json<Vec<PreventivePlan>>, ServiceError> {
    Ok(Json(st.service.list_preventive_plans()?))
}

async fn list_work_orders(State(st): State<AppState>) -> Result<Json<Vec<WorkOrder>>, ServiceError> {
    Ok(Json(st.service.list_work_orders()?))
}

async fn create_work_order(State(st): State<AppState>, Json(req): Json<CreateWorkOrderReq>) -> Result<(StatusCode, Json<WorkOrder>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_work_order(req)?)))
}

async fn add_wo_part(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<AddWoPartReq>) -> Result<Json<WorkOrder>, ServiceError> {
    Ok(Json(st.service.add_part_to_work_order(id, req)?))
}

async fn close_wo(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<CloseWoReq>) -> Result<Json<WorkOrder>, ServiceError> {
    Ok(Json(st.service.close_work_order(id, req)?))
}

async fn list_fuel_logs(State(st): State<AppState>) -> Result<Json<Vec<FuelLog>>, ServiceError> {
    Ok(Json(st.service.list_fuel_logs()?))
}

async fn create_fuel_log(State(st): State<AppState>, Json(req): Json<CreateFuelLogReq>) -> Result<(StatusCode, Json<FuelLog>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_fuel_log(req)?)))
}

async fn list_checklists(State(st): State<AppState>) -> Result<Json<Vec<Checklist>>, ServiceError> {
    Ok(Json(st.service.list_checklists()?))
}

async fn create_checklist(State(st): State<AppState>, Json(req): Json<CreateChecklistReq>) -> Result<(StatusCode, Json<Checklist>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_checklist(req)?)))
}

async fn create_wo_from_item(State(st): State<AppState>, Path(id): Path<i64>) -> Result<(StatusCode, Json<WorkOrder>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_wo_from_checklist_item(id)?)))
}

async fn list_tires(State(st): State<AppState>, Query(q): Query<VehicleFilter>) -> Result<Json<Vec<TireWithMetrics>>, ServiceError> {
    Ok(Json(st.service.list_tires(q.vehicle_id)?))
}

async fn mount_tire(State(st): State<AppState>, Json(req): Json<MountTireReq>) -> Result<Json<TireWithMetrics>, ServiceError> {
    Ok(Json(st.service.mount_tire(req)?))
}

async fn dismount_tire(State(st): State<AppState>, Json(req): Json<DismountTireReq>) -> Result<Json<TireWithMetrics>, ServiceError> {
    Ok(Json(st.service.dismount_tire(req)?))
}

async fn inspect_tire(State(st): State<AppState>, Json(req): Json<InspectTireReq>) -> Result<(StatusCode, Json<TireInspection>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.inspect_tire(req)?)))
}

async fn list_tire_inspections(State(st): State<AppState>, Query(q): Query<VehicleFilter>) -> Result<Json<Vec<TireInspection>>, ServiceError> {
    Ok(Json(st.service.list_tire_inspections(q.vehicle_id)?))
}

async fn update_inspection(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<UpdateInspectionReq>) -> Result<Json<TireInspection>, ServiceError> {
    Ok(Json(st.service.update_inspection(id, req)?))
}

async fn delete_inspection(State(st): State<AppState>, Path(id): Path<i64>) -> Result<StatusCode, ServiceError> {
    st.service.delete_inspection(id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn rotate_tires(State(st): State<AppState>, Json(req): Json<RotateTiresReq>) -> Result<Json<TireRotation>, ServiceError> {
    Ok(Json(st.service.rotate_tires(req)?))
}

async fn list_alignments(State(st): State<AppState>, Query(q): Query<VehicleFilter>) -> Result<Json<Vec<TireAlignment>>, ServiceError> {
    Ok(Json(st.service.list_alignments(q.vehicle_id)?))
}

async fn create_alignment(State(st): State<AppState>, Json(req): Json<CreateAlignmentReq>) -> Result<(StatusCode, Json<TireAlignment>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_alignment(req)?)))
}

async fn list_inventory(State(st): State<AppState>) -> Result<Json<InventoryResponse>, ServiceError> {
    Ok(Json(st.service.list_inventory()?))
}

async fn purchase_part(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<PurchasePartReq>) -> Result<Json<Part>, ServiceError> {
    Ok(Json(st.service.purchase_part(id, req)?))
}

async fn list_trips(State(st): State<AppState>) -> Result<Json<Vec<Trip>>, ServiceError> {
    Ok(Json(st.service.list_trips()?))
}

async fn create_trip(State(st): State<AppState>, Json(req): Json<CreateTripReq>) -> Result<(StatusCode, Json<Trip>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.create_trip(req)?)))
}

async fn add_trip_expense(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<CreateTripExpenseReq>) -> Result<(StatusCode, Json<TripExpense>), ServiceError> {
    Ok((StatusCode::CREATED, Json(st.service.add_trip_expense(id, req)?)))
}

async fn settle_trip(State(st): State<AppState>, Path(id): Path<i64>, Json(req): Json<SettleTripReq>) -> Result<Json<Trip>, ServiceError> {
    Ok(Json(st.service.settle_trip(id, req)?))
}
