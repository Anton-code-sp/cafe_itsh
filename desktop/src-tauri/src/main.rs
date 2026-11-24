//! Punto de entrada de la app de escritorio: ensambla la cola local, el
//! servidor WebSocket de la LAN, la sincronización y la sesión del turno.

use std::env;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::session::{EstadoSesion, SesionLocal};
use desktop::sync::{
    en_linea, sincronizar_cola, CerrojoSincronizacion, ClienteRender, ConfigReintento, ResumenSync,
};

use desktop::websocket::{self, CanalEventos};
use tauri::{Manager, State};
use uuid::Uuid;

/// Todo lo que los comandos de Tauri necesitan compartir entre hilos.
struct EstadoApp {
    cola: Arc<Mutex<ColaLocal>>,
    eventos: CanalEventos,
    sesion: EstadoSesion,
    cerrojo: CerrojoSincronizacion,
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

/// URL de la API central: la misma que usa la sincronización. Se entrega al
/// frontend de Tauri para que las peticiones directas y la cola hablen con el
/// mismo servidor. Nunca contiene secretos.
fn url_api() -> Result<String, String> {
    let url = env::var("API_URL")
        .map_err(|_| "Falta la URL de la API de Render en la configuración".to_string())?;
    Ok(url.trim_end_matches('/').to_string())
}

#[tauri::command]
fn configuracion_api() -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "url": url_api()? }))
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
    // duplica ni se vuelve a difundir el evento de pedido creado. La difusión
    // vive en `queue.rs`, que sólo emite al insertar una operación nueva.
    if guardada.id != id {
        return Ok(guardada.id);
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

/// Obtiene el JWT de una sesión vigente; nunca se usa un token vencido ni un
/// rol que no pertenezca al personal (US4, T044).
fn sesion_autorizada(estado: &EstadoApp) -> Result<SesionLocal, String> {
    estado
        .sesion
        .sesion_actual(&ahora_iso())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Inicia sesión antes de sincronizar".to_string())
}

#[tauri::command]
fn sesion_actual(estado: State<'_, EstadoApp>) -> Result<Option<SesionLocal>, String> {
    estado
        .sesion
        .sesion_actual(&ahora_iso())
        .map_err(|e| e.to_string())
}

/// Cierra la sesión del turno cuando el usuario sale de la app (US4, T041).
#[tauri::command]
fn cerrar_sesion(estado: State<'_, EstadoApp>) -> Result<(), String> {
    estado.sesion.cerrar().map_err(|e| e.to_string())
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

/// Datos que el cliente de la LAN necesita para conectarse. Ni la URL ni el
/// token se escriben en el bundle: se calculan y entregan en memoria al abrir
/// la app, y el token nunca viaja en la URL del WebSocket.
#[tauri::command]
fn configuracion_websocket(
    estado: State<'_, EstadoApp>,
) -> Result<serde_json::Value, String> {
    if estado.token_local.is_empty() {
        return Err("Falta WS_TOKEN: el WebSocket local no está disponible".to_string());
    }
    let url = websocket::url_local(estado.puerto_ws).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "url": url,
        "token": estado.token_local,
        "protocolo": websocket::PROTOCOLO_TOKEN,
    }))
}

/// Avisa a las demás pantallas de un cambio de estado aplicado en línea.
/// No encola nada: la API ya hizo la transición y `/start` y `/ready` no
/// registran la clave de idempotencia, así que reenviarla daría un 409.
#[tauri::command]
fn difundir_cambio_estado(
    estado: State<'_, EstadoApp>,
    pedido_id: String,
    accion: String,
) -> Result<(), String> {
    let estado_nuevo = match accion.as_str() {
        "start" => "En preparación",
        "ready" => "Listo",
        otra => return Err(format!("Acción de cocina no válida: {otra}")),
    };
    if let Err(error) = websocket::emitir_pedido_actualizado(
        &estado.eventos,
        &pedido_id,
        estado_nuevo,
        Some(&accion),
    ) {
        return Err(error.to_string());
    }
    Ok(())
}

/// Avisos de menú en conflicto para el diálogo de la interfaz. Nunca incluye
/// el payload local completo: sólo lo necesario para explicar el desacuerdo.
#[tauri::command]
fn consultar_conflictos_menu(
    estado: State<'_, EstadoApp>,
) -> Result<Vec<desktop::queue::ConflictoMenu>, String> {
    let cola = estado.cola.lock().map_err(|e| e.to_string())?;
    cola.consultar_conflictos_menu().map_err(|e| e.to_string())
}

/// El usuario reconoció el aviso; no modifica la operación en conflicto.
#[tauri::command]
fn descartar_conflicto_menu(
    estado: State<'_, EstadoApp>,
    operacion_id: String,
) -> Result<(), String> {
    let cola = estado.cola.lock().map_err(|e| e.to_string())?;
    cola.descartar_conflicto_menu(&operacion_id)
        .map_err(|e| e.to_string())
}

/// El usuario revisó el conflicto y pide reenviar su cambio. No sobrescribe el
/// dato ajeno: la operación recupera su payload y su clave de idempotencia.
#[tauri::command]
fn reintentar_conflicto_menu(
    estado: State<'_, EstadoApp>,
    operacion_id: String,
) -> Result<(), String> {
    let cola = estado.cola.lock().map_err(|e| e.to_string())?;
    cola.reintentar_conflicto_menu(&operacion_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sincronizar(estado: State<'_, EstadoApp>) -> Result<ResumenSync, String> {
    // Sólo una pasada activa: evita reenviar una operación `enviando` que otra
    // pasada ya está procesando (un 409 duplicado la dejaría sin salida).
    let _guarda = estado.cerrojo.intentar().map_err(|e| e.to_string())?;
    let token = sesion_autorizada(&estado)?.token;
    let url = url_api()?;
    let cliente = ClienteRender::nuevo(url, token).map_err(|e| e.to_string())?;

    let resumen = sincronizar_cola(&estado.cola, &cliente, &ConfigReintento::default())
        .await
        .map_err(|e| e.to_string())?;

    if let Err(error) = websocket::emitir_cola_sincronizada(&estado.eventos, &resumen) {
        eprintln!("No se pudo difundir el evento: {error}");
    }
    if let Err(error) =
        websocket::emitir_conexion_cambiada(&estado.eventos, en_linea(&resumen))
    {
        eprintln!("No se pudo difundir el evento: {error}");
    }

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
            let (token_local, puerto_ws) = configurar();
            let eventos = CanalEventos::nuevo();
            // La cola conoce el difusor: guardar un pedido o un cambio de
            // estado avisa a todas las pantallas de la LAN en el mismo acto.
            let cola = ColaLocal::abrir_con_eventos(
                &carpeta.join("cola.sqlite"),
                eventos.clone(),
            )
            .map_err(|e| format!("No se pudo abrir la cola local: {e}"))?;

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
                cerrojo: CerrojoSincronizacion::nueva(),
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
            cerrar_sesion,
            configuracion_api,
            estado_websocket,
            configuracion_websocket,
            difundir_cambio_estado,
            consultar_conflictos_menu,
            descartar_conflicto_menu,
            reintentar_conflicto_menu,
            sincronizar
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar la aplicación de escritorio");
}
