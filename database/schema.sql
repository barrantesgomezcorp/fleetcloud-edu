-- ============================================================================
-- FleetCloud Edu (Rust + SQLite) - Esquema Relacional de Gestión de Flotas
-- Incluye 17 tablas normalizadas con soporte nativo para módulo de Llantas
-- (4 surcos, montaje/desmontaje, rotaciones, alineaciones y CPkm).
-- ============================================================================

PRAGMA foreign_keys = ON;

-- 1. USUARIOS Y ROLES (RBAC)
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL CHECK (role IN ('admin', 'taller', 'conductor')),
    license_number TEXT,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 2. VEHÍCULOS / ACTIVOS DE FLOTA
CREATE TABLE IF NOT EXISTS vehicles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    plate TEXT NOT NULL UNIQUE,
    code TEXT NOT NULL UNIQUE,
    brand TEXT NOT NULL,
    model TEXT NOT NULL,
    year INTEGER NOT NULL,
    vehicle_type TEXT NOT NULL,
    axle_config TEXT NOT NULL DEFAULT '4x2',
    odometer_km REAL NOT NULL DEFAULT 0,
    horometer_hrs INTEGER NOT NULL DEFAULT 0,
    expected_km_per_gal REAL NOT NULL DEFAULT 12.0,
    target_psi INTEGER NOT NULL DEFAULT 105,
    primary_group TEXT NOT NULL DEFAULT 'NACIONAL',
    secondary_group TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    cost_center TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'operativo' CHECK (status IN ('operativo', 'en_taller', 'inactivo')),
    driver_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 3. DOCUMENTACIÓN VEHICULAR (SOAT, RTM, Pólizas)
CREATE TABLE IF NOT EXISTS vehicle_documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    doc_type TEXT NOT NULL CHECK (doc_type IN ('SOAT', 'RTM', 'Poliza', 'Tarjeta_Operacion')),
    doc_number TEXT NOT NULL,
    provider TEXT NOT NULL,
    issue_date TEXT NOT NULL,
    expiry_date TEXT NOT NULL,
    cost_cop INTEGER NOT NULL DEFAULT 0
);

-- 4. PLANES DE MANTENIMIENTO PREVENTIVO
CREATE TABLE IF NOT EXISTS preventive_plans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    interval_km REAL NOT NULL,
    interval_days INTEGER NOT NULL DEFAULT 180,
    last_done_km REAL NOT NULL DEFAULT 0,
    last_done_date TEXT NOT NULL,
    estimated_cost_cop INTEGER NOT NULL DEFAULT 0
);

-- 5. INVENTARIO DE REPUESTOS
CREATE TABLE IF NOT EXISTS parts_inventory (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sku TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    warehouse TEXT NOT NULL DEFAULT 'Bodega Principal',
    stock_qty INTEGER NOT NULL DEFAULT 0,
    min_stock INTEGER NOT NULL DEFAULT 5,
    unit_cost_cop INTEGER NOT NULL DEFAULT 0,
    supplier TEXT NOT NULL
);

-- 6. CHECKLISTS PREOPERACIONALES
CREATE TABLE IF NOT EXISTS checklists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    driver_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    inspected_at TEXT NOT NULL DEFAULT (datetime('now')),
    odometer_km REAL NOT NULL,
    total_items INTEGER NOT NULL DEFAULT 0,
    failed_items INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL CHECK (status IN ('aprobado', 'con_hallazgos')),
    notes TEXT NOT NULL DEFAULT ''
);

-- 7. ÓRDENES DE TRABAJO (OT)
CREATE TABLE IF NOT EXISTS work_orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT NOT NULL UNIQUE,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    plan_id INTEGER REFERENCES preventive_plans(id) ON DELETE SET NULL,
    checklist_id INTEGER REFERENCES checklists(id) ON DELETE SET NULL,
    wo_type TEXT NOT NULL CHECK (wo_type IN ('preventivo', 'correctivo')),
    workshop_type TEXT NOT NULL DEFAULT 'interno' CHECK (workshop_type IN ('interno', 'externo')),
    provider_name TEXT NOT NULL DEFAULT 'Taller Propio',
    description TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'abierta' CHECK (status IN ('abierta', 'en_proceso', 'cerrada')),
    priority TEXT NOT NULL DEFAULT 'media' CHECK (priority IN ('alta', 'media', 'baja')),
    odometer_km REAL NOT NULL DEFAULT 0,
    labor_cost_cop INTEGER NOT NULL DEFAULT 0,
    parts_cost_cop INTEGER NOT NULL DEFAULT 0,
    opened_at TEXT NOT NULL DEFAULT (datetime('now')),
    closed_at TEXT
);

-- 8. ÍTEMS DE CHECKLIST
CREATE TABLE IF NOT EXISTS checklist_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    checklist_id INTEGER NOT NULL REFERENCES checklists(id) ON DELETE CASCADE,
    category TEXT NOT NULL,
    item_name TEXT NOT NULL,
    result TEXT NOT NULL CHECK (result IN ('ok', 'observacion', 'critico')),
    comment TEXT NOT NULL DEFAULT '',
    work_order_id INTEGER REFERENCES work_orders(id) ON DELETE SET NULL
);

-- 9. CONSUMO DE REPUESTOS EN OT
CREATE TABLE IF NOT EXISTS work_order_parts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    work_order_id INTEGER NOT NULL REFERENCES work_orders(id) ON DELETE CASCADE,
    part_id INTEGER NOT NULL REFERENCES parts_inventory(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_cost_cop INTEGER NOT NULL
);

-- 10. KARDEX DE INVENTARIO
CREATE TABLE IF NOT EXISTS inventory_movements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    part_id INTEGER NOT NULL REFERENCES parts_inventory(id) ON DELETE CASCADE,
    movement_type TEXT NOT NULL CHECK (movement_type IN ('compra', 'consumo_ot', 'ajuste')),
    quantity INTEGER NOT NULL,
    unit_cost_cop INTEGER NOT NULL,
    reference TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 11. REGISTROS DE COMBUSTIBLE
CREATE TABLE IF NOT EXISTS fuel_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    driver_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    log_date TEXT NOT NULL,
    odometer_km REAL NOT NULL,
    gallons REAL NOT NULL CHECK (gallons > 0),
    price_per_gal_cop INTEGER NOT NULL,
    total_cost_cop INTEGER NOT NULL,
    station TEXT NOT NULL,
    full_tank INTEGER NOT NULL DEFAULT 1,
    km_traveled REAL NOT NULL DEFAULT 0,
    km_per_gal REAL NOT NULL DEFAULT 0,
    anomaly_flag INTEGER NOT NULL DEFAULT 0
);

-- 12. NEUMÁTICOS / LLANTAS (Soporte 4 surcos + Vida VN/R1/R2/R3 + Repuesto + Banda)
CREATE TABLE IF NOT EXISTS tires (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    serial_code TEXT NOT NULL UNIQUE,
    vehicle_id INTEGER REFERENCES vehicles(id) ON DELETE SET NULL,
    position_num INTEGER, -- 1..11 (NULL si está en bodega/reencauche/baja)
    is_spare INTEGER NOT NULL DEFAULT 0, -- 1 = Montada como Repuesto (excluida del KPI al piso)
    location_name TEXT NOT NULL DEFAULT 'Montada',
    brand TEXT NOT NULL,
    model TEXT NOT NULL,
    size TEXT NOT NULL,
    vida_code TEXT NOT NULL DEFAULT 'VN', -- VN, R1, R2, R3
    retread_band TEXT NOT NULL DEFAULT '',
    retread_band_ref TEXT NOT NULL DEFAULT '',
    position_type TEXT NOT NULL DEFAULT '', -- Direccional (Steer), Tracción (Drive), Trailer, All Position
    dot_code TEXT NOT NULL DEFAULT '',
    orig_depth_mm REAL NOT NULL DEFAULT 18.0,
    p_interior REAL NOT NULL,
    p_centro REAL NOT NULL,
    p_centro_ext REAL NOT NULL,
    p_exterior REAL NOT NULL,
    pressure_psi INTEGER NOT NULL DEFAULT 105,
    mount_date TEXT,
    mount_km REAL NOT NULL DEFAULT 0,
    last_depth_date TEXT,
    last_depth_km REAL NOT NULL DEFAULT 0,
    km_total_prior REAL NOT NULL DEFAULT 0,
    purchase_cost_cop INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'Montada' CHECK (status IN ('Montada', 'Montada_Repuesto', 'Bodega', 'Reencauche', 'Reparacion', 'Fin_de_Vida'))
);

-- 13. INSPECCIONES DE NEUMÁTICOS (4 surcos + Presión + Tipo + Auditoría)
CREATE TABLE IF NOT EXISTS tire_inspections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tire_id INTEGER NOT NULL REFERENCES tires(id) ON DELETE CASCADE,
    vehicle_id INTEGER REFERENCES vehicles(id) ON DELETE SET NULL,
    position_num INTEGER,
    inspected_at TEXT NOT NULL DEFAULT (datetime('now')),
    odometer_km REAL NOT NULL,
    km_recorrido REAL NOT NULL DEFAULT 0,
    p_interior REAL NOT NULL,
    p_centro REAL NOT NULL,
    p_centro_ext REAL NOT NULL,
    p_exterior REAL NOT NULL,
    pressure_psi INTEGER NOT NULL,
    inspection_type TEXT NOT NULL DEFAULT 'Inspeccion periodica',
    condition_status TEXT NOT NULL DEFAULT 'Normal',
    obs_depth TEXT NOT NULL DEFAULT '',
    obs_pressure TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL DEFAULT 'Carlos Ramirez'
);

-- 14. HISTORIAL DE ROTACIONES DE NEUMÁTICOS
CREATE TABLE IF NOT EXISTS tire_rotations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    rotated_at TEXT NOT NULL DEFAULT (datetime('now')),
    odometer_km REAL NOT NULL,
    cost_cop INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT ''
);

-- 15. ALINEACIONES Y BALANCEO POR EJE
CREATE TABLE IF NOT EXISTS tire_alignments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    aligned_at TEXT NOT NULL,
    odometer_km REAL NOT NULL,
    scope TEXT NOT NULL,
    toe_before TEXT NOT NULL DEFAULT '',
    toe_after TEXT NOT NULL DEFAULT '',
    camber_before TEXT NOT NULL DEFAULT '',
    camber_after TEXT NOT NULL DEFAULT '',
    balanced INTEGER NOT NULL DEFAULT 1,
    workshop TEXT NOT NULL,
    cost_cop INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT ''
);

-- 16. VIAJES Y DESPACHOS
CREATE TABLE IF NOT EXISTS trips (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT NOT NULL UNIQUE,
    vehicle_id INTEGER NOT NULL REFERENCES vehicles(id) ON DELETE CASCADE,
    driver_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    cargo_desc TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    start_km REAL NOT NULL DEFAULT 0,
    end_km REAL,
    advance_cop INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'programado' CHECK (status IN ('programado', 'en_ruta', 'liquidado'))
);

-- 17. GASTOS / LEGALIZACIÓN DE ANTICIPOS POR VIAJE
CREATE TABLE IF NOT EXISTS trip_expenses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trip_id INTEGER NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    category TEXT NOT NULL CHECK (category IN ('peaje', 'viaticos', 'combustible', 'cargue', 'otro')),
    description TEXT NOT NULL,
    amount_cop INTEGER NOT NULL CHECK (amount_cop >= 0),
    expense_date TEXT NOT NULL
);

-- 18. HISTORIAL DE TODAS LAS VIDAS DE LLANTAS (Mapeado a InfoGeneralLlantas_todas_las_vidas)
CREATE TABLE IF NOT EXISTS tire_lives (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tire_id INTEGER REFERENCES tires(id) ON DELETE CASCADE,
    serial_code TEXT NOT NULL,
    vida_code TEXT NOT NULL, -- VN, R1, R2, R3
    is_current_life INTEGER NOT NULL DEFAULT 0,
    retread_band TEXT NOT NULL DEFAULT '',
    retread_band_ref TEXT NOT NULL DEFAULT '',
    supplier TEXT NOT NULL DEFAULT '',
    purchase_date TEXT,
    orig_depth_mm REAL NOT NULL DEFAULT 18.0,
    min_depth_mm REAL NOT NULL DEFAULT 3.0,
    lowest_depth_mm REAL NOT NULL DEFAULT 18.0,
    total_cost_cop REAL NOT NULL DEFAULT 0,
    km_recorrido REAL NOT NULL DEFAULT 0,
    cpkm_prop REAL NOT NULL DEFAULT 0,
    cpkm_real REAL NOT NULL DEFAULT 0,
    cpkm_gestion REAL NOT NULL DEFAULT 0,
    position_type TEXT NOT NULL DEFAULT '',
    regrooved INTEGER NOT NULL DEFAULT 0,
    regrooved_mm REAL NOT NULL DEFAULT 0,
    end_life_reason TEXT NOT NULL DEFAULT '',
    end_life_date TEXT
);

-- 19. PILA DE DESECHO / LLANTAS DESCARTADAS (Mapeado a InfoLlantasDescartadas)
CREATE TABLE IF NOT EXISTS tire_scrap_pile (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tire_id INTEGER REFERENCES tires(id) ON DELETE SET NULL,
    serial_code TEXT NOT NULL,
    retread_count INTEGER NOT NULL DEFAULT 0,
    brand TEXT NOT NULL,
    model TEXT NOT NULL,
    size TEXT NOT NULL,
    retread_band TEXT NOT NULL DEFAULT '',
    discard_date TEXT NOT NULL,
    discard_reason TEXT NOT NULL,
    remaining_value_cop REAL NOT NULL DEFAULT 0,
    last_depth_mm REAL,
    last_depth_date TEXT,
    last_pressure_psi REAL,
    last_vehicle_plate TEXT NOT NULL DEFAULT '',
    last_position_num INTEGER,
    last_dismount_date TEXT,
    cpkm_gestion REAL NOT NULL DEFAULT 0,
    cpkm_gestion_avg REAL NOT NULL DEFAULT 0,
    distance_life_km REAL NOT NULL DEFAULT 0,
    distance_total_km REAL NOT NULL DEFAULT 0,
    created_by TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_docs_vehicle ON vehicle_documents(vehicle_id, expiry_date);
CREATE INDEX IF NOT EXISTS idx_wo_vehicle_status ON work_orders(vehicle_id, status);
CREATE INDEX IF NOT EXISTS idx_fuel_vehicle_date ON fuel_logs(vehicle_id, log_date);
CREATE INDEX IF NOT EXISTS idx_tires_vehicle ON tires(vehicle_id, position_num);
CREATE INDEX IF NOT EXISTS idx_tires_status_spare ON tires(status, is_spare, vida_code);
CREATE INDEX IF NOT EXISTS idx_tire_lives_code ON tire_lives(serial_code, vida_code);
CREATE INDEX IF NOT EXISTS idx_scrap_reason ON tire_scrap_pile(discard_reason, discard_date);
CREATE INDEX IF NOT EXISTS idx_tire_insp_tire ON tire_inspections(tire_id, inspected_at);
CREATE INDEX IF NOT EXISTS idx_trips_status ON trips(status);

-- VISTA KPI: PORCENTAJE DE REENCAUCHE AL PISO (EXCLUYENDO REPUESTOS) POR TIPO DE VEHÍCULO
CREATE VIEW IF NOT EXISTS v_kpi_reencauche_al_piso AS
SELECT
    v.vehicle_type,
    COUNT(DISTINCT v.id) AS total_vehiculos,
    COUNT(t.id) AS llantas_al_piso,
    SUM(CASE WHEN UPPER(t.vida_code) = 'VN' THEN 1 ELSE 0 END) AS llantas_nuevas_vn,
    SUM(CASE WHEN UPPER(t.vida_code) <> 'VN' THEN 1 ELSE 0 END) AS llantas_reencauchadas,
    ROUND(
        100.0 * SUM(CASE WHEN UPPER(t.vida_code) <> 'VN' THEN 1 ELSE 0 END) / NULLIF(COUNT(t.id), 0),
        2
    ) AS porcentaje_reencauche
FROM tires t
JOIN vehicles v ON v.id = t.vehicle_id
WHERE t.status = 'Montada'
  AND t.is_spare = 0
  AND t.position_num IS NOT NULL
  AND NOT (v.axle_config = '6x4' AND t.position_num = 11)
  AND NOT (v.axle_config = '4x2' AND t.position_num = 7)
GROUP BY v.vehicle_type;

-- VISTA KPI: ÍNDICE DE REENCAUCHABILIDAD (DISPOSICIÓN FINAL / PILA DE DESECHO)
-- I_Reen = ((N_nuev*0) + (N_1er*1) + (N_2do*2) + (N_3er*3) + ...) / T_neum
CREATE VIEW IF NOT EXISTS v_kpi_indice_reencauchabilidad AS
SELECT
    brand,
    size,
    COUNT(*) AS total_descartadas,
    SUM(CASE WHEN retread_count = 0 THEN 1 ELSE 0 END) AS n_nuevas_0,
    SUM(CASE WHEN retread_count = 1 THEN 1 ELSE 0 END) AS n_1er_reenc,
    SUM(CASE WHEN retread_count = 2 THEN 1 ELSE 0 END) AS n_2do_reenc,
    SUM(CASE WHEN retread_count >= 3 THEN 1 ELSE 0 END) AS n_3er_o_mas,
    SUM(retread_count) AS total_reencauches_logrados,
    ROUND(1.0 * SUM(retread_count) / NULLIF(COUNT(*), 0), 4) AS indice_reencauchabilidad,
    ROUND(SUM(remaining_value_cop), 0) AS remanente_perdido_cop
FROM tire_scrap_pile
GROUP BY brand, size;
