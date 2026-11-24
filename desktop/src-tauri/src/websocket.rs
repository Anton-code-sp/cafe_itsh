//! Servidor WebSocket local: difunde eventos a los clientes de la LAN.
//!
//! El enlace usa la interfaz privada de la máquina anfitriona, nunca `0.0.0.0`:
//! el token local compartido no debe exponerse fuera de la red de la cafetería.

use std::net::{IpAddr, SocketAddr};

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::{self, error::RecvError};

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

/// Cabecera que transporta el token local. Nunca se acepta en la URL:
/// las cadenas de consulta quedan en registros e historiales.
pub const CABECERA_TOKEN: &str = "x-token-local";

/// Extrae el token de la cabecera `X-Token-Local`.
pub fn token_de_cabeceras(cabeceras: &HeaderMap) -> Option<&str> {
    cabeceras
        .get(CABECERA_TOKEN)
        .and_then(|valor| valor.to_str().ok())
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

/// Nombres de adaptadores que no son la red física de la cafetería.
fn es_adaptador_virtual(nombre: &str) -> bool {
    let nombre = nombre.to_ascii_lowercase();
    ["vpn", "tap", "tun", "wg", "virtual", "hyper-v"]
        .iter()
        .any(|fragmento| nombre.contains(fragmento))
}

/// Elige de forma determinista una IP privada entre las interfaces dadas.
///
/// Se ordenan las candidatas para que el resultado no dependa del orden en que
/// el sistema operativo enumere los adaptadores.
pub fn elegir_ip_lan<'a>(interfaces: impl IntoIterator<Item = (&'a str, IpAddr)>) -> Option<IpAddr> {
    let mut candidatas: Vec<IpAddr> = interfaces
        .into_iter()
        .filter(|(nombre, ip)| !es_adaptador_virtual(nombre) && es_ip_lan(*ip))
        .map(|(_, ip)| ip)
        .collect();
    candidatas.sort();
    candidatas.into_iter().next()
}

/// Dirección de enlace del servidor: nunca `0.0.0.0` ni loopback.
pub fn direccion_lan(puerto: u16) -> Result<SocketAddr, ErrorWebSocket> {
    let interfaces = if_addrs::get_if_addrs()
        .map_err(|e| ErrorWebSocket::Enlazar(format!("no se pudieron listar las interfaces: {e}")))?;
    let ip = elegir_ip_lan(interfaces.iter().map(|interfaz| (interfaz.name.as_str(), interfaz.ip())))
        .ok_or(ErrorWebSocket::SinInterfazLocal)?;
    Ok(SocketAddr::new(ip, puerto))
}

#[derive(Clone)]
struct EstadoWs {
    canal: CanalEventos,
    token: String,
}

/// Enrutador del servidor local; se prueba sin abrir un puerto real.
pub fn router(canal: CanalEventos, token: String) -> Router {
    let estado = EstadoWs { canal, token };
    Router::new()
        .route("/estado", get(estado_handler))
        .route("/ws", get(ws_handler))
        .with_state(estado)
}

async fn estado_handler(State(estado): State<EstadoWs>, cabeceras: HeaderMap) -> StatusCode {
    if verificar_token(token_de_cabeceras(&cabeceras), &estado.token) {
        StatusCode::OK
    } else {
        StatusCode::UNAUTHORIZED
    }
}

/// Devuelve los eventos pendientes y reenvía los cambios de estado de clientes.
async fn ws_handler(
    State(estado): State<EstadoWs>,
    cabeceras: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    if !verificar_token(token_de_cabeceras(&cabeceras), &estado.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(upgrade.on_upgrade(move |socket| cliente(socket, estado.canal)))
}

/// Acción a tomar con el resultado de leer el canal de eventos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccionEvento {
    Enviar(String),
    Reanudar,
    Detener,
}

/// Un `Lagged` significa que el cliente se quedó atrás, no que debamos
/// desconectarlo: se reanuda el stream desde el evento más reciente.
pub fn accion_para(resultado: Result<String, RecvError>) -> AccionEvento {
    match resultado {
        Ok(texto) => AccionEvento::Enviar(texto),
        Err(RecvError::Lagged(_)) => AccionEvento::Reanudar,
        Err(RecvError::Closed) => AccionEvento::Detener,
    }
}

async fn cliente(mut socket: WebSocket, canal: CanalEventos) {
    let mut receptor = canal.suscribir();
    loop {
        tokio::select! {
            mensaje = receptor.recv() => {
                match accion_para(mensaje) {
                    AccionEvento::Enviar(texto) => {
                        if socket.send(Message::Text(texto.into())).await.is_err() {
                            break;
                        }
                    }
                    AccionEvento::Reanudar => continue,
                    AccionEvento::Detener => break,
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
