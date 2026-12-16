use fleetcloud_edu::db::init_and_seed;
use fleetcloud_edu::routes::{build_router, AppState};
use fleetcloud_edu::service::FleetService;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);

    let base_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let db_path = base_dir.join("database").join("fleetcloud.db");
    let frontend_dir = base_dir.join("frontend");

    init_and_seed(&db_path, false).expect("No se pudo inicializar la base de datos SQLite");

    let state = AppState {
        service: FleetService::new(db_path.clone()),
        frontend_dir,
    };

    let app = build_router(state);
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("No se pudo enlazar el puerto TCP");

    println!("FleetCloud Edu (Rust + Axum + SQLite) escuchando en http://localhost:{port}");
    println!("Base de datos: {}", db_path.display());

    axum::serve(listener, app).await.expect("Error ejecutando servidor Axum");
}
