//! Envío de la cola local a la API de Render con clave de idempotencia.
//!
//! Cada operación se envía con la misma `X-Idempotency-Key` en todos sus
//! reintentos. Así, si la caída ocurre después de que la API guardó el pedido,
//! el reintento devuelve el pedido existente en vez de crear otro.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::Utc;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::{sleep, Duration};

use crate::queue::{ColaLocal, ConflictoMenu, ErrorCola, OperacionCola, TIPOS_VALIDOS};

/// Configuración del retroceso exponencial entre reintentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigReintento {
    pub intentos: usize,
    pub base_ms: u64,
}

impl Default for ConfigReintento {
    fn default() -> Self {
        Self {
            intentos: 3,
            base_ms: 500,
        }
    }
}

/// Constructor explícito para pruebas y para ajustes del entorno sin exponer
/// los campos desde fuera del módulo.
pub fn configuracion(intentos: usize, base_ms: u64) -> ConfigReintento {
    ConfigReintento {
        intentos: intentos.max(1),
        base_ms,
    }
}

/// Retroceso exponencial: `base_ms · 2^intento`, sin desbordar `u64`.
pub fn espera_para_intento(config: &ConfigReintento, intento: usize) -> u64 {
    config
        .base_ms
        .saturating_mul(1u64 << intento.min(u64::BITS as usize - 1))
}

/// Resultado de un envío, tal como lo entiende la cola local.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RespuestaApi {
    Creado(String),
    Duplicado(String),
    Conflicto(String),
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ErrorSync {
    #[error("error de red: {0}")]
    Red(String),
    #[error("la API devolvió {0}: {1}")]
    Api(u16, String),
    #[error("la cola local falló: {0}")]
    Cola(#[from] ErrorCola),
    #[error("la configuración de la API está incompleta: {0}")]
    Configuracion(String),
    #[error("ya hay una sincronización en curso; se reintentará al terminar")]
    EnCurso,
}

/// Cerrojo global de la pasada de sincronización (revisión US3, Critical).
///
/// `sincronizar_cola` devuelve a `en_cola` las operaciones que encontró
/// `enviando`. Sin este cerrojo, dos comandos Tauri concurrentes podrían
/// reenviar la misma operación: un `cambio_estado` duplicado recibiría un 409 y
/// quedaría en `conflicto` sin salida. `compare_exchange` garantiza que sólo
/// una pasada esté activa; el guarda libera el cerrojo incluso con `?`.
#[derive(Debug, Default)]
pub struct CerrojoSincronizacion(AtomicBool);

/// Guarda de una pasada. Se libera al salir del ámbito, incluidas las salidas
/// anticipadas por error.
#[derive(Debug)]
pub struct GuardaSincronizacion<'a>(&'a AtomicBool);

impl Drop for GuardaSincronizacion<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl CerrojoSincronizacion {
    pub fn nueva() -> Self {
        Self(AtomicBool::new(false))
    }

    /// Devuelve `Err(EnCurso)` si ya hay otra pasada ejecutándose.
    pub fn intentar(&self) -> Result<GuardaSincronizacion<'_>, ErrorSync> {
        self.0
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map(|_| GuardaSincronizacion(&self.0))
            .map_err(|_| ErrorSync::EnCurso)
    }
}

/// Transporte inyectable para probar reintentos sin internet.
#[allow(async_fn_in_trait)]
pub trait ClienteApi: Send + Sync {
    async fn enviar(
        &self,
        tipo: &str,
        clave_idempotencia: &str,
        payload: &str,
    ) -> Result<RespuestaApi, ErrorSync>;
}

/// Resumen de una pasada de sincronización.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ResumenSync {
    pub enviadas: usize,
    pub duplicados: usize,
    pub conflictos: usize,
    pub fallidas: usize,
    /// Pedidos cobrados offline que la API rechazó con 400 porque el precio
    /// vigente ya no cubre el monto cobrado. No son fallos de red: se reportan
    /// al usuario para que revise el pedido antes de reintentar (Critical 2).
    #[serde(default, rename = "desacuerdosPrecio")]
    pub desacuerdos_precio: usize,
}

/// Recupera el acceso a la cola aunque otro hilo haya dejado el mutex
/// envenenado. SQLite es transaccional y no comparte memoria con el guard,
/// por lo que la operación sigue siendo consistente y no se atasca en
/// `enviando` por un pánico ajeno.
fn acceso_cola(cola: &Arc<Mutex<ColaLocal>>) -> Result<MutexGuard<'_, ColaLocal>, ErrorSync> {
    match cola.lock() {
        Ok(guarda) => Ok(guarda),
        Err(envenenado) => Ok(envenenado.into_inner()),
    }
}

/// Un fallo de red o un error del servidor (5xx) merece otro intento.
/// Un 4xx distinto de 409 no: el problema es la petición, no la conexión.
fn reintentable(error: &ErrorSync) -> bool {
    match error {
        ErrorSync::Red(_) => true,
        ErrorSync::Api(codigo, _) => *codigo >= 500,
        _ => false,
    }
}

/// Estado de conexión que se difunde al terminar una pasada.
/// Un conflicto no es sincronización correcta: no anunciamos "todo en línea".
pub fn en_linea(resumen: &ResumenSync) -> bool {
    resumen.fallidas == 0 && resumen.conflictos == 0 && resumen.desacuerdos_precio == 0
}

/// Envía todas las operaciones `en_cola`, con reintento ante fallo de red.
///
/// Devuelve un resumen: una operación conflictiva o fallida no detiene a las
/// demás, para que la captura local siga funcionando sin interrupciones.
pub async fn sincronizar_cola<C: ClienteApi>(
    cola: &Arc<Mutex<ColaLocal>>,
    cliente: &C,
    config: &ConfigReintento,
) -> Result<ResumenSync, ErrorSync> {
    let mut resumen = ResumenSync::default();
    let total_intentos = config.intentos.max(1);

    // Reanudación (SC-003): si la app se cerró mientras la operación estaba
    // `enviando`, nadie llegó a recibir la respuesta. La devolvemos a `en_cola`
    // conservando su clave de idempotencia: el reenvío no crea un duplicado.
    // Si otra pasada ya la reanudó, la transición inválida se ignora.
    let interrumpidas: Vec<String> = {
        let guarda = acceso_cola(cola)?;
        guarda.enviando()?.into_iter().map(|op| op.id).collect()
    };
    for id in interrumpidas {
        let _ = acceso_cola(cola)?.marcar_en_cola(&id);
    }

    // Instantánea: una operación que agota sus reintentos vuelve a `en_cola`,
    // pero no debe reprocesarse en la misma pasada (si no, nunca termina).
    let pendientes: Vec<OperacionCola> = {
        let guarda = acceso_cola(cola)?;
        guarda
            .todas()?
            .into_iter()
            .filter(|operacion| operacion.estado == crate::queue::EstadoCola::EnCola)
            .collect()
    };

    for operacion in &pendientes {
        sincronizar_una(cola, cliente, config, total_intentos, operacion, &mut resumen).await?;
    }

    Ok(resumen)
}

/// Sincroniza una operación y actualiza su estado final en la cola.
async fn sincronizar_una<C: ClienteApi>(
    cola: &Arc<Mutex<ColaLocal>>,
    cliente: &C,
    config: &ConfigReintento,
    total_intentos: usize,
    operacion: &OperacionCola,
    resumen: &mut ResumenSync,
) -> Result<(), ErrorSync> {
    let id = &operacion.id;

    for intento in 0..total_intentos {
        // Cada intento parte de `en_cola`: respeta las transiciones del modelo.
        acceso_cola(cola)?.marcar_enviando(id)?;

        match cliente
            .enviar(&operacion.tipo, &operacion.clave_idempotencia, &operacion.payload)
            .await
        {
            Ok(RespuestaApi::Creado(_)) => {
                guardar_sincronizado(cola, id)?;
                resumen.enviadas += 1;
                return Ok(());
            }
            Ok(RespuestaApi::Duplicado(_)) => {
                guardar_sincronizado(cola, id)?;
                resumen.duplicados += 1;
                return Ok(());
            }
            Ok(RespuestaApi::Conflicto(cuerpo)) => {
                manejar_409(cola, operacion, &cuerpo, resumen)?;
                return Ok(());
            }
            // 409 también puede llegar como Err desde el transporte.
            Err(ErrorSync::Api(409, cuerpo)) => {
                manejar_409(cola, operacion, &cuerpo, resumen)?;
                return Ok(());
            }
            Err(error) if reintentable(&error) => {
                acceso_cola(cola)?.marcar_en_cola(id)?;
                if intento + 1 == total_intentos {
                    resumen.fallidas += 1;
                    return Ok(());
                }
                // Retroceso exponencial: 500 ms, 1 s, 2 s… configurables en pruebas.
                sleep(Duration::from_millis(espera_para_intento(config, intento))).await;
            }
            Err(ErrorSync::Api(400, cuerpo))
                if es_desacuerdo_precio(&operacion.tipo, &cuerpo) =>
            {
                // Decisión (Critical 2): NO congelamos el total en el backend.
                // `orderService.ts` recalcula con precios vigentes; si el
                // precio subió desde el cobro offline, el 400 se reporta al
                // usuario como desacuerdo de precio y la operación vuelve a
                // `en_cola` para que la revise, en vez de fallar en silencio.
                acceso_cola(cola)?.marcar_en_cola(id)?;
                resumen.desacuerdos_precio += 1;
                return Ok(());
            }
            Err(_) => {
                // Un 4xx distinto de 409 no se reintenta, pero tampoco puede
                // quedarse en `enviando`: vuelve a la cola para revisarlo.
                acceso_cola(cola)?.marcar_en_cola(id)?;
                resumen.fallidas += 1;
                return Ok(());
            }
        }
    }

    Ok(())
}

/// Guarda la hora ISO en que la API confirmó la operación.
fn guardar_sincronizado(cola: &Arc<Mutex<ColaLocal>>, id: &str) -> Result<(), ErrorSync> {
    let cuando = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    acceso_cola(cola)?.marcar_sincronizado(id, &cuando)?;
    Ok(())
}

/// Un 400 de `pedido_mostrador` que mencione el monto recibido es un
/// desacuerdo de precio con el cobrado offline, no un fallo de red ni un
/// conflicto de menú. Se decides así para no alterar la lógica monetaria del
/// backend: el total sigue calculándose con los precios vigentes y el
/// desacuerdo se explica al cajero en el banner (Critical 2).
pub fn es_desacuerdo_precio(tipo: &str, cuerpo: &str) -> bool {
    tipo == "pedido_mostrador"
        && (cuerpo.contains("monto recibido es menor") || cuerpo.contains("montoRecibido"))
}

/// Convierte centavos enteros a la cadena decimal que exige `createCounterOrderSchema`.
fn centavos_a_decimal(centavos: i64) -> String {
    let signo = if centavos < 0 { "-" } else { "" };
    let absoluto = centavos.unsigned_abs();
    format!("{signo}{}.{:02}", absoluto / 100, absoluto % 100)
}

/// Traduce el payload guardado por `cola.ts` al contrato real de
/// `POST /api/counter/orders` (Critical 2). La cola guarda `montoRecibidoCentavos`
/// y `clienteNombre: null`, pero el schema exige `montoRecibido` como cadena
/// decimal y `clienteNombre` como string opcional; además `items` sólo admite
/// `menuDiaId` y `cantidad`.
pub fn cuerpo_counter_order(payload: &str) -> Result<String, ErrorSync> {
    let datos: Value = serde_json::from_str(payload)
        .map_err(|e| ErrorSync::Api(400, format!("cuerpo de cola inválido: {e}")))?;

    let items = datos
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| ErrorSync::Api(400, "faltan items en el pedido encolado".to_string()))?
        .iter()
        .map(|item| {
            let menu_dia_id = item.get("menuDiaId").and_then(Value::as_i64).ok_or_else(|| {
                ErrorSync::Api(400, "item sin menuDiaId válido".to_string())
            })?;
            let cantidad = item
                .get("cantidad")
                .and_then(Value::as_i64)
                .ok_or_else(|| ErrorSync::Api(400, "item sin cantidad válida".to_string()))?;
            Ok(serde_json::json!({ "menuDiaId": menu_dia_id, "cantidad": cantidad }))
        })
        .collect::<Result<Vec<Value>, ErrorSync>>()?;

    if items.is_empty() {
        return Err(ErrorSync::Api(
            400,
            "el pedido encolado no tiene items".to_string(),
        ));
    }

    let centavos = datos
        .get("montoRecibidoCentavos")
        .and_then(Value::as_i64)
        .ok_or_else(|| {
            ErrorSync::Api(400, "falta montoRecibidoCentavos en el pedido encolado".to_string())
        })?;
    if centavos <= 0 {
        return Err(ErrorSync::Api(
            400,
            "el monto recibido encolado debe ser mayor a 0".to_string(),
        ));
    }

    let mut cuerpo = serde_json::json!({
        "items": items,
        "montoRecibido": centavos_a_decimal(centavos),
    });
    if let Some(nombre) = datos
        .get("clienteNombre")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|nombre| !nombre.is_empty())
    {
        cuerpo["clienteNombre"] = serde_json::Value::String(nombre.to_string());
    }

    serde_json::to_string(&cuerpo)
        .map_err(|e| ErrorSync::Api(400, format!("no se pudo serializar el cuerpo: {e}")))
}

/// Cuerpo que se envía realmente según el tipo de operación.
pub fn cuerpo_para(tipo: &str, payload: &str) -> Result<String, ErrorSync> {
    match tipo {
        "pedido_mostrador" => cuerpo_counter_order(payload),
        "cambio_menu" => {
            let datos: Value = serde_json::from_str(payload)
                .map_err(|e| ErrorSync::Api(400, format!("cuerpo inválido: {e}")))?;
            let cambios = datos.get("cambios").cloned().unwrap_or(Value::Null);
            if !cambios.is_object() {
                return Err(ErrorSync::Api(
                    400,
                    "falta el objeto `cambios` en la operación de menú".to_string(),
                ));
            }
            serde_json::to_string(&cambios)
                .map_err(|e| ErrorSync::Api(400, format!("cuerpo inválido: {e}")))
        }
        // Los endpoints /start y /ready no leen el cuerpo; se envía `{}` para
        // no filtrar el payload interno de la cola a la API.
        _ => Ok("{}".to_string()),
    }
}

/// Método HTTP del endpoint real de cada operación (Critical 2 / Important 7).
pub fn metodo_para(tipo: &str) -> &'static str {
    match tipo {
        "cambio_menu" => "PATCH",
        _ => "POST",
    }
}

/// Clasifica un `200` según el tipo: sólo la creación de pedidos usa `200`
/// para señalar idempotencia; en cambios de estado y de menú es éxito normal
/// (Minor 11).
pub fn clasificar_ok(tipo: &str, cuerpo: String) -> RespuestaApi {
    if tipo == "pedido_mostrador" {
        RespuestaApi::Duplicado(cuerpo)
    } else {
        RespuestaApi::Creado(cuerpo)
    }
}

/// Detecta un 409 de menú y prepara el aviso para la interfaz (T037, FR-012).
///
/// Los endpoints reales `/api/admin/menu-day/:id` y `/api/dishes/:id` responden
/// hoy `{"error": "..."}` sin el valor remoto (no hay control optimista de
/// concurrencia), así que `valor_remoto` queda vacío: se anuncia la razón del
/// servidor y se deja claro que NO se sobrescribió nada. El código ya lee
/// `valorRemoto`/`valor_remoto`/`remoteValue` si el backend los añade, sin
/// inventar datos (aspiracional; ver contrato).
pub fn detectar_conflicto_menu(operacion: &OperacionCola, cuerpo: &str) -> Option<ConflictoMenu> {
    if operacion.tipo != "cambio_menu" {
        return None;
    }
    let datos: Value = serde_json::from_str(cuerpo).unwrap_or(Value::Null);
    let razon = datos
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or(cuerpo.trim())
        .trim()
        .to_string();
    if razon.is_empty() {
        return None;
    }

    let local: Value = serde_json::from_str(&operacion.payload).unwrap_or(Value::Null);
    let platillo = local
        .get("nombre")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            local
                .get("platilloId")
                .map(|valor| format!("platillo #{}", valor))
        })
        .unwrap_or_else(|| "platillo del menú".to_string());

    let valor_remoto = datos
        .get("valorRemoto")
        .or_else(|| datos.get("valor_remoto"))
        .or_else(|| datos.get("remoteValue"))
        .and_then(|valor| valor.as_str())
        .map(str::to_string);

    Some(ConflictoMenu {
        operacion_id: operacion.id.clone(),
        platillo,
        mensaje: format!(
            "Otra persona cambió el menú en la web: {razon}. No se sobrescribió tu cambio local."
        ),
        valor_remoto,
        detectado_en: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    })
}

/// Sólo un 409 de `cambio_menu` es un conflicto terminal (revisión US3).
///
/// Un duplicado de idempotencia ya se resuelve como `Duplicado` (200) y se
/// guarda como sincronizado. Otros 409 (validación, estado inválido, etc.)
/// vuelven a `en_cola` con un mensaje claro: no se pierden, no se reintentan en
/// la misma pasada y jamás se anuncia falsamente que se sincronizaron.
fn manejar_409(
    cola: &Arc<Mutex<ColaLocal>>,
    operacion: &OperacionCola,
    cuerpo: &str,
    resumen: &mut ResumenSync,
) -> Result<(), ErrorSync> {
    if operacion.tipo == "cambio_menu" {
        return guardar_conflicto(cola, operacion, cuerpo, resumen);
    }
    acceso_cola(cola)?.marcar_en_cola(&operacion.id)?;
    resumen.fallidas += 1;
    eprintln!(
        "La API rechazó {} ({}) con 409; queda en la cola para revisarse",
        operacion.tipo, operacion.id
    );
    Ok(())
}

/// Reserva el estado `conflicto` para respuestas 409 de cambio de menú.
/// El payload original se conserva: el conflicto nunca se resuelve sobrescribiendo.
fn guardar_conflicto(
    cola: &Arc<Mutex<ColaLocal>>,
    operacion: &OperacionCola,
    cuerpo: &str,
    resumen: &mut ResumenSync,
) -> Result<(), ErrorSync> {
    let aviso = detectar_conflicto_menu(operacion, cuerpo);
    {
        let guarda = acceso_cola(cola)?;
        guarda.marcar_conflicto(&operacion.id)?;
        if let Some(conflicto) = aviso {
            guarda.guardar_conflicto_menu(&conflicto)?;
        }
    }
    resumen.conflictos += 1;
    Ok(())
}

/// Cliente HTTP real contra la API desplegada en Render.
pub struct ClienteRender {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

impl ClienteRender {
    /// La URL y el JWT llegan desde variables de entorno, nunca del código.
    pub fn nuevo(base_url: String, token: String) -> Result<Self, ErrorSync> {
        if base_url.trim().is_empty() {
            return Err(ErrorSync::Configuracion(
                "falta la URL de la API de Render".to_string(),
            ));
        }
        if token.trim().is_empty() {
            return Err(ErrorSync::Configuracion(
                "falta el token de la sesión local".to_string(),
            ));
        }
        let http = reqwest::Client::builder()
            .build()
            .map_err(|e| ErrorSync::Configuracion(e.to_string()))?;
        Ok(Self {
            base_url,
            token,
            http,
        })
    }

    /// Ruta de la API según el tipo y los datos de la operación encolada.
    pub fn ruta_para(&self, tipo: &str, payload: &str) -> Result<String, ErrorSync> {
        if !TIPOS_VALIDOS.contains(&tipo) {
            return Err(ErrorSync::Cola(ErrorCola::TipoInvalido(tipo.to_string())));
        }
        match tipo {
            "pedido_mostrador" => Ok("/api/counter/orders".to_string()),
            "cambio_estado" => {
                let datos: Value = serde_json::from_str(payload)
                    .map_err(|e| ErrorSync::Api(400, format!("cuerpo inválido: {e}")))?;
                let pedido = datos
                    .get("pedidoId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ErrorSync::Api(400, "falta pedidoId".to_string()))?;
                let accion = datos
                    .get("accion")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ErrorSync::Api(400, "falta accion".to_string()))?;
                let (area, sufijo) = match accion {
                    "start" => ("kitchen", "start"),
                    "ready" => ("kitchen", "ready"),
                    "deliver" => ("counter", "deliver"),
                    "cancel" => ("counter", "cancel"),
                    otra => return Err(ErrorSync::Api(400, format!("acción inválida: {otra}"))),
                };
                Ok(format!("/api/{area}/orders/{pedido}/{sufijo}"))
            }
            // Endpoint REAL del administrador (Important 7): antes se enviaba
            // a `/api/admin/menu`, que no existe en `backend/src/app.ts`.
            "cambio_menu" => {
                let datos: Value = serde_json::from_str(payload)
                    .map_err(|e| ErrorSync::Api(400, format!("cuerpo inválido: {e}")))?;
                let id = datos
                    .get("platilloId")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| ErrorSync::Api(400, "falta platilloId".to_string()))?;
                let recurso = datos
                    .get("recurso")
                    .and_then(Value::as_str)
                    .unwrap_or("menu-day");
                match recurso {
                    "menu-day" => Ok(format!("/api/admin/menu-day/{id}")),
                    "dish" => Ok(format!("/api/dishes/{id}")),
                    otra => Err(ErrorSync::Api(
                        400,
                        format!("recurso de menú desconocido: {otra}"),
                    )),
                }
            }
            _ => Err(ErrorSync::Cola(ErrorCola::TipoInvalido(tipo.to_string()))),
        }
    }
}

impl ClienteApi for ClienteRender {
    async fn enviar(
        &self,
        tipo: &str,
        clave_idempotencia: &str,
        payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        let ruta = self.ruta_para(tipo, payload)?;
        let cuerpo = cuerpo_para(tipo, payload)?;
        let url = format!(
            "{}/{}",
            self.base_url.trim_end_matches('/'),
            ruta.trim_start_matches('/')
        );
        // El idempotency-key viaja en todas las operaciones, pero el backend
        // sólo lo persiste en la CREACIÓN de pedidos; en /start, /ready y en el
        // PATCH de menú no hay registro de clave (ver contrato).
        let respuesta = self
            .http
            .request(
                metodo_para(tipo).parse().map_err(|e| {
                    ErrorSync::Api(400, format!("método HTTP inválido: {e}"))
                })?,
                url,
            )
            .header("X-Idempotency-Key", clave_idempotencia)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .body(cuerpo)
            .send()
            .await
            .map_err(|e| ErrorSync::Red(e.to_string()))?;

        let estado = respuesta.status();
        let cuerpo = respuesta
            .text()
            .await
            .map_err(|e| ErrorSync::Red(e.to_string()))?;

        match estado {
            StatusCode::CREATED => Ok(RespuestaApi::Creado(cuerpo)),
            StatusCode::OK => Ok(clasificar_ok(tipo, cuerpo)),
            StatusCode::CONFLICT => Ok(RespuestaApi::Conflicto(cuerpo)),
            _ => Err(ErrorSync::Api(estado.as_u16(), cuerpo)),
        }
    }
}
