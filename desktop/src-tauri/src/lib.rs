//! Núcleo local de la app de escritorio: cola compartida, difusión en la LAN,
//! sincronización con la API y sesión del turno.
//!
//! La lógica vive en esta biblioteca para poder ejecutar `cargo test` sin
//! levantar WebView2 ni abrir puertos reales. `main.rs` sólo ensambla Tauri.

pub mod config;
pub mod queue;
pub mod session;
pub mod sync;
pub mod websocket;
