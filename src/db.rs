use rusqlite::{Connection, Result};
use std::path::Path;

const SCHEMA_SQL: &str = include_str!("../database/schema.sql");

/// Abre una conexión SQLite activando llaves foráneas.
pub fn open_conn(db_path: &Path) -> Result<Connection> {
    let conn = Connection::open(db_path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(conn)
}

/// Inicializa el esquema de 17 tablas y carga datos educativos de ejemplo si está vacía.
pub fn init_and_seed(db_path: &Path, reset: bool) -> Result<()> {
    if reset && db_path.exists() {
        let _ = std::fs::remove_file(db_path);
    }
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let conn = open_conn(db_path)?;
    conn.execute_batch(SCHEMA_SQL)?;

    let user_count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if user_count > 0 {
        return Ok(());
    }

    conn.execute_batch(
        r#"
        -- 1. Usuarios
        INSERT INTO users (name, email, role, license_number) VALUES
          ('Laura Mendoza',  'laura.mendoza@fleetcloud.edu',  'admin',     NULL),
          ('Carlos Ramirez', 'carlos.ramirez@fleetcloud.edu', 'taller',    NULL),
          ('Andres Gomez',   'andres.gomez@fleetcloud.edu',   'conductor', 'C3-80451230'),
          ('Jorge Castano',  'jorge.castano@fleetcloud.edu',  'conductor', 'C2-71984321'),
          ('Diana Morales',  'diana.morales@fleetcloud.edu',  'conductor', 'C2-52901442'),
          ('Hernan Ospina',  'hernan.ospina@fleetcloud.edu',  'conductor', 'C3-10184421');

        -- 2. Vehículos
        INSERT INTO vehicles (plate, code, brand, model, year, vehicle_type, axle_config, odometer_km, horometer_hrs, expected_km_per_gal, target_psi, status, driver_id) VALUES
          ('FLT-501', 'VH-001', 'Kenworth',      'T800 Tracto',   2022, 'Tractocamion', '6x4', 366003.5, 4120, 7.8,  105, 'operativo', 3),
          ('FLT-204', 'VH-002', 'Hino',          'FC9J Furgon',   2021, 'Furgon',       '4x2', 142850.0, 3290, 13.2, 95,  'operativo', 5),
          ('FLT-309', 'VH-003', 'Chevrolet',     'NQR Reward',    2023, 'Camion',       '4x2', 96400.0,  2180, 14.5, 90,  'en_taller', 4),
          ('FLT-412', 'VH-004', 'International', 'HV607 Volqueta',2020, 'Volqueta',     '6x4', 215600.0, 5400, 7.2,  105, 'operativo', 6),
          ('FLT-518', 'VH-005', 'Toyota',        'Hilux 4x4',     2024, 'Camioneta',    '4x2', 41200.0,  890,  28.0, 45,  'operativo', 4),
          ('FLT-620', 'VH-006', 'Mercedes-Benz', 'Atego 1726',    2022, 'Camion',       '4x2', 118900.0, 2760, 11.8, 100, 'operativo', 3);

        -- 3. Documentos
        INSERT INTO vehicle_documents (vehicle_id, doc_type, doc_number, provider, issue_date, expiry_date, cost_cop) VALUES
          (1, 'SOAT', 'SOAT-992841', 'Seguros Bolivar', '2025-12-28', '2026-12-28', 1420000),
          (1, 'RTM',  'RTM-441022',  'CDA Norte',       '2026-04-10', '2027-04-10', 485000),
          (2, 'RTM',  'RTM-210444',  'CDA Fontibon',    '2025-12-22', '2026-12-22', 345000),
          (3, 'SOAT', 'SOAT-884120', 'AXA Colpatria',   '2025-12-01', '2026-12-01', 980000),
          (4, 'Tarjeta_Operacion', 'TO-900412', 'MinTransporte', '2025-01-10', '2026-12-10', 290000);

        -- 4. Planes Preventivos
        INSERT INTO preventive_plans (vehicle_id, name, interval_km, interval_days, last_done_km, last_done_date, estimated_cost_cop) VALUES
          (1, 'Cambio de aceite motor + filtros (15W40)', 15000, 120, 352500, '2026-09-18', 1450000),
          (1, 'Mantenimiento sistema de frenos de aire',  30000, 180, 333000, '2026-06-05', 2200000),
          (2, 'Cambio de aceite y revision suspension',   10000, 120, 134000, '2026-10-02', 780000),
          (3, 'Servicio preventivo 10,000 km',            10000, 90,  86000,  '2026-09-01', 890000);

        -- 5. Inventario de Repuestos
        INSERT INTO parts_inventory (sku, name, category, warehouse, stock_qty, min_stock, unit_cost_cop, supplier) VALUES
          ('FLT-ACE-01', 'Filtro de aceite Cummins ISX',          'Filtros',     'Bodega Principal', 8,  5,  95000,  'Distribuidora Diesel SAS'),
          ('ACE-15W40',  'Aceite Mobil Delvac 15W-40 (Galon)',    'Lubricantes', 'Bodega Principal', 24, 15, 78000,  'Lubricantes Andinos'),
          ('FRN-PAS-02', 'Juego pastillas freno delantero NQR',   'Frenos',      'Bodega Principal', 3,  4,  320000, 'Frenos Colombia Ltda'),
          ('FLT-COM-03', 'Filtro separador combustible Racor',    'Filtros',     'Bodega Principal', 11, 5,  115000, 'Distribuidora Diesel SAS'),
          ('COR-ALT-04', 'Correa alternador reforzada',           'Motor',       'Bodega Taller',    2,  4,  145000, 'Repuestos Carga Pesada');

        -- 6. Checklists
        INSERT INTO checklists (vehicle_id, driver_id, inspected_at, odometer_km, total_items, failed_items, status, notes) VALUES
          (3, 4, '2026-12-13 06:15:00', 96400, 2, 1, 'con_hallazgos', 'Ruido metalico al frenar');

        -- 7. Ordenes de Trabajo
        INSERT INTO work_orders (code, vehicle_id, plan_id, checklist_id, wo_type, workshop_type, provider_name, description, status, priority, odometer_km, labor_cost_cop, parts_cost_cop, opened_at) VALUES
          ('OT-2026-001', 3, NULL, 1, 'correctivo', 'interno', 'Taller Propio', 'Reemplazo de pastillas de freno delanteras', 'en_proceso', 'alta', 96400, 420000, 320000, '2026-12-13 08:00:00'),
          ('OT-2026-002', 1, 2, NULL, 'preventivo', 'externo', 'Servifrenos Diesel', 'Mantenimiento sistema de frenos de aire', 'abierta', 'alta', 366003.5, 650000, 0, '2026-12-14 09:30:00');

        INSERT INTO checklist_items (checklist_id, category, item_name, result, comment, work_order_id) VALUES
          (1, 'Luces y Senales', 'Faros y direccionales', 'ok', '', NULL),
          (1, 'Frenos', 'Pastillas delanteras', 'critico', 'Desgaste severo', 1);

        INSERT INTO work_order_parts (work_order_id, part_id, quantity, unit_cost_cop) VALUES
          (1, 3, 1, 320000);

        INSERT INTO inventory_movements (part_id, movement_type, quantity, unit_cost_cop, reference, notes, created_at) VALUES
          (1, 'compra', 10, 95000, 'OC-2026-101', 'Reposicion filtros', '2026-10-01 10:00:00'),
          (3, 'consumo_ot', -1, 320000, 'OT-2026-001', 'Instalacion en FLT-309', '2026-12-13 09:10:00');

        -- 8. Combustible
        INSERT INTO fuel_logs (vehicle_id, driver_id, log_date, odometer_km, gallons, price_per_gal_cop, total_cost_cop, station, full_tank, km_traveled, km_per_gal, anomaly_flag) VALUES
          (1, 3, '2026-12-04', 365323.5, 96.5,  10900, 1051850, 'EDS Primax Honda',  1, 770.0, 7.98,  0),
          (1, 3, '2026-12-12', 366003.5, 112.0, 10900, 1220800, 'EDS Biomax Siberia', 1, 680.0, 6.07,  1),
          (2, 5, '2026-12-11', 142850.0, 56.0,  10900, 610400,  'EDS Terpel Calle 13',1, 750.0, 13.39, 0);

        -- 9. Llantas (4 surcos + Bodega)
        INSERT INTO tires (serial_code, vehicle_id, position_num, brand, model, size, vida_code, orig_depth_mm, p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi, mount_date, mount_km, last_depth_date, last_depth_km, km_total_prior, purchase_cost_cop, status) VALUES
          ('7315095',  1, 1,  'MICHELIN',    'XZE2',     '385/65R22.5', 'VN', 16.0, 11.0, 12.0, 12.0, 11.0, 108, '2026-09-17', 334549.6, '2026-12-10', 363243.8, 0,     1257807, 'Montada'),
          ('7316095',  1, 2,  'MICHELIN',    'XZE2',     '385/65R22.5', 'VN', 16.0, 12.0, 13.0, 12.0, 9.0,  106, '2026-09-17', 334549.6, '2026-12-10', 363243.8, 0,     1257807, 'Montada'),
          ('67080125', 1, 3,  'BRIDGESTONE', 'M726',     '295/80R22.5', 'VN', 21.0, 8.0,  5.0,  5.0,  7.0,  102, '2025-12-17', 252010.2, '2026-12-10', 363243.8, 0,     1213295, 'Montada'),
          ('67030125', 1, 8,  'BRIDGESTONE', 'M726',     '295/80R22.5', 'VN', 21.0, 7.0,  2.0,  5.0,  7.0,  86,  '2025-12-17', 252010.2, '2026-12-10', 363243.8, 0,     1213295, 'Montada'),
          ('8801001',  NULL, NULL, 'GOODYEAR','KMAX D',  '295/80R22.5', 'VN', 21.0, 21.0, 21.0, 21.0, 21.0, 105, NULL,         0,        '2026-12-01', 0,        0,     1390000, 'Bodega'),
          ('8801003',  NULL, NULL, 'BRIDGESTONE','M726', '295/80R22.5', 'R1', 19.0, 19.0, 19.0, 19.0, 19.0, 105, NULL,         0,        '2026-12-05', 0,        78500, 740000,  'Bodega');

        INSERT INTO tire_inspections (tire_id, vehicle_id, position_num, inspected_at, odometer_km, km_recorrido, p_interior, p_centro, p_centro_ext, p_exterior, pressure_psi, inspection_type, condition_status, obs_depth, created_by) VALUES
          (1, 1, 1, '2026-12-10 10:04', 363243.8, 28694.2,  11.0, 12.0, 12.0, 11.0, 108, 'Inspeccion periodica', 'Normal', 'Desgaste parejo', 'Laura Mendoza'),
          (2, 1, 2, '2026-12-10 10:04', 363243.8, 28694.2,  12.0, 13.0, 12.0, 9.0,  106, 'Inspeccion periodica', 'Desgaste hombro exterior', 'Diferencia 3mm, alinear', 'Laura Mendoza'),
          (4, 1, 8, '2026-12-10 10:04', 363243.8, 111233.6, 7.0,  2.0,  5.0,  7.0,  86,  'Inspeccion periodica', 'Labrado critico', 'Programar desmontaje', 'Laura Mendoza');

        INSERT INTO tire_rotations (vehicle_id, rotated_at, odometer_km, cost_cop, summary, notes) VALUES
          (1, '2026-10-05 14:20', 345100.0, 120000, 'Pos. 3 <-> Pos. 6', 'Rotacion preventiva eje 2');

        INSERT INTO tire_alignments (vehicle_id, aligned_at, odometer_km, scope, toe_before, toe_after, camber_before, camber_after, balanced, workshop, cost_cop, notes) VALUES
          (1, '2026-08-18', 318400.0, 'Eje 1 (Direccional) + Ejes 2 y 3 (Tandem)', '+4.2 mm', '+0.8 mm', '-1.1 deg', '-0.2 deg', 1, 'Serviteca Pesados Calle 13', 340000, 'Alineacion general y balanceo');

        -- 10. Viajes y Anticipos
        INSERT INTO trips (code, vehicle_id, driver_id, origin, destination, cargo_desc, start_date, start_km, advance_cop, status) VALUES
          ('VJ-2026-041', 1, 3, 'Bogota', 'Medellin', 'Maquinaria industrial - 28 Ton', '2026-12-11', 365500, 1450000, 'en_ruta');

        INSERT INTO trip_expenses (trip_id, category, description, amount_cop, expense_date) VALUES
          (1, 'peaje',    'Peajes corredor Bogota - Medellin', 412000, '2026-12-11'),
          (1, 'viaticos', 'Alimentacion y hospedaje (2 dias)', 240000, '2026-12-12');
        "#,
    )?;

    Ok(())
}
