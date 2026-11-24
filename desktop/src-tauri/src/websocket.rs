//! Servidor WebSocket local: difunde eventos a los clientes de la LAN.
//!
//! El enlace usa la interfaz privada de la máquina anfitriona, nunca `0.0.0.0`:
//! el token local compartido no debe exponerse fuera de la red de la cafetería.

use std::net::{IpAddr, SocketAddr};

use chrono::Utc;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::{self, error::RecvError};

use crate::sync::ResumenSync;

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
    #[error("el token local debe tener al menos 16 caracteres y sin espacios")]
    TokenDebil,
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

/// Construye y difunde un evento a **todos** los clientes conectados.
/// La hora se genera aquí para que ningún emisor pueda olvidarla (T028).
pub fn emitir(
    canal: &CanalEventos,
    tipo: TipoEvento,
    pedido_id: Option<String>,
    payload: serde_json::Value,
) -> Result<usize, ErrorWebSocket> {
    let evento = EventoWebSocket {
        tipo,
        pedido_id,
        payload,
        emitido_en: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    };
    canal.emitir(&evento)
}

/// Difunde el nuevo estado de un pedido a todas las pantallas de la cafetería.
pub fn emitir_pedido_actualizado(
    canal: &CanalEventos,
    pedido_id: &str,
    estado: &str,
    accion: Option<&str>,
) -> Result<usize, ErrorWebSocket> {
    let mut payload = serde_json::json!({ "folio": pedido_id, "estado": estado });
    if let Some(accion) = accion {
        payload["accion"] = serde_json::Value::String(accion.to_string());
    }
    emitir(
        canal,
        TipoEvento::PedidoActualizado,
        Some(pedido_id.to_string()),
        payload,
    )
}

/// Avisa a todas las pantallas de que terminó una pasada de sincronización.
/// El resumen permite al banner mostrar cuántos pedidos quedaron confirmados.
pub fn emitir_cola_sincronizada(
    canal: &CanalEventos,
    resumen: &ResumenSync,
) -> Result<usize, ErrorWebSocket> {
    emitir(
        canal,
        TipoEvento::ColaSincronizada,
        None,
        serde_json::to_value(resumen).unwrap_or(serde_json::Value::Null),
    )
}

/// Avisa de si la API volvió a estar disponible, sin esperar a que el cajero
/// recargue la pantalla ni confirme nada (FR-006, FR-007).
pub fn emitir_conexion_cambiada(
    canal: &CanalEventos,
    en_linea: bool,
) -> Result<usize, ErrorWebSocket> {
    emitir(
        canal,
        TipoEvento::ConexionCambiada,
        None,
        serde_json::json!({ "en_linea": en_linea }),
    )
}

/// Cabecera que transporta el token local. Nunca se acepta en la URL:
/// las cadenas de consulta quedan en registros e historiales.
pub const CABECERA_TOKEN: &str = "x-token-local";

/// El navegador no puede fijar cabeceras arbitrarias al abrir un WebSocket,
/// así que el mismo token viaja como subprotocolo. Sigue sin ir en la URL.
pub const PROTOCOLO_TOKEN: &str = "cafe-token-local";

/// Extrae el token de la cabecera `X-Token-Local`.
pub fn token_de_cabeceras(cabeceras: &HeaderMap) -> Option<&str> {
    cabeceras
        .get(CABECERA_TOKEN)
        .and_then(|valor| valor.to_str().ok())
}

/// Token de cualquier cliente: cabecera propia o subprotocolo del navegador.
pub fn token_de_peticion(cabeceras: &HeaderMap) -> Option<String> {
    if let Some(token) = token_de_cabeceras(cabeceras) {
        return Some(token.to_string());
    }
    cabeceras
        .get(axum::http::header::SEC_WEBSOCKET_PROTOCOL)?
        .to_str()
        .ok()?
        .split(',')
        .map(str::trim)
        .find(|protocolo| !protocolo.is_empty() && *protocolo != PROTOCOLO_TOKEN)
        .map(str::to_string)
}

/// Compara dos secretos recorriendo siempre la misma longitud: no revela
/// cuántos caracteres coincidieron ni corta en el primer byte distinto.
fn iguales_en_tiempo_constante(recibido: &[u8], esperado: &[u8]) -> bool {
    let mut diferencia = recibido.len() ^ esperado.len();
    for indice in 0..esperado.len() {
        // `get` evita indexar fuera de rango si las longitudes no coinciden.
        let byte = recibido.get(indice).copied().unwrap_or(0);
        diferencia |= (byte ^ esperado[indice]) as usize;
    }
    diferencia == 0
}

/// Compara el token recibido con el token local compartido.
/// Un token esperado vacío nunca autoriza: evita abrir el WS sin configurar.
pub fn verificar_token(recibido: Option<&str>, esperado: &str) -> bool {
    if esperado.is_empty() {
        return false;
    }
    match recibido {
        Some(valor) => iguales_en_tiempo_constante(valor.as_bytes(), esperado.as_bytes()),
        None => false,
    }
}

/// Longitud mínima del token local: un secreto corto se adivina en la LAN.
pub const LONGITUD_MINIMA_TOKEN: usize = 16;

/// Valida el token antes de abrir el puerto. Los subprotocolos WebSocket no
/// admiten espacios ni caracteres de control, así que tampoco se aceptan aquí.
pub fn token_suficiente(token: &str) -> bool {
    token.len() >= LONGITUD_MINIMA_TOKEN && token.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Sólo direcciones privadas de la red de la cafetería.
pub fn es_ip_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => v6.is_unique_local(),
    }
}

/// Nombres de adaptadores que no son la red física de la cafetería (Important 5).
/// En Windows, `vEthernet (WSL)`, `vEthernet (Default Switch)`, Hyper-V y Docker
/// crean IPs privadas alcanzables sólo desde el host: enlazarlas dejaría el KDS
/// invisible para las demás pantallas de la LAN.
pub fn es_adaptador_virtual(nombre: &str) -> bool {
    let nombre = nombre.to_ascii_lowercase();
    [
        "vpn",
        "tap",
        "tun",
        "wg",
        "virtual",
        "hyper-v",
        "vethernet",
        "wsl",
        "docker",
        "vswitch",
        "default switch",
        "vmware",
        "virtualbox",
        "loopback",
    ]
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
    direccion_lan_con_host(puerto, None)
}

/// Igual que `direccion_lan`, pero con `WS_HOST` explícito (Important 5).
/// El host debe ser una IP privada: se rechazan nombres públicos y `0.0.0.0`
/// para no exponer el token compartido fuera de la cafetería.
pub fn direccion_lan_con_host(
    puerto: u16,
    host: Option<&str>,
) -> Result<SocketAddr, ErrorWebSocket> {
    if let Some(host) = host.map(str::trim).filter(|valor| !valor.is_empty()) {
        let ip: IpAddr = host
            .parse()
            .map_err(|_| ErrorWebSocket::Enlazar(format!("WS_HOST inválido: {host}")))?;
        if ip.is_loopback() || !es_ip_lan(ip) {
            return Err(ErrorWebSocket::Enlazar(format!(
                "WS_HOST debe ser una IP privada de la LAN: {host}"
            )));
        }
        return Ok(SocketAddr::new(ip, puerto));
    }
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
    if verificar_token(token_de_peticion(&cabeceras).as_deref(), &estado.token) {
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
    if !verificar_token(token_de_peticion(&cabeceras).as_deref(), &estado.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let protocolos = [PROTOCOLO_TOKEN.to_string(), estado.token.clone()];
    Ok(upgrade
        .protocols(protocolos)
        .on_upgrade(move |socket| cliente(socket, estado.canal)))
}

/// Acción a tomar con el resultado de leer el canal de eventos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccionEvento {
    Enviar(String),
    Reanudar,
    Detener,
}

/// Señal explícita que avisa al navegador de que perdió eventos. El cliente
/// responde pidiendo el estado completo, sin depender del sondeo de 4 s.
pub fn senal_reanudada() -> String {
    serde_json::json!({
        "tipo": "cola.reanudada",
        "payload": {},
        "emitido_en": Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    })
    .to_string()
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
                    AccionEvento::Reanudar => {
                        // El stream sigue abierto, pero faltaron eventos:
                        // pedimos al cliente el estado completo de la cola.
                        if socket
                            .send(Message::Text(senal_reanudada().into()))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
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

/// URL que deben usar los clientes de la LAN. Se calcula en tiempo de
/// ejecución: ni la dirección ni el token se escriben en el bundle.
pub fn url_local(puerto: u16) -> Result<String, ErrorWebSocket> {
    Ok(format!("ws://{}/ws", direccion_lan(puerto)?))
}

/// Levanta el servidor en la interfaz de la LAN; se llama desde `main.rs`.
pub async fn iniciar_servidor(
    canal: CanalEventos,
    token: String,
    puerto: u16,
) -> Result<(), ErrorWebSocket> {
    if !token_suficiente(&token) {
        return Err(ErrorWebSocket::TokenDebil);
    }
    let direccion = direccion_lan(puerto)?;
    iniciar_servidor_en(canal, token, direccion).await
}

/// Variante con la dirección ya resuelta: `main.rs` la calcula con `WS_HOST`
/// y la expone en `estado_websocket` para que el usuario pueda comprobarla.
pub async fn iniciar_servidor_en(
    canal: CanalEventos,
    token: String,
    direccion: SocketAddr,
) -> Result<(), ErrorWebSocket> {
    // El enlace no se abre si el token es trivial: mejor fallar que exponer
    // un WS local protegido por una clave adivinable (T047).
    if !token_suficiente(&token) {
        return Err(ErrorWebSocket::TokenDebil);
    }
    let listener = tokio::net::TcpListener::bind(direccion)
        .await
        .map_err(|e| ErrorWebSocket::Enlazar(e.to_string()))?;
    axum::serve(listener, router(canal, token))
        .await
        .map_err(|e| ErrorWebSocket::Enlazar(e.to_string()))
}
