# FleetCloud Edu — Clon Educativo de Gestión de Flotas (Rust + Axum + SQLite)

Proyecto educativo de código abierto inspirado en **cloudFleet**, con backend nativo en **Rust** (`Axum 0.8` + `Tokio` + `Rusqlite` + `Serde`), base de datos relacional **SQLite** de **17 tablas** e interfaz web interactiva (incluyendo el panel especializado de **Llantas del Vehículo** con menú lateral y 8 pestañas).

## Estructura del Proyecto

```text
fleetcloud-edu/
├── Cargo.toml                   # Manifiesto de paquetes y dependencias Rust
├── database/
│   ├── schema.sql               # Esquema SQL relacional (17 tablas + FK + índices)
│   └── fleetcloud.db            # Base de datos SQLite generada al iniciar
├── src/
│   ├── main.rs                  # Punto de entrada Tokio + servidor HTTP Axum
│   ├── lib.rs                   # Exportación de módulos de librería
│   ├── models.rs                # Structs y DTOs tipados con Serde
│   ├── db.rs                    # Inicialización SQLite y carga de datos (Seed) en Rust
│   ├── service.rs               # Lógica transaccional FleetService y cálculos CPkm
│   └── routes.rs                # Endpoints REST (/api/*) y vistas frontend (/ y /llantas)
├── frontend/
│   ├── index.html               # App general de los 8 módulos de flota
│   └── llantas.html             # Panel especializado de Llantas (menú lateral + 8 pestañas)
└── tests/
    └── integration_tests.rs     # Pruebas de integración ejecutadas con `cargo test`
```

## Cómo Ejecutarlo en tu Equipo

Requiere **Rust** (`rustc` + `cargo`) y `libsqlite3`:

```bash
# 1. Ejecutar pruebas de integración
cargo test

# 2. Compilar y ejecutar el servidor (crea y puebla database/fleetcloud.db automáticamente)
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
