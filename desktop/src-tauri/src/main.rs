//! Punto de entrada de la app de escritorio: ensambla la cola local, el
//! servidor WebSocket de la LAN, la sincronización y la sesión del turno.

use std::env;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::session::{EstadoSesion, SesionLocal};
use desktop::sync::{en_linea, sincronizar_cola, ClienteRender, ConfigReintento, ResumenSync};
use desktop::websocket::{self, CanalEventos, EventoWebSocket, TipoEvento};
use tauri::{Manager, State};
use uuid::Uuid;

/// Todo lo que los comandos de Tauri necesitan compartir entre hilos.
struct EstadoApp {
    cola: Arc<Mutex<ColaLocal>>,
    eventos: CanalEventos,
    sesion: EstadoSesion,
    token_local: String,
    puerto_ws: u16,
}

/// Configuración que llega del entorno; nunca se escribe en el código.
fn configurar() -> (String, u16) {
    let token = env::var("WS_TOKEN").unwrap_or_default();
    let puerto = env::var("WS_PUERTO")
        .ok()
        .and_then(|valor| valor.parse::<u16>().ok())
        .unwrap_or(3030);
    (token, puerto)
}

fn ahora_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Difunde un evento a los clientes conectados en la LAN.
fn emitir(
    eventos: &CanalEventos,
    tipo: TipoEvento,
    pedido_id: Option<String>,
    payload: serde_json::Value,
) {
    let evento = EventoWebSocket {
        tipo,
        pedido_id,
        payload,
        emitido_en: ahora_iso(),
    };
    if let Err(error) = eventos.emitir(&evento) {
        eprintln!("No se pudo difundir el evento: {error}");
    }
}

#[tauri::command]
fn encolar(
    estado: State<'_, EstadoApp>,
    clave_idempotencia: String,
    tipo: String,
    payload: String,
) -> Result<String, String> {
    let id = Uuid::new_v4().to_string();
    let operacion = OperacionCola {
        id: id.clone(),
        clave_idempotencia,
        tipo: tipo.clone(),
        payload,
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: ahora_iso(),
        sincronizado_en: None,
    };

    let guardada = {
        let cola = estado.cola.lock().map_err(|e| e.to_string())?;
        cola.encolar_idempotente(&operacion)
            .map_err(|e| e.to_string())?
    };

    // Un reintento con la misma clave devuelve la operación original: no se
    // duplica ni se vuelve a difundir el evento de pedido creado.
    if guardada.id != id {
        return Ok(guardada.id);
    }

    if tipo == "pedido_mostrador" {
        let datos: serde_json::Value =
            serde_json::from_str(&operacion.payload).unwrap_or(serde_json::Value::Null);
        let folio = datos
            .get("folioLocal")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| id.clone());
        emitir(
            &estado.eventos,
            TipoEvento::PedidoCreado,
            Some(folio.clone()),
            serde_json::json!({
                "folio": folio,
                "origen": "mostrador",
                "estado": "en_cola",
                "registradoEn": operacion.creado_en,
            }),
        );
    }

    Ok(id)
}

#[tauri::command]
fn consultar_cola(estado: State<'_, EstadoApp>) -> Result<Vec<OperacionCola>, String> {
    let cola = estado.cola.lock().map_err(|e| e.to_string())?;
    cola.todas().map_err(|e| e.to_string())
}

#[tauri::command]
fn iniciar_sesion(
    estado: State<'_, EstadoApp>,
    token: String,
    rol: String,
) -> Result<SesionLocal, String> {
    let sesion = SesionLocal::nueva(token, rol).map_err(|e| e.to_string())?;
    let mut guarda = estado.sesion.0.lock().map_err(|e| e.to_string())?;
    *guarda = Some(sesion.clone());
    Ok(sesion)
}

/// Obtiene el JWT de una sesión vigente; nunca se usa un token vencido.
fn sesion_autorizada(estado: &EstadoApp) -> Result<SesionLocal, String> {
    let guarda = estado.sesion.0.lock().map_err(|e| e.to_string())?;
    let sesion = guarda
        .as_ref()
        .ok_or_else(|| "Inicia sesión antes de sincronizar".to_string())?;
    sesion
        .token_autorizado(&ahora_iso())
        .map_err(|e| e.to_string())?;
    Ok(sesion.clone())
}

#[tauri::command]
fn sesion_actual(estado: State<'_, EstadoApp>) -> Result<Option<SesionLocal>, String> {
    let guarda = estado.sesion.0.lock().map_err(|e| e.to_string())?;
    match guarda.as_ref() {
        None => Ok(None),
        Some(sesion) => {
            sesion
                .token_autorizado(&ahora_iso())
                .map_err(|e| e.to_string())?;
            Ok(Some(sesion.clone()))
        }
    }
}

/// Estado del servidor local para que los clientes sepan dónde conectarse.
/// El token local nunca se devuelve al frontend.
#[tauri::command]
fn estado_websocket(estado: State<'_, EstadoApp>) -> serde_json::Value {
    serde_json::json!({
        "puerto": estado.puerto_ws,
        "activo": !estado.token_local.is_empty(),
    })
}

#[tauri::command]
async fn sincronizar(estado: State<'_, EstadoApp>) -> Result<ResumenSync, String> {
    let token = sesion_autorizada(&estado)?.token;
    let url = env::var("API_URL")
        .map_err(|_| "Falta la URL de la API de Render en la configuración".to_string())?;
    let cliente = ClienteRender::nuevo(url, token).map_err(|e| e.to_string())?;

    let resumen = sincronizar_cola(&estado.cola, &cliente, &ConfigReintento::default())
        .await
        .map_err(|e| e.to_string())?;

    emitir(
        &estado.eventos,
        TipoEvento::ColaSincronizada,
        None,
        serde_json::to_value(&resumen).unwrap_or(serde_json::Value::Null),
    );
    emitir(
        &estado.eventos,
        TipoEvento::ConexionCambiada,
        None,
        serde_json::json!({ "en_linea": en_linea(&resumen) }),
    );

    Ok(resumen)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_sql::Builder::default().build())
        .setup(|app| {
            let carpeta = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("No se pudo obtener la carpeta de datos: {e}"))?;
            let cola = ColaLocal::abrir(&carpeta.join("cola.sqlite"))
                .map_err(|e| format!("No se pudo abrir la cola local: {e}"))?;

            let (token_local, puerto_ws) = configurar();
            let eventos = CanalEventos::nuevo();

            if token_local.is_empty() {
                eprintln!("Falta WS_TOKEN: el servidor de la LAN no se iniciará.");
            } else {
                let servidor_eventos = eventos.clone();
                let servidor_token = token_local.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) =
                        websocket::iniciar_servidor(servidor_eventos, servidor_token, puerto_ws)
                            .await
                    {
                        eprintln!("El servidor de la LAN se detuvo: {error}");
                    }
                });
            }

            app.manage(EstadoApp {
                cola: Arc::new(Mutex::new(cola)),
                eventos,
                sesion: EstadoSesion::nueva(),
                token_local,
                puerto_ws,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            encolar,
            consultar_cola,
            iniciar_sesion,
            sesion_actual,
            estado_websocket,
            sincronizar
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar la aplicación de escritorio");
}
