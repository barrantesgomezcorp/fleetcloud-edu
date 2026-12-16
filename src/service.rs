use crate::db::open_conn;
use crate::models::*;
use chrono::Local;
use rusqlite::{params, OptionalExtension};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ServiceError {
    NotFound(String),
    BadRequest(String),
    Db(String),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::NotFound(m) => write!(f, "{m}"),
            ServiceError::BadRequest(m) => write!(f, "{m}"),
            ServiceError::Db(m) => write!(f, "Database error: {m}"),
        }
    }
}

impl From<rusqlite::Error> for ServiceError {
    fn from(e: rusqlite::Error) -> Self {
        ServiceError::Db(e.to_string())
    }
}

pub type SvcResult<T> = Result<T, ServiceError>;

#[derive(Clone)]
pub struct FleetService {
    db_path: PathBuf,
}

impl FleetService {
    pub fn new(db_path: PathBuf) -> Self {
        Self { db_path }
    }

    fn today() -> String {
        Local::now().format("%Y-%m-%d").to_string()
    }

    fn now_str() -> String {
        Local::now().format("%Y-%m-%d %H:%M").to_string()
    }

    // =========================================================================
    // 1. DASHBOARD & ALERTAS
    // =========================================================================
    pub fn get_dashboard(&self) -> SvcResult<DashboardResponse> {
        let conn = open_conn(&self.db_path)?;
        let vehicles = self.list_vehicles()?;
        let total_v = vehicles.len();
        let operativos = vehicles.iter().filter(|v| v.status == "operativo").count();
        let en_taller = vehicles.iter().filter(|v| v.status == "en_taller").count();
        let availability_pct = if total_v > 0 {
            ((operativos as f64 / total_v as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        let open_wos: i64 = conn.query_row(
            "SELECT COUNT(*) FROM work_orders WHERE status != 'cerrada'",
            [],
            |r| r.get(0),
        )?;
        let maint_cost: i64 = conn.query_row(
            "SELECT COALESCE(SUM(labor_cost_cop + parts_cost_cop), 0) FROM work_orders",
            [],
            |r| r.get(0),
        )?;
        let fuel_cost: i64 = conn.query_row(
            "SELECT COALESCE(SUM(total_cost_cop), 0) FROM fuel_logs",
            [],
            |r| r.get(0),
        )?;
        let trip_cost: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_cop), 0) FROM trip_expenses",
            [],
            |r| r.get(0),
        )?;
        let avg_kpg: f64 = conn.query_row(
            "SELECT COALESCE(ROUND(AVG(km_per_gal), 2), 0.0) FROM fuel_logs WHERE km_per_gal > 0",
            [],
            |r| r.get(0),
        )?;

        let mut alerts = Vec::new();
        let today = chrono::NaiveDate::parse_from_str(&Self::today(), "%Y-%m-%d")
            .unwrap_or_else(|_| chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap());

        // Documentos próximos a vencer o vencidos
        for d in self.list_documents()? {
            if let Ok(exp) = chrono::NaiveDate::parse_from_str(&d.expiry_date, "%Y-%m-%d") {
                let days = (exp - today).num_days();
                if days <= 30 {
                    alerts.push(Alert {
                        module: "Documentacion".into(),
                        severity: if days < 0 { "critica" } else { "advertencia" }.into(),
                        reference: d.plate,
                        message: if days < 0 {
                            format!("{} ({}) vencido hace {} dias", d.doc_type, d.doc_number, days.abs())
                        } else {
                            format!("{} ({}) vence en {} dias", d.doc_type, d.doc_number, days)
                        },
                    });
                }
            }
        }

        // Preventivos
        for p in self.list_preventive_plans()? {
            if p.remaining_km <= 1500.0 {
                alerts.push(Alert {
                    module: "Mantenimiento".into(),
                    severity: if p.remaining_km <= 0.0 { "critica" } else { "advertencia" }.into(),
                    reference: p.plate,
                    message: if p.remaining_km <= 0.0 {
                        format!("{}: vencido por {:.0} km", p.name, p.remaining_km.abs())
                    } else {
                        format!("{}: faltan {:.0} km", p.name, p.remaining_km)
                    },
                });
            }
        }

        // Llantas con labrado crítico (< 3.0 mm) o desgaste irregular (|Int - Ext| >= 2.0 mm)
        for t in self.list_tires(None)? {
            if t.status == "Montada" {
                if t.prof_mas_baja < 3.0 {
                    alerts.push(Alert {
                        module: "Neumaticos".into(),
                        severity: "critica".into(),
                        reference: t.plate.clone().unwrap_or_default(),
                        message: format!(
                            "Llanta {} pos. {} con labrado critico ({:.1} mm)",
                            t.serial_code,
                            t.position_num.unwrap_or(0),
                            t.prof_mas_baja
                        ),
                    });
                } else if (t.p_interior - t.p_exterior).abs() >= 2.0 {
                    alerts.push(Alert {
                        module: "Neumaticos".into(),
                        severity: "advertencia".into(),
                        reference: t.plate.clone().unwrap_or_default(),
                        message: format!(
                            "Llanta {} pos. {}: diferencia Int/Ext {:.1} mm (sugiere alinear)",
                            t.serial_code,
                            t.position_num.unwrap_or(0),
                            (t.p_interior - t.p_exterior).abs()
                        ),
                    });
                }
            }
        }

        // Stock bajo
        let inv = self.list_inventory()?;
        for part in inv.parts {
            if part.stock_qty <= part.min_stock {
                alerts.push(Alert {
                    module: "Inventario".into(),
                    severity: "advertencia".into(),
                    reference: part.sku,
                    message: format!("{} con stock bajo ({}/{})", part.name, part.stock_qty, part.min_stock),
                });
            }
        }

        // Anomalías de combustible
        for f in self.list_fuel_logs()? {
            if f.anomaly_flag {
                alerts.push(Alert {
                    module: "Combustible".into(),
                    severity: "critica".into(),
                    reference: f.plate,
                    message: format!("Rendimiento anomalo ({:.2} km/gal) el {}", f.km_per_gal, f.log_date),
                });
            }
        }

        let alerts_count = alerts.len();
        Ok(DashboardResponse {
            kpis: DashboardKpis {
                total_vehicles: total_v,
                operativos,
                en_taller,
                availability_pct,
                open_work_orders: open_wos,
                tco_total_cop: maint_cost + fuel_cost + trip_cost,
                cost_breakdown: CostBreakdown {
                    mantenimiento: maint_cost,
                    combustible: fuel_cost,
                    viajes: trip_cost,
                },
                avg_km_per_gal: avg_kpg,
                alerts_count,
            },
            alerts,
        })
    }

    // =========================================================================
    // 2. VEHÍCULOS Y DOCUMENTACIÓN
    // =========================================================================
    pub fn list_vehicles(&self) -> SvcResult<Vec<Vehicle>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT v.id, v.plate, v.code, v.brand, v.model, v.year, v.vehicle_type,
                    v.axle_config, v.odometer_km, v.horometer_hrs, v.expected_km_per_gal,
                    v.target_psi, v.status, v.driver_id, u.name
             FROM vehicles v
             LEFT JOIN users u ON u.id = v.driver_id
             ORDER BY v.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Vehicle {
                id: r.get(0)?,
                plate: r.get(1)?,
                code: r.get(2)?,
                brand: r.get(3)?,
                model: r.get(4)?,
                year: r.get(5)?,
                vehicle_type: r.get(6)?,
                axle_config: r.get(7)?,
                odometer_km: r.get(8)?,
                horometer_hrs: r.get(9)?,
                expected_km_per_gal: r.get(10)?,
                target_psi: r.get(11)?,
                status: r.get(12)?,
                driver_id: r.get(13)?,
                driver_name: r.get(14)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_vehicle(&self, req: CreateVehicleReq) -> SvcResult<Vehicle> {
        let conn = open_conn(&self.db_path)?;
        conn.execute(
            "INSERT INTO vehicles (plate, code, brand, model, year, vehicle_type, axle_config, odometer_km, horometer_hrs, expected_km_per_gal, target_psi, status, driver_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'operativo', ?12)",
            params![
                req.plate.to_uppercase(),
                req.code.to_uppercase(),
                req.brand,
                req.model,
                req.year,
                req.vehicle_type.unwrap_or_else(|| "Camion".into()),
                req.axle_config.unwrap_or_else(|| "4x2".into()),
                req.odometer_km.unwrap_or(0.0),
                req.horometer_hrs.unwrap_or(0),
                req.expected_km_per_gal.unwrap_or(12.0),
                req.target_psi.unwrap_or(100),
                req.driver_id
            ],
        )?;
        let id = conn.last_insert_rowid();
        self.list_vehicles()?
            .into_iter()
            .find(|v| v.id == id)
            .ok_or_else(|| ServiceError::NotFound("Vehiculo creado no encontrado".into()))
    }

    pub fn update_odometer(&self, vehicle_id: i64, new_km: f64) -> SvcResult<Vehicle> {
        let conn = open_conn(&self.db_path)?;
        let current_km: f64 = conn
            .query_row(
                "SELECT odometer_km FROM vehicles WHERE id = ?1",
                params![vehicle_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))?;

        if new_km < current_km {
            return Err(ServiceError::BadRequest(
                "El nuevo odometro no puede ser menor al actual".into(),
            ));
        }
        conn.execute(
            "UPDATE vehicles SET odometer_km = ?1 WHERE id = ?2",
            params![new_km, vehicle_id],
        )?;
        conn.execute(
            "UPDATE tires SET last_depth_km = ?1 WHERE vehicle_id = ?2 AND status = 'Montada'",
            params![new_km, vehicle_id],
        )?;
        self.list_vehicles()?
            .into_iter()
            .find(|v| v.id == vehicle_id)
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))
    }

    pub fn list_documents(&self) -> SvcResult<Vec<VehicleDocument>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT d.id, d.vehicle_id, v.plate, d.doc_type, d.doc_number, d.provider, d.issue_date, d.expiry_date, d.cost_cop
             FROM vehicle_documents d JOIN vehicles v ON v.id = d.vehicle_id ORDER BY d.expiry_date",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(VehicleDocument {
                id: r.get(0)?,
                vehicle_id: r.get(1)?,
                plate: r.get(2)?,
                doc_type: r.get(3)?,
                doc_number: r.get(4)?,
                provider: r.get(5)?,
                issue_date: r.get(6)?,
                expiry_date: r.get(7)?,
                cost_cop: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_document(&self, req: CreateDocumentReq) -> SvcResult<VehicleDocument> {
        let conn = open_conn(&self.db_path)?;
        conn.execute(
            "INSERT INTO vehicle_documents (vehicle_id, doc_type, doc_number, provider, issue_date, expiry_date, cost_cop)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                req.vehicle_id,
                req.doc_type,
                req.doc_number,
                req.provider,
                req.issue_date,
                req.expiry_date,
                req.cost_cop.unwrap_or(0)
            ],
        )?;
        let id = conn.last_insert_rowid();
        self.list_documents()?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or_else(|| ServiceError::NotFound("Documento no encontrado".into()))
    }

    // =========================================================================
    // 3. MANTENIMIENTO (PREVENTIVO Y ÓRDENES DE TRABAJO)
    // =========================================================================
    pub fn list_preventive_plans(&self) -> SvcResult<Vec<PreventivePlan>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT p.id, p.vehicle_id, v.plate, p.name, p.interval_km, p.interval_days,
                    p.last_done_km, p.last_done_date, p.estimated_cost_cop,
                    (p.last_done_km + p.interval_km) AS next_due_km,
                    ((p.last_done_km + p.interval_km) - v.odometer_km) AS remaining_km
             FROM preventive_plans p JOIN vehicles v ON v.id = p.vehicle_id
             ORDER BY remaining_km ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PreventivePlan {
                id: r.get(0)?,
                vehicle_id: r.get(1)?,
                plate: r.get(2)?,
                name: r.get(3)?,
                interval_km: r.get(4)?,
                interval_days: r.get(5)?,
                last_done_km: r.get(6)?,
                last_done_date: r.get(7)?,
                estimated_cost_cop: r.get(8)?,
                next_due_km: r.get(9)?,
                remaining_km: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_work_orders(&self) -> SvcResult<Vec<WorkOrder>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT w.id, w.code, w.vehicle_id, v.plate, w.plan_id, w.checklist_id, w.wo_type,
                    w.workshop_type, w.provider_name, w.description, w.status, w.priority,
                    w.odometer_km, w.labor_cost_cop, w.parts_cost_cop, w.opened_at, w.closed_at
             FROM work_orders w JOIN vehicles v ON v.id = w.vehicle_id ORDER BY w.id DESC",
        )?;
        let mut wos: Vec<WorkOrder> = stmt
            .query_map([], |r| {
                let labor: i64 = r.get(13)?;
                let parts_cost: i64 = r.get(14)?;
                Ok(WorkOrder {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    vehicle_id: r.get(2)?,
                    plate: r.get(3)?,
                    plan_id: r.get(4)?,
                    checklist_id: r.get(5)?,
                    wo_type: r.get(6)?,
                    workshop_type: r.get(7)?,
                    provider_name: r.get(8)?,
                    description: r.get(9)?,
                    status: r.get(10)?,
                    priority: r.get(11)?,
                    odometer_km: r.get(12)?,
                    labor_cost_cop: labor,
                    parts_cost_cop: parts_cost,
                    total_cost_cop: labor + parts_cost,
                    opened_at: r.get(15)?,
                    closed_at: r.get(16)?,
                    parts: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut part_stmt = conn.prepare(
            "SELECT wp.id, wp.work_order_id, wp.part_id, p.sku, p.name, wp.quantity, wp.unit_cost_cop
             FROM work_order_parts wp JOIN parts_inventory p ON p.id = wp.part_id
             WHERE wp.work_order_id = ?1",
        )?;
        for wo in &mut wos {
            wo.parts = part_stmt
                .query_map(params![wo.id], |r| {
                    Ok(WorkOrderPart {
                        id: r.get(0)?,
                        work_order_id: r.get(1)?,
                        part_id: r.get(2)?,
                        sku: r.get(3)?,
                        name: r.get(4)?,
                        quantity: r.get(5)?,
                        unit_cost_cop: r.get(6)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
        }
        Ok(wos)
    }

    pub fn create_work_order(&self, req: CreateWorkOrderReq) -> SvcResult<WorkOrder> {
        let conn = open_conn(&self.db_path)?;
        let odo: f64 = conn
            .query_row(
                "SELECT odometer_km FROM vehicles WHERE id = ?1",
                params![req.vehicle_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM work_orders", [], |r| r.get(0))?;
        let code = format!("OT-2026-{:03}", count + 1);

        conn.execute(
            "INSERT INTO work_orders (code, vehicle_id, plan_id, checklist_id, wo_type, workshop_type, provider_name, description, status, priority, odometer_km, labor_cost_cop, parts_cost_cop)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'abierta', ?9, ?10, ?11, 0)",
            params![
                code,
                req.vehicle_id,
                req.plan_id,
                req.checklist_id,
                req.wo_type.unwrap_or_else(|| "correctivo".into()),
                req.workshop_type.unwrap_or_else(|| "interno".into()),
                req.provider_name.unwrap_or_else(|| "Taller Propio".into()),
                req.description,
                req.priority.unwrap_or_else(|| "media".into()),
                req.odometer_km.unwrap_or(odo),
                req.labor_cost_cop.unwrap_or(0),
            ],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "UPDATE vehicles SET status = 'en_taller' WHERE id = ?1",
            params![req.vehicle_id],
        )?;
        self.list_work_orders()?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or_else(|| ServiceError::NotFound("OT no encontrada".into()))
    }

    pub fn add_part_to_work_order(&self, wo_id: i64, req: AddWoPartReq) -> SvcResult<WorkOrder> {
        if req.quantity <= 0 {
            return Err(ServiceError::BadRequest("La cantidad debe ser mayor a cero".into()));
        }
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;

        let (wo_code, wo_status): (String, String) = tx
            .query_row(
                "SELECT code, status FROM work_orders WHERE id = ?1",
                params![wo_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("OT no encontrada".into()))?;
        if wo_status == "cerrada" {
            return Err(ServiceError::BadRequest("No se pueden agregar repuestos a una OT cerrada".into()));
        }

        let (part_name, stock, unit_cost): (String, i64, i64) = tx
            .query_row(
                "SELECT name, stock_qty, unit_cost_cop FROM parts_inventory WHERE id = ?1",
                params![req.part_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Repuesto no encontrado".into()))?;

        if stock < req.quantity {
            return Err(ServiceError::BadRequest(format!(
                "Stock insuficiente para {part_name} (disponible: {stock})"
            )));
        }

        let cost_add = unit_cost * req.quantity;
        tx.execute(
            "INSERT INTO work_order_parts (work_order_id, part_id, quantity, unit_cost_cop) VALUES (?1, ?2, ?3, ?4)",
            params![wo_id, req.part_id, req.quantity, unit_cost],
        )?;
        tx.execute(
            "UPDATE parts_inventory SET stock_qty = stock_qty - ?1 WHERE id = ?2",
            params![req.quantity, req.part_id],
        )?;
        tx.execute(
            "UPDATE work_orders SET parts_cost_cop = parts_cost_cop + ?1 WHERE id = ?2",
            params![cost_add, wo_id],
        )?;
        tx.execute(
            "INSERT INTO inventory_movements (part_id, movement_type, quantity, unit_cost_cop, reference, notes)
             VALUES (?1, 'consumo_ot', ?2, ?3, ?4, ?5)",
            params![req.part_id, -req.quantity, unit_cost, wo_code, format!("Consumo en {wo_code}")],
        )?;
        tx.commit()?;

        self.list_work_orders()?
            .into_iter()
            .find(|w| w.id == wo_id)
            .ok_or_else(|| ServiceError::NotFound("OT no encontrada".into()))
    }

    pub fn close_work_order(&self, wo_id: i64, req: CloseWoReq) -> SvcResult<WorkOrder> {
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;

        let (vehicle_id, plan_id, cur_labor): (i64, Option<i64>, i64) = tx
            .query_row(
                "SELECT vehicle_id, plan_id, labor_cost_cop FROM work_orders WHERE id = ?1",
                params![wo_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("OT no encontrada".into()))?;

        let labor = req.labor_cost_cop.unwrap_or(cur_labor);
        tx.execute(
            "UPDATE work_orders SET status = 'cerrada', labor_cost_cop = ?1, closed_at = ?2 WHERE id = ?3",
            params![labor, Self::now_str(), wo_id],
        )?;

        if let Some(pid) = plan_id {
            let veh_odo: f64 = tx.query_row(
                "SELECT odometer_km FROM vehicles WHERE id = ?1",
                params![vehicle_id],
                |r| r.get(0),
            )?;
            tx.execute(
                "UPDATE preventive_plans SET last_done_km = ?1, last_done_date = ?2 WHERE id = ?3",
                params![veh_odo, Self::today(), pid],
            )?;
        }

        let open_left: i64 = tx.query_row(
            "SELECT COUNT(*) FROM work_orders WHERE vehicle_id = ?1 AND status != 'cerrada'",
            params![vehicle_id],
            |r| r.get(0),
        )?;
        if open_left == 0 {
            tx.execute(
                "UPDATE vehicles SET status = 'operativo' WHERE id = ?1",
                params![vehicle_id],
            )?;
        }
        tx.commit()?;

        self.list_work_orders()?
            .into_iter()
            .find(|w| w.id == wo_id)
            .ok_or_else(|| ServiceError::NotFound("OT no encontrada".into()))
    }

    // =========================================================================
    // 4. COMBUSTIBLE
    // =========================================================================
    pub fn list_fuel_logs(&self) -> SvcResult<Vec<FuelLog>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT f.id, f.vehicle_id, v.plate, f.driver_id, f.log_date, f.odometer_km, f.gallons,
                    f.price_per_gal_cop, f.total_cost_cop, f.station, f.full_tank, f.km_traveled,
                    f.km_per_gal, f.anomaly_flag
             FROM fuel_logs f JOIN vehicles v ON v.id = f.vehicle_id
             ORDER BY f.log_date DESC, f.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(FuelLog {
                id: r.get(0)?,
                vehicle_id: r.get(1)?,
                plate: r.get(2)?,
                driver_id: r.get(3)?,
                log_date: r.get(4)?,
                odometer_km: r.get(5)?,
                gallons: r.get(6)?,
                price_per_gal_cop: r.get(7)?,
                total_cost_cop: r.get(8)?,
                station: r.get(9)?,
                full_tank: r.get::<_, i64>(10)? != 0,
                km_traveled: r.get(11)?,
                km_per_gal: r.get(12)?,
                anomaly_flag: r.get::<_, i64>(13)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_fuel_log(&self, req: CreateFuelLogReq) -> SvcResult<FuelLog> {
        if req.gallons <= 0.0 {
            return Err(ServiceError::BadRequest("Los galones deben ser mayores a cero".into()));
        }
        let conn = open_conn(&self.db_path)?;
        let (veh_odo, expected_kpg, default_drv): (f64, f64, Option<i64>) = conn
            .query_row(
                "SELECT odometer_km, expected_km_per_gal, driver_id FROM vehicles WHERE id = ?1",
                params![req.vehicle_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))?;

        let prev_odo: Option<f64> = conn
            .query_row(
                "SELECT odometer_km FROM fuel_logs WHERE vehicle_id = ?1 ORDER BY odometer_km DESC LIMIT 1",
                params![req.vehicle_id],
                |r| r.get(0),
            )
            .optional()?;

        let full_tank = req.full_tank.unwrap_or(true);
        let km_traveled = prev_odo.map(|p| (req.odometer_km - p).max(0.0)).unwrap_or(0.0);
        let km_per_gal = if full_tank && km_traveled > 0.0 {
            ((km_traveled / req.gallons) * 100.0).round() / 100.0
        } else {
            0.0
        };
        let anomaly = km_per_gal > 0.0 && km_per_gal < expected_kpg * 0.8;
        let total_cost = (req.gallons * req.price_per_gal_cop as f64).round() as i64;

        conn.execute(
            "INSERT INTO fuel_logs (vehicle_id, driver_id, log_date, odometer_km, gallons, price_per_gal_cop, total_cost_cop, station, full_tank, km_traveled, km_per_gal, anomaly_flag)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                req.vehicle_id,
                req.driver_id.or(default_drv),
                req.log_date.unwrap_or_else(Self::today),
                req.odometer_km,
                req.gallons,
                req.price_per_gal_cop,
                total_cost,
                req.station.unwrap_or_else(|| "EDS Convenio".into()),
                if full_tank { 1 } else { 0 },
                km_traveled,
                km_per_gal,
                if anomaly { 1 } else { 0 }
            ],
        )?;
        let id = conn.last_insert_rowid();

        if req.odometer_km > veh_odo {
            conn.execute(
                "UPDATE vehicles SET odometer_km = ?1 WHERE id = ?2",
                params![req.odometer_km, req.vehicle_id],
            )?;
            conn.execute(
                "UPDATE tires SET last_depth_km = ?1 WHERE vehicle_id = ?2 AND status = 'Montada'",
                params![req.odometer_km, req.vehicle_id],
            )?;
        }

        self.list_fuel_logs()?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| ServiceError::NotFound("Registro de combustible no encontrado".into()))
    }

    // =========================================================================
    // 5. CHECKLISTS PREOPERACIONALES
    // =========================================================================
    pub fn list_checklists(&self) -> SvcResult<Vec<Checklist>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT c.id, c.vehicle_id, v.plate, c.driver_id, c.inspected_at, c.odometer_km,
                    c.total_items, c.failed_items, c.status, c.notes
             FROM checklists c JOIN vehicles v ON v.id = c.vehicle_id ORDER BY c.id DESC",
        )?;
        let mut list: Vec<Checklist> = stmt
            .query_map([], |r| {
                Ok(Checklist {
                    id: r.get(0)?,
                    vehicle_id: r.get(1)?,
                    plate: r.get(2)?,
                    driver_id: r.get(3)?,
                    inspected_at: r.get(4)?,
                    odometer_km: r.get(5)?,
                    total_items: r.get(6)?,
                    failed_items: r.get(7)?,
                    status: r.get(8)?,
                    notes: r.get(9)?,
                    items: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut item_stmt = conn.prepare(
            "SELECT id, checklist_id, category, item_name, result, comment, work_order_id
             FROM checklist_items WHERE checklist_id = ?1",
        )?;
        for chk in &mut list {
            chk.items = item_stmt
                .query_map(params![chk.id], |r| {
                    Ok(ChecklistItem {
                        id: r.get(0)?,
                        checklist_id: r.get(1)?,
                        category: r.get(2)?,
                        item_name: r.get(3)?,
                        result: r.get(4)?,
                        comment: r.get(5)?,
                        work_order_id: r.get(6)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
        }
        Ok(list)
    }

    pub fn create_checklist(&self, req: CreateChecklistReq) -> SvcResult<Checklist> {
        if req.items.is_empty() {
            return Err(ServiceError::BadRequest("El checklist requiere al menos un item".into()));
        }
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;
        let (veh_odo, default_drv): (f64, Option<i64>) = tx
            .query_row(
                "SELECT odometer_km, driver_id FROM vehicles WHERE id = ?1",
                params![req.vehicle_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))?;

        let failed = req.items.iter().filter(|i| i.result != "ok").count() as i64;
        let status = if failed > 0 { "con_hallazgos" } else { "aprobado" };

        tx.execute(
            "INSERT INTO checklists (vehicle_id, driver_id, odometer_km, total_items, failed_items, status, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                req.vehicle_id,
                req.driver_id.or(default_drv),
                req.odometer_km.unwrap_or(veh_odo),
                req.items.len() as i64,
                failed,
                status,
                req.notes.unwrap_or_default()
            ],
        )?;
        let chk_id = tx.last_insert_rowid();
        for it in req.items {
            tx.execute(
                "INSERT INTO checklist_items (checklist_id, category, item_name, result, comment)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chk_id, it.category, it.item_name, it.result, it.comment.unwrap_or_default()],
            )?;
        }
        tx.commit()?;

        self.list_checklists()?
            .into_iter()
            .find(|c| c.id == chk_id)
            .ok_or_else(|| ServiceError::NotFound("Checklist no encontrado".into()))
    }

    pub fn create_wo_from_checklist_item(&self, item_id: i64) -> SvcResult<WorkOrder> {
        let conn = open_conn(&self.db_path)?;
        let (chk_id, veh_id, odo, cat, name, res, comment, existing_wo): (
            i64, i64, f64, String, String, String, String, Option<i64>,
        ) = conn
            .query_row(
                "SELECT ci.checklist_id, c.vehicle_id, c.odometer_km, ci.category, ci.item_name, ci.result, ci.comment, ci.work_order_id
                 FROM checklist_items ci JOIN checklists c ON c.id = ci.checklist_id
                 WHERE ci.id = ?1",
                params![item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Item de checklist no encontrado".into()))?;

        if existing_wo.is_some() {
            return Err(ServiceError::BadRequest("Este hallazgo ya tiene una OT asociada".into()));
        }

        let wo = self.create_work_order(CreateWorkOrderReq {
            vehicle_id: veh_id,
            plan_id: None,
            checklist_id: Some(chk_id),
            wo_type: Some("correctivo".into()),
            workshop_type: Some("interno".into()),
            provider_name: Some("Taller Propio".into()),
            description: format!("[Checklist #{chk_id}] {cat} - {name}: {comment}"),
            priority: Some(if res == "critico" { "alta" } else { "media" }.into()),
            odometer_km: Some(odo),
            labor_cost_cop: Some(0),
        })?;

        conn.execute(
            "UPDATE checklist_items SET work_order_id = ?1 WHERE id = ?2",
            params![wo.id, item_id],
        )?;
        Ok(wo)
    }

    // =========================================================================
    // 6. MÓDULO ESPECIALIZADO DE LLANTAS (6 MOVIMIENTOS + FÓRMULAS CPkm)
    // =========================================================================
    pub fn list_tires(&self, vehicle_id: Option<i64>) -> SvcResult<Vec<TireWithMetrics>> {
        let conn = open_conn(&self.db_path)?;
        let sql = if vehicle_id.is_some() {
            "SELECT t.id, t.serial_code, t.vehicle_id, v.plate, t.position_num, t.brand, t.model,
                    t.size, t.vida_code, t.orig_depth_mm, t.p_interior, t.p_centro, t.p_centro_ext,
                    t.p_exterior, t.pressure_psi, t.mount_date, t.mount_km, t.last_depth_date,
                    t.last_depth_km, t.km_total_prior, t.purchase_cost_cop, t.status, COALESCE(v.odometer_km, 0)
             FROM tires t LEFT JOIN vehicles v ON v.id = t.vehicle_id
             WHERE t.vehicle_id = ?1 ORDER BY t.position_num"
        } else {
            "SELECT t.id, t.serial_code, t.vehicle_id, v.plate, t.position_num, t.brand, t.model,
                    t.size, t.vida_code, t.orig_depth_mm, t.p_interior, t.p_centro, t.p_centro_ext,
                    t.p_exterior, t.pressure_psi, t.mount_date, t.mount_km, t.last_depth_date,
                    t.last_depth_km, t.km_total_prior, t.purchase_cost_cop, t.status, COALESCE(v.odometer_km, 0)
             FROM tires t LEFT JOIN vehicles v ON v.id = t.vehicle_id
             ORDER BY t.vehicle_id, t.position_num"
        };

        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<TireWithMetrics> {
            let orig_depth: f64 = r.get(9)?;
            let p_int: f64 = r.get(10)?;
            let p_cen: f64 = r.get(11)?;
            let p_cen_ext: f64 = r.get(12)?;
            let p_ext: f64 = r.get(13)?;
            let mount_km: f64 = r.get(16)?;
            let last_depth_km: f64 = r.get(18)?;
            let km_prior: f64 = r.get(19)?;
            let cost: i64 = r.get(20)?;
            let status: String = r.get(21)?;
            let veh_odo: f64 = r.get(22)?;

            let prof_min = p_int.min(p_cen).min(p_cen_ext).min(p_ext);
            let prof_eff = (orig_depth - 3.0).max(1.0);
            let mm_gastados = (orig_depth - prof_min).max(0.0);
            let ref_km = if last_depth_km > 0.0 { last_depth_km } else { veh_odo };
            let km_veh = if status == "Montada" { (ref_km - mount_km).max(0.0) } else { 0.0 };
            let km_total = km_veh + km_prior;
            let km_por_mm = if mm_gastados > 0.0 { km_total / mm_gastados } else { 0.0 };
            let costo_por_mm = if orig_depth > 0.0 { cost as f64 / orig_depth } else { 0.0 };
            let cpkm_prop = if km_total > 0.0 { (costo_por_mm * mm_gastados) / km_total } else { 0.0 };
            let cpkm_real = if km_total > 0.0 { cost as f64 / km_total } else { 0.0 };

            Ok(TireWithMetrics {
                id: r.get(0)?,
                serial_code: r.get(1)?,
                vehicle_id: r.get(2)?,
                plate: r.get(3)?,
                position_num: r.get(4)?,
                brand: r.get(5)?,
                model: r.get(6)?,
                size: r.get(7)?,
                vida_code: r.get(8)?,
                orig_depth_mm: orig_depth,
                p_interior: p_int,
                p_centro: p_cen,
                p_centro_ext: p_cen_ext,
                p_exterior: p_ext,
                pressure_psi: r.get(14)?,
                mount_date: r.get(15)?,
                mount_km,
                last_depth_date: r.get(17)?,
                last_depth_km,
                km_total_prior: km_prior,
                purchase_cost_cop: cost,
                status,
                prof_efectiva: prof_eff,
                prof_mas_baja: prof_min,
                mm_gastados: (mm_gastados * 100.0).round() / 100.0,
                km_recorr_vehiculo: (km_veh * 100.0).round() / 100.0,
                km_recorr_total: (km_total * 100.0).round() / 100.0,
                km_por_mm: (km_por_mm * 100.0).round() / 100.0,
                costo_por_mm: (costo_por_mm * 100.0).round() / 100.0,
                cpkm_proporcional: (cpkm_prop * 100.0).round() / 100.0,
                cpkm_real: (cpkm_real * 100.0).round() / 100.0,
            })
        };

        let list = if let Some(vid) = vehicle_id {
            stmt.query_map(params![vid], mapper)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], mapper)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(list)
    }

    pub fn mount_tire(&self, req: MountTireReq) -> SvcResult<TireWithMetrics> {
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;

        let occupied: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tires WHERE vehicle_id = ?1 AND position_num = ?2 AND status = 'Montada'",
            params![req.vehicle_id, req.position_num],
            |r| r.get(0),
        )?;
        if occupied > 0 {
            return Err(ServiceError::BadRequest(format!(
                "La posicion {} ya esta ocupada",
                req.position_num
            )));
        }

        let (status, p_int, p_cen, p_cext, p_ext, cur_psi): (String, f64, f64, f64, f64, i64) = tx
            .query_row(
                "SELECT status, p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi FROM tires WHERE id = ?1",
                params![req.tire_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Llanta no encontrada".into()))?;
        if status != "Bodega" {
            return Err(ServiceError::BadRequest("Solo se pueden montar llantas en estado Bodega".into()));
        }

        let psi = req.pressure_psi.unwrap_or(cur_psi);
        let now = Self::now_str();
        tx.execute(
            "UPDATE tires SET status = 'Montada', vehicle_id = ?1, position_num = ?2, mount_date = ?3,
                              mount_km = ?4, last_depth_date = ?3, last_depth_km = ?4, pressure_psi = ?5
             WHERE id = ?6",
            params![req.vehicle_id, req.position_num, now, req.odometer_km, psi, req.tire_id],
        )?;
        tx.execute(
            "INSERT INTO tire_inspections (tire_id, vehicle_id, position_num, inspected_at, odometer_km, km_recorrido,
                                           p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi,
                                           inspection_type, condition_status, obs_depth)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?9, ?10, 'Inspeccion de montaje', 'Normal', ?11)",
            params![
                req.tire_id, req.vehicle_id, req.position_num, now, req.odometer_km,
                p_int, p_cen, p_cext, p_ext, psi, req.notes.unwrap_or_else(|| "Inspeccion de montaje".into())
            ],
        )?;
        tx.commit()?;

        self.list_tires(None)?
            .into_iter()
            .find(|t| t.id == req.tire_id)
            .ok_or_else(|| ServiceError::NotFound("Llanta no encontrada".into()))
    }

    fn validate_groove_depths(
        serial: &str,
        new_vals: [f64; 4],
        max_vals: [f64; 4],
        min_vals: [f64; 4],
        upper_label: &str,
    ) -> SvcResult<()> {
        const NAMES: [&str; 4] = [
            "Prof. Interior",
            "Prof. Centro",
            "Prof. Centro Ext.",
            "Prof. Exterior",
        ];
        const EPS: f64 = 1e-6;

        for idx in 0..4 {
            let v = new_vals[idx];
            let mx = max_vals[idx];
            let mn = min_vals[idx];
            let name = NAMES[idx];

            if !v.is_finite() || v < 0.0 {
                return Err(ServiceError::BadRequest(format!(
                    "Medicion invalida en llanta {serial} ({name}): la profundidad no puede ser negativa."
                )));
            }
            if v > mx + EPS {
                return Err(ServiceError::BadRequest(format!(
                    "Desgaste invalido en llanta {serial} ({name}): {v:.1} mm supera {upper_label} ({mx:.1} mm). La inspeccion mide el desgaste y no puede ser mayor."
                )));
            }
            if v < mn - EPS {
                return Err(ServiceError::BadRequest(format!(
                    "Desgaste invalido en llanta {serial} ({name}): {v:.1} mm es menor que una inspeccion posterior ya registrada ({mn:.1} mm)."
                )));
            }
        }
        Ok(())
    }

    pub fn dismount_tire(&self, req: DismountTireReq) -> SvcResult<TireWithMetrics> {
        let valid = ["Bodega", "Reencauche", "Reparacion", "Fin_de_Vida"];
        if !valid.contains(&req.destination.as_str()) {
            return Err(ServiceError::BadRequest("Destino de desmontaje invalido".into()));
        }
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;

        let (veh_id, pos_num, mount_km, km_prior, serial, orig, cur_pi, cur_pc, cur_pce, cur_pe): (
            Option<i64>,
            Option<i64>,
            f64,
            f64,
            String,
            f64,
            f64,
            f64,
            f64,
            f64,
        ) = tx
            .query_row(
                "SELECT vehicle_id, position_num, mount_km, km_total_prior, serial_code, orig_depth_mm, p_interior, p_centro, p_centro_ext, p_exterior
                 FROM tires WHERE id = ?1 AND status = 'Montada'",
                params![req.tire_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Llanta montada no encontrada".into()))?;

        let max_vals = [
            cur_pi.min(orig),
            cur_pc.min(orig),
            cur_pce.min(orig),
            cur_pe.min(orig),
        ];
        Self::validate_groove_depths(
            &serial,
            [req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior],
            max_vals,
            [0.0; 4],
            "la ultima medicion registrada",
        )?;

        let km_veh = (req.odometer_km - mount_km).max(0.0);
        let new_total_prior = km_prior + km_veh;
        let now = Self::now_str();

        tx.execute(
            "INSERT INTO tire_inspections (tire_id, vehicle_id, position_num, inspected_at, odometer_km, km_recorrido,
                                           p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi,
                                           inspection_type, condition_status, obs_depth, obs_pressure)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'Inspeccion de desmontaje', ?12, ?13, ?14)",
            params![
                req.tire_id, veh_id, pos_num, now, req.odometer_km, new_total_prior,
                req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior, req.pressure_psi,
                format!("Desmontada -> {}", req.destination),
                req.obs_depth.unwrap_or_else(|| format!("Desmontaje hacia {}", req.destination)),
                req.obs_pressure.unwrap_or_default()
            ],
        )?;
        tx.execute(
            "UPDATE tires SET status = ?1, vehicle_id = NULL, position_num = NULL,
                              p_interior = ?2, p_centro = ?3, p_centro_ext = ?4, p_exterior = ?5,
                              pressure_psi = ?6, last_depth_date = ?7, last_depth_km = ?8, km_total_prior = ?9
             WHERE id = ?10",
            params![
                req.destination, req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior,
                req.pressure_psi, now, req.odometer_km, new_total_prior, req.tire_id
            ],
        )?;
        tx.commit()?;

        self.list_tires(None)?
            .into_iter()
            .find(|t| t.id == req.tire_id)
            .ok_or_else(|| ServiceError::NotFound("Llanta no encontrada".into()))
    }

    pub fn list_tire_inspections(&self, vehicle_id: Option<i64>) -> SvcResult<Vec<TireInspection>> {
        let conn = open_conn(&self.db_path)?;
        let sql = if vehicle_id.is_some() {
            "SELECT i.id, i.tire_id, t.serial_code, i.vehicle_id, i.position_num, i.inspected_at,
                    i.odometer_km, i.km_recorrido, i.p_interior, i.p_centro, i.p_centro_ext,
                    i.p_exterior, i.pressure_psi, i.inspection_type, i.condition_status,
                    i.obs_depth, i.obs_pressure, i.created_by
             FROM tire_inspections i JOIN tires t ON t.id = i.tire_id
             WHERE i.vehicle_id = ?1 ORDER BY i.id DESC"
        } else {
            "SELECT i.id, i.tire_id, t.serial_code, i.vehicle_id, i.position_num, i.inspected_at,
                    i.odometer_km, i.km_recorrido, i.p_interior, i.p_centro, i.p_centro_ext,
                    i.p_exterior, i.pressure_psi, i.inspection_type, i.condition_status,
                    i.obs_depth, i.obs_pressure, i.created_by
             FROM tire_inspections i JOIN tires t ON t.id = i.tire_id
             ORDER BY i.id DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| {
            Ok(TireInspection {
                id: r.get(0)?,
                tire_id: r.get(1)?,
                serial_code: r.get(2)?,
                vehicle_id: r.get(3)?,
                position_num: r.get(4)?,
                inspected_at: r.get(5)?,
                odometer_km: r.get(6)?,
                km_recorrido: r.get(7)?,
                p_interior: r.get(8)?,
                p_centro: r.get(9)?,
                p_centro_ext: r.get(10)?,
                p_exterior: r.get(11)?,
                pressure_psi: r.get(12)?,
                inspection_type: r.get(13)?,
                condition_status: r.get(14)?,
                obs_depth: r.get(15)?,
                obs_pressure: r.get(16)?,
                created_by: r.get(17)?,
            })
        };
        let rows = if let Some(vid) = vehicle_id {
            stmt.query_map(params![vid], mapper)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], mapper)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn inspect_tire(&self, req: InspectTireReq) -> SvcResult<TireInspection> {
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;
        let (veh_id, pos_num, mount_km, km_prior, serial, orig, cur_pi, cur_pc, cur_pce, cur_pe): (
            Option<i64>,
            Option<i64>,
            f64,
            f64,
            String,
            f64,
            f64,
            f64,
            f64,
            f64,
        ) = tx
            .query_row(
                "SELECT vehicle_id, position_num, mount_km, km_total_prior, serial_code, orig_depth_mm, p_interior, p_centro, p_centro_ext, p_exterior
                 FROM tires WHERE id = ?1",
                params![req.tire_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Llanta no encontrada".into()))?;

        let max_vals = [
            cur_pi.min(orig),
            cur_pc.min(orig),
            cur_pce.min(orig),
            cur_pe.min(orig),
        ];
        Self::validate_groove_depths(
            &serial,
            [req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior],
            max_vals,
            [0.0; 4],
            "la ultima medicion registrada",
        )?;

        let km_rec = (req.odometer_km - mount_km).max(0.0) + km_prior;
        let now = Self::now_str();
        tx.execute(
            "INSERT INTO tire_inspections (tire_id, vehicle_id, position_num, inspected_at, odometer_km, km_recorrido,
                                           p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi,
                                           inspection_type, condition_status, obs_depth, obs_pressure)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'Inspeccion periodica', ?12, ?13, ?14)",
            params![
                req.tire_id, veh_id, pos_num, now, req.odometer_km, km_rec,
                req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior, req.pressure_psi,
                req.condition_status.unwrap_or_else(|| "Normal".into()),
                req.obs_depth.unwrap_or_default(), req.obs_pressure.unwrap_or_default()
            ],
        )?;
        let insp_id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE tires SET p_interior = ?1, p_centro = ?2, p_centro_ext = ?3, p_exterior = ?4,
                              pressure_psi = ?5, last_depth_date = ?6, last_depth_km = ?7
             WHERE id = ?8",
            params![
                req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior,
                req.pressure_psi, now, req.odometer_km, req.tire_id
            ],
        )?;
        tx.commit()?;

        self.list_tire_inspections(None)?
            .into_iter()
            .find(|i| i.id == insp_id)
            .ok_or_else(|| ServiceError::NotFound("Inspeccion no encontrada".into()))
    }

    pub fn update_inspection(&self, insp_id: i64, req: UpdateInspectionReq) -> SvcResult<TireInspection> {
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;
        let tire_id: i64 = tx
            .query_row("SELECT tire_id FROM tire_inspections WHERE id = ?1", params![insp_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Inspeccion no encontrada".into()))?;

        let (serial, orig): (String, f64) = tx
            .query_row(
                "SELECT serial_code, orig_depth_mm FROM tires WHERE id = ?1",
                params![tire_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Llanta no encontrada".into()))?;

        let prev_vals: Option<(f64, f64, f64, f64)> = tx
            .query_row(
                "SELECT p_interior, p_centro, p_centro_ext, p_exterior
                 FROM tire_inspections WHERE tire_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT 1",
                params![tire_id, insp_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;

        let max_vals = match prev_vals {
            Some((pi, pc, pce, pe)) => [pi.min(orig), pc.min(orig), pce.min(orig), pe.min(orig)],
            None => [orig; 4],
        };

        let next_vals: Option<(f64, f64, f64, f64)> = tx
            .query_row(
                "SELECT p_interior, p_centro, p_centro_ext, p_exterior
                 FROM tire_inspections WHERE tire_id = ?1 AND id > ?2 ORDER BY id ASC LIMIT 1",
                params![tire_id, insp_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;

        let min_vals = match next_vals {
            Some((pi, pc, pce, pe)) => [pi, pc, pce, pe],
            None => [0.0; 4],
        };

        Self::validate_groove_depths(
            &serial,
            [req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior],
            max_vals,
            min_vals,
            "la medicion anterior registrada",
        )?;

        tx.execute(
            "UPDATE tire_inspections SET p_interior = ?1, p_centro = ?2, p_centro_ext = ?3, p_exterior = ?4,
                                         pressure_psi = ?5, odometer_km = ?6, obs_depth = ?7, obs_pressure = ?8
             WHERE id = ?9",
            params![
                req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior,
                req.pressure_psi, req.odometer_km, req.obs_depth.unwrap_or_default(),
                req.obs_pressure.unwrap_or_default(), insp_id
            ],
        )?;
        // Sincroniza la llanta con su inspección más reciente
        let latest_id: i64 = tx.query_row(
            "SELECT id FROM tire_inspections WHERE tire_id = ?1 ORDER BY id DESC LIMIT 1",
            params![tire_id],
            |r| r.get(0),
        )?;
        if latest_id == insp_id {
            tx.execute(
                "UPDATE tires SET p_interior = ?1, p_centro = ?2, p_centro_ext = ?3, p_exterior = ?4,
                                  pressure_psi = ?5, last_depth_km = ?6
                 WHERE id = ?7",
                params![req.p_interior, req.p_centro, req.p_centro_ext, req.p_exterior, req.pressure_psi, req.odometer_km, tire_id],
            )?;
        }
        tx.commit()?;

        self.list_tire_inspections(None)?
            .into_iter()
            .find(|i| i.id == insp_id)
            .ok_or_else(|| ServiceError::NotFound("Inspeccion no encontrada".into()))
    }

    pub fn delete_inspection(&self, insp_id: i64) -> SvcResult<()> {
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;
        let tire_id: i64 = tx
            .query_row("SELECT tire_id FROM tire_inspections WHERE id = ?1", params![insp_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Inspeccion no encontrada".into()))?;
        tx.execute("DELETE FROM tire_inspections WHERE id = ?1", params![insp_id])?;
        if let Some((pi, pc, pce, pe, psi, odo)) = tx
            .query_row(
                "SELECT p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi, odometer_km
                 FROM tire_inspections WHERE tire_id = ?1 ORDER BY id DESC LIMIT 1",
                params![tire_id],
                |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, i64>(4)?, r.get::<_, f64>(5)?)),
            )
            .optional()?
        {
            tx.execute(
                "UPDATE tires SET p_interior = ?1, p_centro = ?2, p_centro_ext = ?3, p_exterior = ?4, pressure_psi = ?5, last_depth_km = ?6 WHERE id = ?7",
                params![pi, pc, pce, pe, psi, odo, tire_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rotate_tires(&self, req: RotateTiresReq) -> SvcResult<TireRotation> {
        if req.pos_a == req.pos_b {
            return Err(ServiceError::BadRequest("Las posiciones origen y destino deben ser distintas".into()));
        }
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;

        let tire_a: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, serial_code FROM tires WHERE vehicle_id = ?1 AND position_num = ?2 AND status = 'Montada'",
                params![req.vehicle_id, req.pos_a],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let tire_b: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, serial_code FROM tires WHERE vehicle_id = ?1 AND position_num = ?2 AND status = 'Montada'",
                params![req.vehicle_id, req.pos_b],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let (id_a, code_a) = tire_a.ok_or_else(|| ServiceError::NotFound("No hay llanta montada en pos_a".into()))?;
        let summary = if let Some((id_b, code_b)) = tire_b {
            tx.execute("UPDATE tires SET position_num = ?1 WHERE id = ?2", params![req.pos_b, id_a])?;
            tx.execute("UPDATE tires SET position_num = ?1 WHERE id = ?2", params![req.pos_a, id_b])?;
            format!("Pos. {} <-> Pos. {} ({} <-> {})", req.pos_a, req.pos_b, code_a, code_b)
        } else {
            tx.execute("UPDATE tires SET position_num = ?1 WHERE id = ?2", params![req.pos_b, id_a])?;
            format!("Pos. {} -> Pos. {} ({})", req.pos_a, req.pos_b, code_a)
        };

        let now = Self::now_str();
        tx.execute(
            "INSERT INTO tire_rotations (vehicle_id, rotated_at, odometer_km, cost_cop, summary, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                req.vehicle_id, now, req.odometer_km, req.cost_cop.unwrap_or(0),
                summary, req.notes.unwrap_or_else(|| "Rotacion en el mismo vehiculo".into())
            ],
        )?;
        let rot_id = tx.last_insert_rowid();
        tx.commit()?;

        let conn2 = open_conn(&self.db_path)?;
        let rot = conn2.query_row(
            "SELECT id, vehicle_id, rotated_at, odometer_km, cost_cop, summary, notes FROM tire_rotations WHERE id = ?1",
            params![rot_id],
            |r| Ok(TireRotation { id: r.get(0)?, vehicle_id: r.get(1)?, rotated_at: r.get(2)?, odometer_km: r.get(3)?, cost_cop: r.get(4)?, summary: r.get(5)?, notes: r.get(6)? }),
        )?;
        Ok(rot)
    }

    pub fn list_alignments(&self, vehicle_id: Option<i64>) -> SvcResult<Vec<TireAlignment>> {
        let conn = open_conn(&self.db_path)?;
        let sql = if vehicle_id.is_some() {
            "SELECT id, vehicle_id, aligned_at, odometer_km, scope, toe_before, toe_after, camber_before, camber_after, balanced, workshop, cost_cop, notes
             FROM tire_alignments WHERE vehicle_id = ?1 ORDER BY id DESC"
        } else {
            "SELECT id, vehicle_id, aligned_at, odometer_km, scope, toe_before, toe_after, camber_before, camber_after, balanced, workshop, cost_cop, notes
             FROM tire_alignments ORDER BY id DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| {
            Ok(TireAlignment {
                id: r.get(0)?,
                vehicle_id: r.get(1)?,
                aligned_at: r.get(2)?,
                odometer_km: r.get(3)?,
                scope: r.get(4)?,
                toe_before: r.get(5)?,
                toe_after: r.get(6)?,
                camber_before: r.get(7)?,
                camber_after: r.get(8)?,
                balanced: r.get::<_, i64>(9)? != 0,
                workshop: r.get(10)?,
                cost_cop: r.get(11)?,
                notes: r.get(12)?,
            })
        };
        let rows = if let Some(vid) = vehicle_id {
            stmt.query_map(params![vid], mapper)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], mapper)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn create_alignment(&self, req: CreateAlignmentReq) -> SvcResult<TireAlignment> {
        let conn = open_conn(&self.db_path)?;
        conn.execute(
            "INSERT INTO tire_alignments (vehicle_id, aligned_at, odometer_km, scope, toe_before, toe_after, camber_before, camber_after, balanced, workshop, cost_cop, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                req.vehicle_id,
                req.aligned_at.unwrap_or_else(Self::today),
                req.odometer_km,
                req.scope,
                req.toe_before.unwrap_or_default(),
                req.toe_after.unwrap_or_default(),
                req.camber_before.unwrap_or_default(),
                req.camber_after.unwrap_or_default(),
                if req.balanced.unwrap_or(true) { 1 } else { 0 },
                req.workshop,
                req.cost_cop.unwrap_or(0),
                req.notes.unwrap_or_default(),
            ],
        )?;
        let id = conn.last_insert_rowid();
        self.list_alignments(None)?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| ServiceError::NotFound("Alineacion no encontrada".into()))
    }

    // =========================================================================
    // 7. INVENTARIO Y COMPRAS
    // =========================================================================
    pub fn list_inventory(&self) -> SvcResult<InventoryResponse> {
        let conn = open_conn(&self.db_path)?;
        let mut p_stmt = conn.prepare(
            "SELECT id, sku, name, category, warehouse, stock_qty, min_stock, unit_cost_cop, supplier
             FROM parts_inventory ORDER BY id",
        )?;
        let parts = p_stmt
            .query_map([], |r| {
                Ok(Part {
                    id: r.get(0)?,
                    sku: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    warehouse: r.get(4)?,
                    stock_qty: r.get(5)?,
                    min_stock: r.get(6)?,
                    unit_cost_cop: r.get(7)?,
                    supplier: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut m_stmt = conn.prepare(
            "SELECT m.id, m.part_id, p.sku, p.name, m.movement_type, m.quantity, m.unit_cost_cop, m.reference, m.notes, m.created_at
             FROM inventory_movements m JOIN parts_inventory p ON p.id = m.part_id
             ORDER BY m.id DESC LIMIT 50",
        )?;
        let movements = m_stmt
            .query_map([], |r| {
                Ok(InventoryMovement {
                    id: r.get(0)?,
                    part_id: r.get(1)?,
                    sku: r.get(2)?,
                    part_name: r.get(3)?,
                    movement_type: r.get(4)?,
                    quantity: r.get(5)?,
                    unit_cost_cop: r.get(6)?,
                    reference: r.get(7)?,
                    notes: r.get(8)?,
                    created_at: r.get(9)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(InventoryResponse { parts, movements })
    }

    pub fn purchase_part(&self, part_id: i64, req: PurchasePartReq) -> SvcResult<Part> {
        if req.quantity <= 0 {
            return Err(ServiceError::BadRequest("Cantidad de compra invalida".into()));
        }
        let mut conn = open_conn(&self.db_path)?;
        let tx = conn.transaction()?;
        let updated = tx.execute(
            "UPDATE parts_inventory SET stock_qty = stock_qty + ?1, unit_cost_cop = ?2 WHERE id = ?3",
            params![req.quantity, req.unit_cost_cop, part_id],
        )?;
        if updated == 0 {
            return Err(ServiceError::NotFound("Repuesto no encontrado".into()));
        }
        tx.execute(
            "INSERT INTO inventory_movements (part_id, movement_type, quantity, unit_cost_cop, reference, notes)
             VALUES (?1, 'compra', ?2, ?3, ?4, ?5)",
            params![
                part_id,
                req.quantity,
                req.unit_cost_cop,
                req.reference.unwrap_or_else(|| "OC-MANUAL".into()),
                req.notes.unwrap_or_default()
            ],
        )?;
        tx.commit()?;
        self.list_inventory()?
            .parts
            .into_iter()
            .find(|p| p.id == part_id)
            .ok_or_else(|| ServiceError::NotFound("Repuesto no encontrado".into()))
    }

    // =========================================================================
    // 8. VIAJES Y ANTICIPOS
    // =========================================================================
    pub fn list_trips(&self) -> SvcResult<Vec<Trip>> {
        let conn = open_conn(&self.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT t.id, t.code, t.vehicle_id, v.plate, t.driver_id, t.origin, t.destination,
                    t.cargo_desc, t.start_date, t.end_date, t.start_km, t.end_km, t.advance_cop, t.status
             FROM trips t JOIN vehicles v ON v.id = t.vehicle_id ORDER BY t.id DESC",
        )?;
        let mut trips: Vec<Trip> = stmt
            .query_map([], |r| {
                Ok(Trip {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    vehicle_id: r.get(2)?,
                    plate: r.get(3)?,
                    driver_id: r.get(4)?,
                    origin: r.get(5)?,
                    destination: r.get(6)?,
                    cargo_desc: r.get(7)?,
                    start_date: r.get(8)?,
                    end_date: r.get(9)?,
                    start_km: r.get(10)?,
                    end_km: r.get(11)?,
                    advance_cop: r.get(12)?,
                    status: r.get(13)?,
                    total_expenses_cop: 0,
                    balance_cop: 0,
                    expenses: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut exp_stmt = conn.prepare(
            "SELECT id, trip_id, category, description, amount_cop, expense_date
             FROM trip_expenses WHERE trip_id = ?1 ORDER BY expense_date",
        )?;
        for trip in &mut trips {
            trip.expenses = exp_stmt
                .query_map(params![trip.id], |r| {
                    Ok(TripExpense {
                        id: r.get(0)?,
                        trip_id: r.get(1)?,
                        category: r.get(2)?,
                        description: r.get(3)?,
                        amount_cop: r.get(4)?,
                        expense_date: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            trip.total_expenses_cop = trip.expenses.iter().map(|e| e.amount_cop).sum();
            trip.balance_cop = trip.advance_cop - trip.total_expenses_cop;
        }
        Ok(trips)
    }

    pub fn create_trip(&self, req: CreateTripReq) -> SvcResult<Trip> {
        let conn = open_conn(&self.db_path)?;
        let (odo, drv): (f64, Option<i64>) = conn
            .query_row(
                "SELECT odometer_km, driver_id FROM vehicles WHERE id = ?1",
                params![req.vehicle_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Vehiculo no encontrado".into()))?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM trips", [], |r| r.get(0))?;
        let code = format!("VJ-2026-{:03}", count + 41);

        conn.execute(
            "INSERT INTO trips (code, vehicle_id, driver_id, origin, destination, cargo_desc, start_date, start_km, advance_cop, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'en_ruta')",
            params![
                code,
                req.vehicle_id,
                req.driver_id.or(drv),
                req.origin,
                req.destination,
                req.cargo_desc.unwrap_or_else(|| "Carga general".into()),
                req.start_date.unwrap_or_else(Self::today),
                odo,
                req.advance_cop.unwrap_or(0)
            ],
        )?;
        let id = conn.last_insert_rowid();
        self.list_trips()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| ServiceError::NotFound("Viaje no encontrado".into()))
    }

    pub fn add_trip_expense(&self, trip_id: i64, req: CreateTripExpenseReq) -> SvcResult<TripExpense> {
        let conn = open_conn(&self.db_path)?;
        let status: String = conn
            .query_row("SELECT status FROM trips WHERE id = ?1", params![trip_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Viaje no encontrado".into()))?;
        if status == "liquidado" {
            return Err(ServiceError::BadRequest("No se pueden registrar gastos en un viaje liquidado".into()));
        }
        conn.execute(
            "INSERT INTO trip_expenses (trip_id, category, description, amount_cop, expense_date)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                trip_id,
                req.category,
                req.description,
                req.amount_cop,
                req.expense_date.unwrap_or_else(Self::today)
            ],
        )?;
        let id = conn.last_insert_rowid();
        let exp = conn.query_row(
            "SELECT id, trip_id, category, description, amount_cop, expense_date FROM trip_expenses WHERE id = ?1",
            params![id],
            |r| Ok(TripExpense { id: r.get(0)?, trip_id: r.get(1)?, category: r.get(2)?, description: r.get(3)?, amount_cop: r.get(4)?, expense_date: r.get(5)? }),
        )?;
        Ok(exp)
    }

    pub fn settle_trip(&self, trip_id: i64, req: SettleTripReq) -> SvcResult<Trip> {
        let conn = open_conn(&self.db_path)?;
        let start_km: f64 = conn
            .query_row("SELECT start_km FROM trips WHERE id = ?1", params![trip_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| ServiceError::NotFound("Viaje no encontrado".into()))?;
        conn.execute(
            "UPDATE trips SET status = 'liquidado', end_date = ?1, end_km = ?2 WHERE id = ?3",
            params![Self::today(), req.end_km.unwrap_or(start_km), trip_id],
        )?;
        self.list_trips()?
            .into_iter()
            .find(|t| t.id == trip_id)
            .ok_or_else(|| ServiceError::NotFound("Viaje no encontrado".into()))
    }
}
