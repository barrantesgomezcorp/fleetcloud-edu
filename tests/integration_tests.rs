use fleetcloud_edu::db::init_and_seed;
use fleetcloud_edu::models::*;
use fleetcloud_edu::service::FleetService;
use tempfile::TempDir;

fn setup() -> (TempDir, FleetService) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test_fleet.db");
    init_and_seed(&db_path, true).unwrap();
    (dir, FleetService::new(db_path))
}

#[test]
fn test_dashboard_kpis_and_alerts() {
    let (_dir, svc) = setup();
    let dash = svc.get_dashboard().unwrap();
    assert_eq!(dash.kpis.total_vehicles, 6);
    assert!(dash.kpis.alerts_count >= 5);
    let modules: Vec<&str> = dash.alerts.iter().map(|a| a.module.as_str()).collect();
    assert!(modules.contains(&"Documentacion"));
    assert!(modules.contains(&"Mantenimiento"));
    assert!(modules.contains(&"Neumaticos"));
    assert!(modules.contains(&"Inventario"));
    assert!(modules.contains(&"Combustible"));
}

#[test]
fn test_all_six_tire_movements_and_cpkm() {
    let (_dir, svc) = setup();

    // 1. Montar llanta 5 (8801001 de Bodega) en posición vacía 5 del vehículo 1
    let mounted = svc
        .mount_tire(MountTireReq {
            tire_id: 5,
            vehicle_id: 1,
            position_num: 5,
            odometer_km: 366003.5,
            pressure_psi: Some(105),
            notes: Some("Montaje prueba".into()),
        })
        .unwrap();
    assert_eq!(mounted.status, "Montada");
    assert_eq!(mounted.position_num, Some(5));

    // 2. Inspeccionar 4 surcos (Ext/Cen/CExt/Int)
    let insp = svc
        .inspect_tire(InspectTireReq {
            tire_id: 5,
            odometer_km: 376003.5, // +10,000 km
            p_interior: 18.0,
            p_centro: 17.0,
            p_centro_ext: 17.5,
            p_exterior: 16.0, // Más baja = 16.0 -> 5mm gastados de 21mm orig
            pressure_psi: 103,
            condition_status: Some("Desgaste hombro exterior".into()),
            obs_depth: Some("Prueba 4 surcos".into()),
            obs_pressure: None,
        })
        .unwrap();
    assert_eq!(insp.p_exterior, 16.0);

    // Verificar métricas CPkm recalculadas en Rust
    let tire_after = svc.list_tires(Some(1)).unwrap().into_iter().find(|t| t.id == 5).unwrap();
    assert_eq!(tire_after.prof_mas_baja, 16.0);
    assert_eq!(tire_after.mm_gastados, 5.0);
    assert!(tire_after.cpkm_proporcional > 0.0);
    assert!(tire_after.cpkm_real > 0.0);

    // 3. Modificar inspección existente y verificar sincronización a la llanta
    let edited = svc
        .update_inspection(
            insp.id,
            UpdateInspectionReq {
                p_interior: 18.0,
                p_centro: 18.0,
                p_centro_ext: 18.0,
                p_exterior: 18.0,
                pressure_psi: 105,
                odometer_km: 376003.5,
                obs_depth: Some("Correccion digitacion".into()),
                obs_pressure: None,
            },
        )
        .unwrap();
    assert_eq!(edited.p_exterior, 18.0);
    let tire_synced = svc.list_tires(Some(1)).unwrap().into_iter().find(|t| t.id == 5).unwrap();
    assert_eq!(tire_synced.prof_mas_baja, 18.0);

    // 4. Rotar posición 5 <-> posición 3 en vehículo 1
    let rot = svc
        .rotate_tires(RotateTiresReq {
            vehicle_id: 1,
            pos_a: 5,
            pos_b: 3,
            odometer_km: 376500.0,
            cost_cop: Some(90000),
            notes: Some("Rotacion eje 2".into()),
        })
        .unwrap();
    assert!(rot.summary.contains("Pos. 5 <-> Pos. 3"));

    // 5. Alinear eje 1 del vehículo 1
    let align = svc
        .create_alignment(CreateAlignmentReq {
            vehicle_id: 1,
            aligned_at: Some("2026-12-15".into()),
            odometer_km: 376500.0,
            scope: "Eje 1 (Direccional)".into(),
            toe_before: Some("+3.5 mm".into()),
            toe_after: Some("+0.5 mm".into()),
            camber_before: Some("-1.0 deg".into()),
            camber_after: Some("-0.1 deg".into()),
            balanced: Some(true),
            workshop: "Serviteca Test".into(),
            cost_cop: Some(250000),
            notes: None,
        })
        .unwrap();
    assert_eq!(align.cost_cop, 250000);

    // 6. Desmontar llanta 5 (ahora en pos 3) hacia Reencauche
    let dismounted = svc
        .dismount_tire(DismountTireReq {
            tire_id: 5,
            destination: "Reencauche".into(),
            odometer_km: 380000.0,
            p_interior: 3.0,
            p_centro: 2.8,
            p_centro_ext: 3.1,
            p_exterior: 2.9,
            pressure_psi: 0,
            obs_depth: Some("Envio a reencauche".into()),
            obs_pressure: None,
        })
        .unwrap();
    assert_eq!(dismounted.status, "Reencauche");
    assert_eq!(dismounted.position_num, None);
}

#[test]
fn test_checklist_to_wo_inventory_and_close() {
    let (_dir, svc) = setup();
    let chk = svc
        .create_checklist(CreateChecklistReq {
            vehicle_id: 2,
            driver_id: Some(5),
            odometer_km: Some(143000.0),
            notes: Some("Fuga refrigerante".into()),
            items: vec![
                ChecklistItemInput { category: "Luces".into(), item_name: "Faros".into(), result: "ok".into(), comment: None },
                ChecklistItemInput { category: "Motor".into(), item_name: "Refrigerante".into(), result: "critico".into(), comment: Some("Manguera rota".into()) },
            ],
        })
        .unwrap();
    assert_eq!(chk.status, "con_hallazgos");
    let crit_id = chk.items.iter().find(|i| i.result == "critico").unwrap().id;

    let wo = svc.create_wo_from_checklist_item(crit_id).unwrap();
    assert_eq!(wo.wo_type, "correctivo");

    // Consumir 2 unidades del repuesto 1 (stock 8 -> 6)
    let wo_part = svc.add_part_to_work_order(wo.id, AddWoPartReq { part_id: 1, quantity: 2 }).unwrap();
    assert_eq!(wo_part.parts_cost_cop, 190000);

    let inv = svc.list_inventory().unwrap();
    let p1 = inv.parts.iter().find(|p| p.id == 1).unwrap();
    assert_eq!(p1.stock_qty, 6);

    // Cerrar OT devuelve vehículo 2 a operativo
    let closed = svc.close_work_order(wo.id, CloseWoReq { labor_cost_cop: Some(150000) }).unwrap();
    assert_eq!(closed.status, "cerrada");
    let v2 = svc.list_vehicles().unwrap().into_iter().find(|v| v.id == 2).unwrap();
    assert_eq!(v2.status, "operativo");
}

#[test]
fn test_fuel_anomaly_and_trip_settlement() {
    let (_dir, svc) = setup();
    // Vehículo 2 espera 13.2 km/gal; 500 km / 60 gal = 8.33 km/gal (< 80%) -> anomalía
    let fuel = svc
        .create_fuel_log(CreateFuelLogReq {
            vehicle_id: 2,
            driver_id: Some(5),
            log_date: Some("2026-12-15".into()),
            odometer_km: 143350.0,
            gallons: 60.0,
            price_per_gal_cop: 10900,
            station: Some("EDS Prueba".into()),
            full_tank: Some(true),
        })
        .unwrap();
    assert!(fuel.anomaly_flag);

    // Viaje y liquidación
    let trip = svc
        .create_trip(CreateTripReq {
            vehicle_id: 5,
            driver_id: Some(4),
            origin: "Bogota".into(),
            destination: "Tunja".into(),
            cargo_desc: Some("Repuestos".into()),
            start_date: Some("2026-12-15".into()),
            advance_cop: Some(300000),
        })
        .unwrap();
    svc.add_trip_expense(trip.id, CreateTripExpenseReq { category: "peaje".into(), description: "Peaje".into(), amount_cop: 45000, expense_date: None }).unwrap();
    let settled = svc.settle_trip(trip.id, SettleTripReq { end_km: Some(41600.0) }).unwrap();
    assert_eq!(settled.status, "liquidado");
    assert_eq!(settled.balance_cop, 255000);
}

#[test]
fn test_inspection_rejects_depths_greater_than_registered() {
    let (_dir, svc) = setup();

    // 1. Montar llanta 5 (21.0 mm original) en posición 5 del vehículo 1
    svc.mount_tire(MountTireReq {
        tire_id: 5,
        vehicle_id: 1,
        position_num: 5,
        odometer_km: 366003.5,
        pressure_psi: Some(105),
        notes: Some("Montaje prueba desgaste".into()),
    })
    .unwrap();

    // 2. Primera inspección válida (desgaste respecto a 21.0 mm)
    let insp1 = svc
        .inspect_tire(InspectTireReq {
            tire_id: 5,
            odometer_km: 376003.5,
            p_interior: 18.0,
            p_centro: 17.0,
            p_centro_ext: 17.5,
            p_exterior: 16.0,
            pressure_psi: 103,
            condition_status: Some("Normal".into()),
            obs_depth: None,
            obs_pressure: None,
        })
        .unwrap();

    // 3. Debe rechazar nueva inspección con profundidad mayor a la última registrada (16.5 > 16.0)
    let err_gt = svc.inspect_tire(InspectTireReq {
        tire_id: 5,
        odometer_km: 378000.0,
        p_interior: 18.0,
        p_centro: 17.0,
        p_centro_ext: 17.5,
        p_exterior: 16.5,
        pressure_psi: 103,
        condition_status: None,
        obs_depth: None,
        obs_pressure: None,
    });
    assert!(err_gt.is_err());

    // 4. Debe rechazar valores negativos
    let err_neg = svc.inspect_tire(InspectTireReq {
        tire_id: 5,
        odometer_km: 378000.0,
        p_interior: -1.0,
        p_centro: 17.0,
        p_centro_ext: 17.5,
        p_exterior: 16.0,
        pressure_psi: 103,
        condition_status: None,
        obs_depth: None,
        obs_pressure: None,
    });
    assert!(err_neg.is_err());

    // Confirmar que la llanta no cambió tras los intentos inválidos
    let t_unchanged = svc.list_tires(Some(1)).unwrap().into_iter().find(|t| t.id == 5).unwrap();
    assert_eq!(t_unchanged.p_exterior, 16.0);

    // 5. Segunda inspección válida con desgaste igual o menor
    let insp2 = svc
        .inspect_tire(InspectTireReq {
            tire_id: 5,
            odometer_km: 380000.0,
            p_interior: 18.0,
            p_centro: 17.0,
            p_centro_ext: 17.0,
            p_exterior: 15.5,
            pressure_psi: 102,
            condition_status: Some("Normal".into()),
            obs_depth: None,
            obs_pressure: None,
        })
        .unwrap();

    // 6. Modificar insp1 por encima de la medición original (22.0 > 21.0) debe fallar
    let err_upd_orig = svc.update_inspection(
        insp1.id,
        UpdateInspectionReq {
            p_interior: 22.0,
            p_centro: 17.0,
            p_centro_ext: 17.5,
            p_exterior: 16.0,
            pressure_psi: 103,
            odometer_km: 376003.5,
            obs_depth: None,
            obs_pressure: None,
        },
    );
    assert!(err_upd_orig.is_err());

    // 7. Modificar insp1 por debajo de la inspección posterior insp2 (15.0 < 15.5) debe fallar
    let err_upd_next = svc.update_inspection(
        insp1.id,
        UpdateInspectionReq {
            p_interior: 18.0,
            p_centro: 17.0,
            p_centro_ext: 17.5,
            p_exterior: 15.0,
            pressure_psi: 103,
            odometer_km: 376003.5,
            obs_depth: None,
            obs_pressure: None,
        },
    );
    assert!(err_upd_next.is_err());

    // 8. Modificar insp2 por encima de insp1 (16.5 > 16.0) debe fallar
    let err_upd_prev = svc.update_inspection(
        insp2.id,
        UpdateInspectionReq {
            p_interior: 18.0,
            p_centro: 17.0,
            p_centro_ext: 17.0,
            p_exterior: 16.5,
            pressure_psi: 102,
            odometer_km: 380000.0,
            obs_depth: None,
            obs_pressure: None,
        },
    );
    assert!(err_upd_prev.is_err());

    // 9. Desmontar con profundidad mayor a la última registrada (16.0 > 15.5) debe fallar
    let err_dismount = svc.dismount_tire(DismountTireReq {
        tire_id: 5,
        destination: "Reencauche".into(),
        odometer_km: 382000.0,
        p_interior: 18.0,
        p_centro: 17.0,
        p_centro_ext: 17.0,
        p_exterior: 16.0,
        pressure_psi: 0,
        obs_depth: None,
        obs_pressure: None,
    });
    assert!(err_dismount.is_err());

    // 10. Desmontar con desgaste válido debe funcionar
    let dismounted = svc
        .dismount_tire(DismountTireReq {
            tire_id: 5,
            destination: "Reencauche".into(),
            odometer_km: 382000.0,
            p_interior: 3.0,
            p_centro: 2.8,
            p_centro_ext: 3.1,
            p_exterior: 2.9,
            pressure_psi: 0,
            obs_depth: Some("Desmontaje valido".into()),
            obs_pressure: None,
        })
        .unwrap();
    assert_eq!(dismounted.status, "Reencauche");
}
