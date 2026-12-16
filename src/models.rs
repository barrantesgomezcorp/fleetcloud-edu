use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub module: String,
    pub severity: String,
    pub reference: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostBreakdown {
    pub mantenimiento: i64,
    pub combustible: i64,
    pub viajes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardKpis {
    pub total_vehicles: usize,
    pub operativos: usize,
    pub en_taller: usize,
    pub availability_pct: f64,
    pub open_work_orders: i64,
    pub tco_total_cop: i64,
    pub cost_breakdown: CostBreakdown,
    pub avg_km_per_gal: f64,
    pub alerts_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardResponse {
    pub kpis: DashboardKpis,
    pub alerts: Vec<Alert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: i64,
    pub plate: String,
    pub code: String,
    pub brand: String,
    pub model: String,
    pub year: i64,
    pub vehicle_type: String,
    pub axle_config: String,
    pub odometer_km: f64,
    pub horometer_hrs: i64,
    pub expected_km_per_gal: f64,
    pub target_psi: i64,
    pub status: String,
    pub driver_id: Option<i64>,
    pub driver_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateVehicleReq {
    pub plate: String,
    pub code: String,
    pub brand: String,
    pub model: String,
    pub year: i64,
    pub vehicle_type: Option<String>,
    pub axle_config: Option<String>,
    pub odometer_km: Option<f64>,
    pub horometer_hrs: Option<i64>,
    pub expected_km_per_gal: Option<f64>,
    pub target_psi: Option<i64>,
    pub driver_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOdometerReq {
    pub odometer_km: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleDocument {
    pub id: i64,
    pub vehicle_id: i64,
    pub plate: String,
    pub doc_type: String,
    pub doc_number: String,
    pub provider: String,
    pub issue_date: String,
    pub expiry_date: String,
    pub cost_cop: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateDocumentReq {
    pub vehicle_id: i64,
    pub doc_type: String,
    pub doc_number: String,
    pub provider: String,
    pub issue_date: String,
    pub expiry_date: String,
    pub cost_cop: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreventivePlan {
    pub id: i64,
    pub vehicle_id: i64,
    pub plate: String,
    pub name: String,
    pub interval_km: f64,
    pub interval_days: i64,
    pub last_done_km: f64,
    pub last_done_date: String,
    pub estimated_cost_cop: i64,
    pub next_due_km: f64,
    pub remaining_km: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkOrderPart {
    pub id: i64,
    pub work_order_id: i64,
    pub part_id: i64,
    pub sku: String,
    pub name: String,
    pub quantity: i64,
    pub unit_cost_cop: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkOrder {
    pub id: i64,
    pub code: String,
    pub vehicle_id: i64,
    pub plate: String,
    pub plan_id: Option<i64>,
    pub checklist_id: Option<i64>,
    pub wo_type: String,
    pub workshop_type: String,
    pub provider_name: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub odometer_km: f64,
    pub labor_cost_cop: i64,
    pub parts_cost_cop: i64,
    pub total_cost_cop: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub parts: Vec<WorkOrderPart>,
}

#[derive(Debug, Deserialize)]
pub struct CreateWorkOrderReq {
    pub vehicle_id: i64,
    pub plan_id: Option<i64>,
    pub checklist_id: Option<i64>,
    pub wo_type: Option<String>,
    pub workshop_type: Option<String>,
    pub provider_name: Option<String>,
    pub description: String,
    pub priority: Option<String>,
    pub odometer_km: Option<f64>,
    pub labor_cost_cop: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AddWoPartReq {
    pub part_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Deserialize)]
pub struct CloseWoReq {
    pub labor_cost_cop: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub id: i64,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub warehouse: String,
    pub stock_qty: i64,
    pub min_stock: i64,
    pub unit_cost_cop: i64,
    pub supplier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryMovement {
    pub id: i64,
    pub part_id: i64,
    pub sku: String,
    pub part_name: String,
    pub movement_type: String,
    pub quantity: i64,
    pub unit_cost_cop: i64,
    pub reference: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryResponse {
    pub parts: Vec<Part>,
    pub movements: Vec<InventoryMovement>,
}

#[derive(Debug, Deserialize)]
pub struct PurchasePartReq {
    pub quantity: i64,
    pub unit_cost_cop: i64,
    pub reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelLog {
    pub id: i64,
    pub vehicle_id: i64,
    pub plate: String,
    pub driver_id: Option<i64>,
    pub log_date: String,
    pub odometer_km: f64,
    pub gallons: f64,
    pub price_per_gal_cop: i64,
    pub total_cost_cop: i64,
    pub station: String,
    pub full_tank: bool,
    pub km_traveled: f64,
    pub km_per_gal: f64,
    pub anomaly_flag: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateFuelLogReq {
    pub vehicle_id: i64,
    pub driver_id: Option<i64>,
    pub log_date: Option<String>,
    pub odometer_km: f64,
    pub gallons: f64,
    pub price_per_gal_cop: i64,
    pub station: Option<String>,
    pub full_tank: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: i64,
    pub checklist_id: i64,
    pub category: String,
    pub item_name: String,
    pub result: String,
    pub comment: String,
    pub work_order_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checklist {
    pub id: i64,
    pub vehicle_id: i64,
    pub plate: String,
    pub driver_id: Option<i64>,
    pub inspected_at: String,
    pub odometer_km: f64,
    pub total_items: i64,
    pub failed_items: i64,
    pub status: String,
    pub notes: String,
    pub items: Vec<ChecklistItem>,
}

#[derive(Debug, Deserialize)]
pub struct ChecklistItemInput {
    pub category: String,
    pub item_name: String,
    pub result: String,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateChecklistReq {
    pub vehicle_id: i64,
    pub driver_id: Option<i64>,
    pub odometer_km: Option<f64>,
    pub notes: Option<String>,
    pub items: Vec<ChecklistItemInput>,
}

// ---- MÓDULO ESPECIALIZADO DE LLANTAS (4 SURCOS + CPkm) ----
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TireWithMetrics {
    pub id: i64,
    pub serial_code: String,
    pub vehicle_id: Option<i64>,
    pub plate: Option<String>,
    pub position_num: Option<i64>,
    pub brand: String,
    pub model: String,
    pub size: String,
    pub vida_code: String,
    pub orig_depth_mm: f64,
    pub p_interior: f64,
    pub p_centro: f64,
    pub p_centro_ext: f64,
    pub p_exterior: f64,
    pub pressure_psi: i64,
    pub mount_date: Option<String>,
    pub mount_km: f64,
    pub last_depth_date: Option<String>,
    pub last_depth_km: f64,
    pub km_total_prior: f64,
    pub purchase_cost_cop: i64,
    pub status: String,
    // Métricas calculadas automáticamente en Rust
    pub prof_efectiva: f64,
    pub prof_mas_baja: f64,
    pub mm_gastados: f64,
    pub km_recorr_vehiculo: f64,
    pub km_recorr_total: f64,
    pub km_por_mm: f64,
    pub costo_por_mm: f64,
    pub cpkm_proporcional: f64,
    pub cpkm_real: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TireInspection {
    pub id: i64,
    pub tire_id: i64,
    pub serial_code: String,
    pub vehicle_id: Option<i64>,
    pub position_num: Option<i64>,
    pub inspected_at: String,
    pub odometer_km: f64,
    pub km_recorrido: f64,
    pub p_interior: f64,
    pub p_centro: f64,
    pub p_centro_ext: f64,
    pub p_exterior: f64,
    pub pressure_psi: i64,
    pub inspection_type: String,
    pub condition_status: String,
    pub obs_depth: String,
    pub obs_pressure: String,
    pub created_by: String,
}

#[derive(Debug, Deserialize)]
pub struct MountTireReq {
    pub tire_id: i64,
    pub vehicle_id: i64,
    pub position_num: i64,
    pub odometer_km: f64,
    pub pressure_psi: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DismountTireReq {
    pub tire_id: i64,
    pub destination: String, // Bodega | Reencauche | Reparacion | Fin_de_Vida
    pub odometer_km: f64,
    pub p_interior: f64,
    pub p_centro: f64,
    pub p_centro_ext: f64,
    pub p_exterior: f64,
    pub pressure_psi: i64,
    pub obs_depth: Option<String>,
    pub obs_pressure: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InspectTireReq {
    pub tire_id: i64,
    pub odometer_km: f64,
    pub p_interior: f64,
    pub p_centro: f64,
    pub p_centro_ext: f64,
    pub p_exterior: f64,
    pub pressure_psi: i64,
    pub condition_status: Option<String>,
    pub obs_depth: Option<String>,
    pub obs_pressure: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateInspectionReq {
    pub p_interior: f64,
    pub p_centro: f64,
    pub p_centro_ext: f64,
    pub p_exterior: f64,
    pub pressure_psi: i64,
    pub odometer_km: f64,
    pub obs_depth: Option<String>,
    pub obs_pressure: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RotateTiresReq {
    pub vehicle_id: i64,
    pub pos_a: i64,
    pub pos_b: i64,
    pub odometer_km: f64,
    pub cost_cop: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TireRotation {
    pub id: i64,
    pub vehicle_id: i64,
    pub rotated_at: String,
    pub odometer_km: f64,
    pub cost_cop: i64,
    pub summary: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TireAlignment {
    pub id: i64,
    pub vehicle_id: i64,
    pub aligned_at: String,
    pub odometer_km: f64,
    pub scope: String,
    pub toe_before: String,
    pub toe_after: String,
    pub camber_before: String,
    pub camber_after: String,
    pub balanced: bool,
    pub workshop: String,
    pub cost_cop: i64,
    pub notes: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAlignmentReq {
    pub vehicle_id: i64,
    pub aligned_at: Option<String>,
    pub odometer_km: f64,
    pub scope: String,
    pub toe_before: Option<String>,
    pub toe_after: Option<String>,
    pub camber_before: Option<String>,
    pub camber_after: Option<String>,
    pub balanced: Option<bool>,
    pub workshop: String,
    pub cost_cop: Option<i64>,
    pub notes: Option<String>,
}

// ---- VIAJES Y ANTICIPOS ----
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripExpense {
    pub id: i64,
    pub trip_id: i64,
    pub category: String,
    pub description: String,
    pub amount_cop: i64,
    pub expense_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trip {
    pub id: i64,
    pub code: String,
    pub vehicle_id: i64,
    pub plate: String,
    pub driver_id: Option<i64>,
    pub origin: String,
    pub destination: String,
    pub cargo_desc: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub start_km: f64,
    pub end_km: Option<f64>,
    pub advance_cop: i64,
    pub status: String,
    pub total_expenses_cop: i64,
    pub balance_cop: i64,
    pub expenses: Vec<TripExpense>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTripReq {
    pub vehicle_id: i64,
    pub driver_id: Option<i64>,
    pub origin: String,
    pub destination: String,
    pub cargo_desc: Option<String>,
    pub start_date: Option<String>,
    pub advance_cop: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTripExpenseReq {
    pub category: String,
    pub description: String,
    pub amount_cop: i64,
    pub expense_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SettleTripReq {
    pub end_km: Option<f64>,
}
