//! Servidor WebSocket local: difunde eventos a los clientes de la LAN.
//!
//! El enlace usa la interfaz privada de la máquina anfitriona, nunca `0.0.0.0`:
//! el token local compartido no debe exponerse fuera de la red de la cafetería.

use std::net::{IpAddr, SocketAddr, UdpSocket};

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Query, State, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

/// Los cuatro eventos que el anfitrión puede difundir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoEvento {
    #[serde(rename = "pedido.creado")]
    PedidoCreado,
    #[serde(rename = "pedido.actualizado")]
    PedidoActualizado,
    #[serde(rename = "cola.sincronizada")]
    ColaSincronizada,
    #[serde(rename = "conexion.cambiada")]
    ConexionCambiada,
}

impl TipoEvento {
    pub fn as_str(&self) -> &'static str {
        match self {
            TipoEvento::PedidoCreado => "pedido.creado",
            TipoEvento::PedidoActualizado => "pedido.actualizado",
            TipoEvento::ColaSincronizada => "cola.sincronizada",
            TipoEvento::ConexionCambiada => "conexion.cambiada",
        }
    }
}

/// Evento difundido a todos los clientes conectados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoWebSocket {
    pub tipo: TipoEvento,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedido_id: Option<String>,
    pub payload: serde_json::Value,
    pub emitido_en: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorWebSocket {
    #[error("no hay ninguna interfaz de red local disponible")]
    SinInterfazLocal,
    #[error("no se pudo enlazar el servidor: {0}")]
    Enlazar(String),
    #[error("el evento no se pudo serializar: {0}")]
    Serializar(String),
}

/// Canal en memoria que reparte cada evento a los clientes suscritos.
#[derive(Debug, Clone)]
pub struct CanalEventos {
    emisor: broadcast::Sender<String>,
}

impl CanalEventos {
    pub fn nuevo() -> Self {
        let (emisor, _) = broadcast::channel(64);
        Self { emisor }
    }

    pub fn suscribir(&self) -> broadcast::Receiver<String> {
        self.emisor.subscribe()
    }

    /// Publica un evento y devuelve cuántos clientes lo recibieron.
    pub fn emitir(&self, evento: &EventoWebSocket) -> Result<usize, ErrorWebSocket> {
        let texto = serde_json::to_string(evento)
            .map_err(|e| ErrorWebSocket::Serializar(e.to_string()))?;
        Ok(self.emisor.send(texto).unwrap_or(0))
    }
}

/// Compara el token recibido con el token local compartido.
/// Un token esperado vacío nunca autoriza: evita abrir el WS sin configurar.
pub fn verificar_token(recibido: Option<&str>, esperado: &str) -> bool {
    if esperado.is_empty() {
        return false;
    }
    match recibido {
        Some(valor) => valor == esperado,
        None => false,
    }
}

/// Sólo direcciones privadas de la red de la cafetería.
pub fn es_ip_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => v6.is_unique_local(),
    }
}

/// Descubre la IP de la interfaz por la que saldría el tráfico local.
///
/// Conectar un socket UDP no envía paquetes: sólo pide al sistema operativo
/// que elija la interfaz de salida, y así obtenemos su dirección sin enumerar
/// adaptadores ni depender de crate adicional.
fn ip_de_salida() -> Option<IpAddr> {
    for destino in ["8.8.8.8:80", "[2001:4860:4860::8888]:80"] {
        let direccion: SocketAddr = destino.parse().ok()?;
        let enchufe = UdpSocket::bind(if direccion.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .ok()?;
        if enchufe.connect(direccion).is_ok() {
            if let Ok(local) = enchufe.local_addr() {
                return Some(local.ip());
            }
        }
    }
    None
}

/// Dirección de enlace del servidor: nunca `0.0.0.0` ni loopback.
pub fn direccion_lan(puerto: u16) -> Result<SocketAddr, ErrorWebSocket> {
    let ip = ip_de_salida().ok_or(ErrorWebSocket::SinInterfazLocal)?;
    if !es_ip_lan(ip) {
        return Err(ErrorWebSocket::SinInterfazLocal);
    }
    Ok(SocketAddr::new(ip, puerto))
}

#[derive(Clone)]
struct EstadoWs {
    canal: CanalEventos,
    token: String,
}

#[derive(Debug, Deserialize)]
struct Consulta {
    token: Option<String>,
}

/// Enrutador del servidor local; se prueba sin abrir un puerto real.
pub fn router(canal: CanalEventos, token: String) -> Router {
    let estado = EstadoWs { canal, token };
    Router::new()
        .route("/estado", get(estado_handler))
        .route("/ws", get(ws_handler))
        .with_state(estado)
}

async fn estado_handler(State(estado): State<EstadoWs>, Query(consulta): Query<Consulta>) -> StatusCode {
    if verificar_token(consulta.token.as_deref(), &estado.token) {
        StatusCode::OK
    } else {
        StatusCode::UNAUTHORIZED
    }
}

/// Devuelve los eventos pendientes y reenvía los cambios de estado de clientes.
async fn ws_handler(
    State(estado): State<EstadoWs>,
    Query(consulta): Query<Consulta>,
    upgrade: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    if !verificar_token(consulta.token.as_deref(), &estado.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(upgrade.on_upgrade(move |socket| cliente(socket, estado.canal)))
}

async fn cliente(mut socket: WebSocket, canal: CanalEventos) {
    let mut receptor = canal.suscribir();
    loop {
        tokio::select! {
            mensaje = receptor.recv() => {
                match mensaje {
                    Ok(texto) => {
                        if socket.send(Message::Text(texto.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            entrada = socket.recv() => {
                // El cliente confirma recepción o envía un cambio de estado;
                // esos mensajes se procesarán en las tareas de las historias.
                if entrada.is_none() || entrada.is_some_and(|m| m.is_err()) {
                    break;
                }
            }
        }
    }
}

/// Levanta el servidor en la interfaz de la LAN; se llama desde `main.rs`.
pub async fn iniciar_servidor(
    canal: CanalEventos,
    token: String,
    puerto: u16,
) -> Result<(), ErrorWebSocket> {
    let direccion = direccion_lan(puerto)?;
    let listener = tokio::net::TcpListener::bind(direccion)
        .await
        .map_err(|e| ErrorWebSocket::Enlazar(e.to_string()))?;
    axum::serve(listener, router(canal, token))
        .await
        .map_err(|e| ErrorWebSocket::Enlazar(e.to_string()))
}
