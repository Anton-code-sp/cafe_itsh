#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Punto de entrada de la app de escritorio: ensambla la cola local, el
//! servidor WebSocket de la LAN, la sincronización y la sesión del turno.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use desktop::config::{self, ConfiguracionApp};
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
    /// Configuración persistida en `app_data_dir/config.json`.
    config: ConfiguracionApp,
    /// Carpeta de datos, para mostrar la ruta editable en el mensaje de setup.
    carpeta_datos: PathBuf,
    /// Dirección efectiva en la que se enlazó (o se intentaría enlazar) el WS.
    direccion_ws: Option<std::net::SocketAddr>,
}

fn ahora_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// URL de la API central: la misma que usa la sincronización. Se entrega al
/// frontend de Tauri para que las peticiones directas y la cola hablen con el
/// mismo servidor. Nunca contiene secretos.
fn url_api(estado: &EstadoApp) -> Result<String, String> {
    if estado.config.api_url.is_empty() {
        return Err(estado.config.mensaje_setup(&estado.carpeta_datos));
    }
    Ok(estado.config.api_url.clone())
}

#[tauri::command]
fn configuracion_api(estado: State<'_, EstadoApp>) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "url": url_api(&estado)? }))
}

/// Estado de setup para el banner de la interfaz. Nunca devuelve el `wsToken`.
#[tauri::command]
fn estado_configuracion(estado: State<'_, EstadoApp>) -> serde_json::Value {
    serde_json::json!({
        "listo": estado.config.listo(),
        "faltan": estado.config.faltantes(),
        "apiUrl": if estado.config.api_url.is_empty() { serde_json::Value::Null } else {
            serde_json::Value::String(estado.config.api_url.clone())
        },
        "ruta": config::ruta_config(&estado.carpeta_datos).to_string_lossy().to_string(),
        "mensaje": estado.config.mensaje_setup(&estado.carpeta_datos),
    })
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
        "puerto": estado.config.ws_puerto,
        "activo": !estado.config.ws_token.is_empty(),
        // La dirección enlazada se expone para diagnosticar enlaces a IP
        // inalcanzables (Important 5). El token NUNCA se devuelve aquí.
        "direccion": estado.direccion_ws.map(|d| d.to_string()),
        "host": estado.config.ws_host,
    })
}

/// Datos que el cliente de la LAN necesita para conectarse. Ni la URL ni el
/// token se escriben en el bundle: se calculan y entregan en memoria al abrir
/// la app, y el token nunca viaja en la URL del WebSocket.
#[tauri::command]
fn configuracion_websocket(
    estado: State<'_, EstadoApp>,
) -> Result<serde_json::Value, String> {
    if estado.config.ws_token.is_empty() {
        return Err(format!(
            "Falta wsToken: el KDS en vivo no está disponible. {}",
            estado.config.mensaje_setup(&estado.carpeta_datos)
        ));
    }
    let direccion = estado.direccion_ws.ok_or_else(|| {
        "No se pudo determinar la dirección LAN del WebSocket local".to_string()
    })?;
    let url = format!("ws://{direccion}/ws");
    Ok(serde_json::json!({
        "url": url,
        "token": estado.config.ws_token,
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
    let url = url_api(&estado)?;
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
            let configuracion = config::cargar(&carpeta)
                .map_err(|e| format!("No se pudo cargar la configuración: {e}"))?;
            let aviso_setup = configuracion.mensaje_setup(&carpeta);
            if !aviso_setup.is_empty() {
                eprintln!("{aviso_setup}");
            }
            let direccion_ws = match websocket::direccion_lan_con_host(
                configuracion.ws_puerto,
                configuracion.ws_host.as_deref(),
            ) {
                Ok(direccion) => Some(direccion),
                Err(error) => {
                    eprintln!("No se pudo resolver la dirección del WS local: {error}");
                    None
                }
            };
            let token_local = configuracion.ws_token.clone();
            let eventos = CanalEventos::nuevo();
            // La cola conoce el difusor: guardar un pedido o un cambio de
            // estado avisa a todas las pantallas de la LAN en el mismo acto.
            let cola = ColaLocal::abrir_con_eventos(
                &carpeta.join("cola.sqlite"),
                eventos.clone(),
            )
            .map_err(|e| format!("No se pudo abrir la cola local: {e}"))?;

            if token_local.is_empty() {
                eprintln!("Falta wsToken: el KDS en vivo no se iniciará (el sondeo sigue activo).");
            } else if let Some(direccion) = direccion_ws {
                let servidor_eventos = eventos.clone();
                let servidor_token = token_local.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = websocket::iniciar_servidor_en(
                        servidor_eventos,
                        servidor_token,
                        direccion,
                    )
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
                config: configuracion,
                carpeta_datos: carpeta.clone(),
                direccion_ws,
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
            estado_configuracion,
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
