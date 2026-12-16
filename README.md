# Gobar — Plataforma de Gestión de Flotas y Llantas (Rust + Axum + SQLite)

Plataforma integral **Gobar** con backend nativo en **Rust** (`Axum 0.8` + `Tokio` + `Rusqlite` + `Serde`), base de datos relacional **SQLite** de **19 tablas + 2 vistas KPI** e interfaz web interactiva con panel avanzado de **Neumáticos** (8 pestañas, Semáforo de Llantas, % Reencauche al Piso e Índice de Reencauchabilidad con drill-down por diseño).

- **Sitio Público:** https://barrantesgomezcorp.github.io/fleetcloud-edu/
- **Panel de Llantas:** https://barrantesgomezcorp.github.io/fleetcloud-edu/llantas.html

## Estructura del Proyecto

```text
gobar/
├── Cargo.toml                   # Manifiesto de paquetes y dependencias Rust
├── database/
│   ├── schema.sql               # Esquema SQL relacional (19 tablas + 2 vistas KPI + índices)
│   └── fleetcloud.db            # Base de datos SQLite generada al iniciar
├── src/
│   ├── main.rs                  # Punto de entrada Tokio + servidor HTTP Axum
│   ├── lib.rs                   # Exportación de módulos de librería
│   ├── models.rs                # Structs y DTOs tipados con Serde
│   ├── db.rs                    # Inicialización SQLite y carga de datos (Seed) en Rust
│   ├── service.rs               # Lógica transaccional FleetService y cálculos CPkm
│   └── routes.rs                # Endpoints REST (/api/*) y vistas frontend (/ y /llantas)
├── frontend/
│   ├── index.html               # App general Gobar (8 módulos + panel completo de llantas)
│   └── llantas.html             # Panel dedicado de Llantas Gobar
├── docs/                        # Sitio estático publicado en GitHub Pages
└── tests/
    └── integration_tests.rs     # Pruebas de integración ejecutadas con `cargo test`
```

## Cómo Ejecutarlo en tu Equipo

Requiere **Rust** (`rustc` + `cargo`) y `libsqlite3`:

```bash
# 1. Ejecutar pruebas de integración
cargo test

# 2. Compilar y ejecutar el servidor (crea y puebla la base SQLite automáticamente)
cargo run -- 8080
```

## Endpoints Principales de la API REST

- `GET /api/dashboard` — KPIs consolidados, TCO y alertas críticas
- `GET / POST /api/vehicles` y `PATCH /api/vehicles/{id}/odometer`
- `GET / POST /api/documents`
- `GET /api/preventive-plans`
- `GET / POST /api/work-orders`, `POST /api/work-orders/{id}/parts`, `POST /api/work-orders/{id}/close`
- `GET / POST /api/fuel-logs`
- `GET / POST /api/checklists`, `POST /api/checklists/items/{id}/create-wo`
- `GET /api/tires`, `POST /api/tires/mount`, `POST /api/tires/dismount`, `POST /api/tires/inspect`, `GET /api/tires/inspections`, `PUT / DELETE /api/tires/inspections/{id}`, `POST /api/tires/rotate`, `GET / POST /api/tires/alignments`
- `GET /api/inventory`, `POST /api/inventory/{id}/purchase`
- `GET / POST /api/trips`, `POST /api/trips/{id}/expenses`, `POST /api/trips/{id}/settle`
