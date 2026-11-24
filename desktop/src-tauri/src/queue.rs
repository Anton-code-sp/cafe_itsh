//! Cola local de operaciones pendientes (esquema `ColaLocal` del modelo de datos).
//!
//! Un único archivo SQLite en la máquina anfitriona es la fuente de verdad
//! compartida; cada operación lleva su clave de idempotencia para que el
//! reintento contra la API nunca duplique un pedido.

use std::path::Path;

use chrono::DateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::websocket::{self, CanalEventos, TipoEvento};

/// Tipos de operación admitidos por la cola.
pub const TIPOS_VALIDOS: [&str; 3] = ["pedido_mostrador", "cambio_estado", "cambio_menu"];

/// Estados permitidos de una operación en la cola.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoCola {
    EnCola,
    Enviando,
    Sincronizado,
    Conflicto,
}

impl EstadoCola {
    pub fn as_str(&self) -> &'static str {
        match self {
            EstadoCola::EnCola => "en_cola",
            EstadoCola::Enviando => "enviando",
            EstadoCola::Sincronizado => "sincronizado",
            EstadoCola::Conflicto => "conflicto",
        }
    }

    /// Convierte el valor guardado en SQLite al tipo Rust.
    pub fn desde_str(valor: &str) -> Result<Self, ErrorCola> {
        match valor {
            "en_cola" => Ok(EstadoCola::EnCola),
            "enviando" => Ok(EstadoCola::Enviando),
            "sincronizado" => Ok(EstadoCola::Sincronizado),
            "conflicto" => Ok(EstadoCola::Conflicto),
            otro => Err(ErrorCola::EstadoInvalido(otro.to_string())),
        }
    }
}

/// Una operación pendiente de enviar a la API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperacionCola {
    pub id: String,
    pub clave_idempotencia: String,
    pub tipo: String,
    pub payload: String,
    pub estado: EstadoCola,
    pub intentos: i64,
    pub creado_en: String,
    pub sincronizado_en: Option<String>,
}

/// Aviso de un cambio de menú que otra persona modificó desde la web (T037).
/// Se guarda aparte de la operación: el payload local NUNCA se sobrescribe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictoMenu {
    pub operacion_id: String,
    pub platillo: String,
    pub mensaje: String,
    /// El endpoint actual del administrador sólo devuelve `{"error": "..."}` en
    /// el 409; cuando incluya el valor remoto se mostrará aquí. Hoy es `None`
    /// y el diálogo lo explica en vez de inventar un dato.
    pub valor_remoto: Option<String>,
    pub detectado_en: String,
}

/// Errores de la cola local, siempre en español y sin detalles internos.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ErrorCola {
    #[error("no se pudo abrir la base local: {0}")]
    Abrir(String),
    #[error("no se pudo preparar la cola: {0}")]
    Migrar(String),
    #[error("no se pudo guardar la operación: {0}")]
    Guardar(String),
    #[error("no se pudo consultar la cola: {0}")]
    Consultar(String),
    #[error("la operación {0} no existe en la cola")]
    NoExiste(String),
    #[error("el tipo {0} no es válido; use pedido_mostrador, cambio_estado o cambio_menu")]
    TipoInvalido(String),
    #[error("el estado {0} no es válido")]
    EstadoInvalido(String),
    #[error("transición inválida: de {0} a {1}")]
    TransicionInvalida(String, String),
    #[error("la hora {0} no tiene formato ISO")]
    HoraInvalida(String),
}

/// Transiciones permitidas por `data-model.md`:
/// `en_cola → enviando → sincronizado`, ante fallo o conflicto
/// `enviando → en_cola` o `enviando → conflicto`, y una vez revisado el
/// desacuerdo `conflicto → en_cola` para reenviar el cambio local.
pub fn transicion_valida(desde: EstadoCola, hacia: EstadoCola) -> bool {
    matches!(
        (desde, hacia),
        (EstadoCola::EnCola, EstadoCola::Enviando)
            | (EstadoCola::Enviando, EstadoCola::Sincronizado)
            | (EstadoCola::Enviando, EstadoCola::EnCola)
            | (EstadoCola::Enviando, EstadoCola::Conflicto)
            | (EstadoCola::Conflicto, EstadoCola::EnCola)
    )
}

/// Valida que la hora pueda compararse y mostrarse como ISO 8601.
fn validar_hora(hora: &str) -> Result<(), ErrorCola> {
    DateTime::parse_from_rfc3339(hora)
        .map(|_| ())
        .map_err(|_| ErrorCola::HoraInvalida(hora.to_string()))
}

/// Cola local respaldada por un único archivo SQLite.
pub struct ColaLocal {
    conexion: Connection,
    /// Canal opcional: las pruebas sin red y los usos antiguos no difunden.
    eventos: Option<CanalEventos>,
}

impl ColaLocal {
    /// Abre una base en memoria: útil para pruebas sin archivos ni red.
    pub fn en_memoria() -> Result<Self, ErrorCola> {
        let cola = Self {
            conexion: Connection::open_in_memory().map_err(|e| ErrorCola::Abrir(e.to_string()))?,
            eventos: None,
        };
        cola.migrar()?;
        Ok(cola)
    }

    /// Igual que `en_memoria`, pero difunde los eventos al guardar (T023).
    pub fn en_memoria_con_eventos(eventos: CanalEventos) -> Self {
        let cola = Self {
            conexion: Connection::open_in_memory().expect("la base en memoria debe abrirse"),
            eventos: Some(eventos),
        };
        cola.migrar().expect("debe prepararse la cola en memoria");
        cola
    }

    /// Abre (o crea) el archivo de la cola compartida en la máquina anfitriona.
    pub fn abrir(ruta: &Path) -> Result<Self, ErrorCola> {
        Self::abrir_interno(ruta, None)
    }

    /// Abre la cola compartida conectada al difusor de la LAN (T025).
    pub fn abrir_con_eventos(ruta: &Path, eventos: CanalEventos) -> Result<Self, ErrorCola> {
        Self::abrir_interno(ruta, Some(eventos))
    }

    fn abrir_interno(ruta: &Path, eventos: Option<CanalEventos>) -> Result<Self, ErrorCola> {
        if let Some(carpeta) = ruta.parent() {
            std::fs::create_dir_all(carpeta)
                .map_err(|e| ErrorCola::Abrir(e.to_string()))?;
        }
        let cola = Self {
            conexion: Connection::open(ruta).map_err(|e| ErrorCola::Abrir(e.to_string()))?,
            eventos,
        };
        cola.migrar()?;
        Ok(cola)
    }

    /// Crea la tabla de operaciones y sus índices si aún no existen.
    pub fn migrar(&self) -> Result<(), ErrorCola> {
        self.conexion
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS cola_local (
                    id                 TEXT PRIMARY KEY NOT NULL,
                    clave_idempotencia TEXT NOT NULL UNIQUE,
                    tipo               TEXT NOT NULL,
                    payload            TEXT NOT NULL,
                    estado             TEXT NOT NULL CHECK (estado IN
                        ('en_cola', 'enviando', 'sincronizado', 'conflicto')),
                    intentos           INTEGER NOT NULL DEFAULT 0,
                    creado_en          TEXT NOT NULL,
                    sincronizado_en    TEXT
                 );
                 CREATE INDEX IF NOT EXISTS idx_cola_estado ON cola_local(estado);
                 CREATE INDEX IF NOT EXISTS idx_cola_creado ON cola_local(creado_en);
                  CREATE TABLE IF NOT EXISTS conflicto_menu (
                      operacion_id  TEXT PRIMARY KEY NOT NULL,
                      platillo      TEXT NOT NULL,
                      mensaje       TEXT NOT NULL,
                      valor_remoto  TEXT,
                      detectado_en  TEXT NOT NULL
                  );",
            )
            .map_err(|e| ErrorCola::Migrar(e.to_string()))
    }

    /// Inserta una operación nueva, validando tipo, hora y clave única.
    pub fn encolar(&self, operacion: &OperacionCola) -> Result<(), ErrorCola> {
        if !TIPOS_VALIDOS.contains(&operacion.tipo.as_str()) {
            return Err(ErrorCola::TipoInvalido(operacion.tipo.clone()));
        }
        validar_hora(&operacion.creado_en)?;
        let hora_sync = match &operacion.sincronizado_en {
            Some(hora) => {
                validar_hora(hora)?;
                Some(hora.as_str())
            }
            None => None,
        };

        self.conexion
            .execute(
                "INSERT INTO cola_local
                    (id, clave_idempotencia, tipo, payload, estado, intentos,
                     creado_en, sincronizado_en)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    operacion.id,
                    operacion.clave_idempotencia,
                    operacion.tipo,
                    operacion.payload,
                    operacion.estado.as_str(),
                    operacion.intentos,
                    operacion.creado_en,
                    hora_sync,
                ],
            )
            .map(|_| ())
            .map_err(|e| ErrorCola::Guardar(e.to_string()))?;

        // Sólo se difunde aquí, en la inserción nueva. `encolar_idempotente`
        // no llama a `encolar` cuando la clave ya existía, de modo que un
        // reintento nunca repite el evento ni cambia el folio.
        self.difundir(&operacion);
        Ok(())
    }

    /// Avisa a la cocina en cuanto un pedido o un cambio de estado entra en
    /// la cola compartida. Un fallo de difusión no deshace la escritura: el
    /// sondeo de respaldo terminará reflejando el cambio.
    fn difundir(&self, operacion: &OperacionCola) {
        let Some(canal) = &self.eventos else { return };
        let datos: serde_json::Value =
            serde_json::from_str(&operacion.payload).unwrap_or(serde_json::Value::Null);
        let texto = |clave: &str| {
            datos
                .get(clave)
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        };

        let resultado = match operacion.tipo.as_str() {
            "pedido_mostrador" => {
                let folio = texto("folioLocal").unwrap_or_else(|| operacion.id.clone());
                websocket::emitir(
                    canal,
                    TipoEvento::PedidoCreado,
                    Some(folio.clone()),
                    serde_json::json!({
                        "folio": folio,
                        "origen": datos.get("origen").and_then(serde_json::Value::as_str)
                            .unwrap_or("mostrador"),
                        "estado": "en_cola",
                        "registradoEn": operacion.creado_en,
                    }),
                )
            }
            "cambio_estado" => {
                let folio = texto("pedidoId").unwrap_or_else(|| operacion.id.clone());
                let estado = texto("estado").unwrap_or_default();
                websocket::emitir_pedido_actualizado(
                    canal,
                    &folio,
                    &estado,
                    texto("accion").as_deref(),
                )
            }
            // Los cambios de menú no afectan a la cola de cocina.
            _ => return,
        };
        if let Err(error) = resultado {
            eprintln!("No se pudo difundir el evento de la cola: {error}");
        }
    }

    /// Guarda la operación o devuelve la que ya existe con la misma clave de
    /// idempotencia. El cliente genera esa clave con UUID antes de encolar y la
    /// reutiliza en cada reintento, de modo que un fallo de red nunca duplica
    /// el pedido ni cambia el folio que vio el cajero.
    pub fn encolar_idempotente(
        &self,
        operacion: &OperacionCola,
    ) -> Result<OperacionCola, ErrorCola> {
        if let Some(existente) = self.por_clave(&operacion.clave_idempotencia)? {
            return Ok(existente);
        }
        self.encolar(operacion)?;
        Ok(operacion.clone())
    }

    /// Busca una operación por la clave de idempotencia generada en el cliente.
    pub fn por_clave(&self, clave: &str) -> Result<Option<OperacionCola>, ErrorCola> {
        self.conexion
            .query_row(
                "SELECT id, clave_idempotencia, tipo, payload, estado, intentos,
                        creado_en, sincronizado_en
                 FROM cola_local WHERE clave_idempotencia = ?1",
                params![clave],
                fila_a_operacion,
            )
            .optional()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// Devuelve la primera operación pendiente, si la hay.
    pub fn siguiente_pendiente(&self) -> Result<Option<OperacionCola>, ErrorCola> {
        self.conexion
            .query_row(
                "SELECT id, clave_idempotencia, tipo, payload, estado, intentos,
                        creado_en, sincronizado_en
                 FROM cola_local WHERE estado = 'en_cola'
                 ORDER BY creado_en, id LIMIT 1",
                [],
                fila_a_operacion,
            )
            .optional()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// Operaciones que quedaron `enviando` al interrumpirse una pasada.
    /// `sync.rs` las devuelve a `en_cola` para reanudar el envío sin duplicar.
    pub fn enviando(&self) -> Result<Vec<OperacionCola>, ErrorCola> {
        let mut sentencia = self
            .conexion
            .prepare(
                "SELECT id, clave_idempotencia, tipo, payload, estado, intentos,
                        creado_en, sincronizado_en
                 FROM cola_local WHERE estado = 'enviando'
                 ORDER BY creado_en, id",
            )
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        let filas = sentencia
            .query_map([], fila_a_operacion)
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        filas.collect::<Result<Vec<_>, _>>()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// Todas las operaciones, ordenadas por fecha de captura.
    pub fn todas(&self) -> Result<Vec<OperacionCola>, ErrorCola> {
        let mut sentencia = self
            .conexion
            .prepare(
                "SELECT id, clave_idempotencia, tipo, payload, estado, intentos,
                        creado_en, sincronizado_en
                 FROM cola_local ORDER BY creado_en, id",
            )
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        let filas = sentencia
            .query_map([], fila_a_operacion)
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        filas.collect::<Result<Vec<_>, _>>()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// Pasa la operación a `enviando` antes de contactar a la API.
    pub fn marcar_enviando(&self, id: &str) -> Result<(), ErrorCola> {
        self.cambiar_estado(id, "enviando", None)
    }

    /// Regresa la operación a `en_cola` y aumenta el número de intentos.
    /// Sólo es válido desde `enviando`, según el modelo de datos.
    pub fn marcar_en_cola(&self, id: &str) -> Result<(), ErrorCola> {
        self.validar_transicion(id, EstadoCola::EnCola)?;
        let cambiadas = self
            .conexion
            .execute(
                "UPDATE cola_local
                 SET estado = 'en_cola', intentos = intentos + 1
                 WHERE id = ?1 AND estado = 'enviando'",
                params![id],
            )
            .map_err(|e| ErrorCola::Guardar(e.to_string()))?;
        if cambiadas == 0 {
            return Err(ErrorCola::TransicionInvalida(
                "enviando".to_string(),
                "en_cola".to_string(),
            ));
        }
        Ok(())
    }

    /// Marca la operación como sincronizada con la hora de confirmación.
    pub fn marcar_sincronizado(&self, id: &str, cuando: &str) -> Result<(), ErrorCola> {
        validar_hora(cuando)?;
        self.cambiar_estado(id, "sincronizado", Some(cuando))
    }

    /// Marca la operación en conflicto para mostrar la diferencia al usuario.
    pub fn marcar_conflicto(&self, id: &str) -> Result<(), ErrorCola> {
        self.cambiar_estado(id, "conflicto", None)
    }

    /// Guarda el aviso de conflicto sin tocar el payload de la operación.
    pub fn guardar_conflicto_menu(
        &self,
        conflicto: &ConflictoMenu,
    ) -> Result<(), ErrorCola> {
        validar_hora(&conflicto.detectado_en)?;
        self.conexion
            .execute(
                "INSERT INTO conflicto_menu
                    (operacion_id, platillo, mensaje, valor_remoto, detectado_en)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(operacion_id) DO UPDATE SET
                    platillo = excluded.platillo, mensaje = excluded.mensaje,
                    valor_remoto = excluded.valor_remoto, detectado_en = excluded.detectado_en",
                params![
                    conflicto.operacion_id,
                    conflicto.platillo,
                    conflicto.mensaje,
                    conflicto.valor_remoto,
                    conflicto.detectado_en,
                ],
            )
            .map(|_| ())
            .map_err(|e| ErrorCola::Guardar(e.to_string()))
    }

    /// Conflictos pendientes de revisar en la interfaz.
    pub fn consultar_conflictos_menu(&self) -> Result<Vec<ConflictoMenu>, ErrorCola> {
        let mut sentencia = self
            .conexion
            .prepare(
                "SELECT operacion_id, platillo, mensaje, valor_remoto, detectado_en
                 FROM conflicto_menu ORDER BY detectado_en, operacion_id",
            )
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        let filas = sentencia
            .query_map([], |fila| {
                Ok(ConflictoMenu {
                    operacion_id: fila.get(0)?,
                    platillo: fila.get(1)?,
                    mensaje: fila.get(2)?,
                    valor_remoto: fila.get(3)?,
                    detectado_en: fila.get(4)?,
                })
            })
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        filas.collect::<Result<Vec<_>, _>>()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// El usuario ya leyó el aviso. La operación sigue en `conflicto`: el
    /// conflicto no se resuelve borrando el dato ni sobrescribiéndolo.
    pub fn descartar_conflicto_menu(&self, operacion_id: &str) -> Result<(), ErrorCola> {
        self.conexion
            .execute(
                "DELETE FROM conflicto_menu WHERE operacion_id = ?1",
                params![operacion_id],
            )
            .map(|_| ())
            .map_err(|e| ErrorCola::Guardar(e.to_string()))
    }

    /// Reenvía un cambio revisado: vuelve a `en_cola` conservando payload y clave,
    /// y retira el aviso. No sobrescribe nada del dato remoto.
    pub fn reintentar_conflicto_menu(&self, operacion_id: &str) -> Result<(), ErrorCola> {
        self.validar_transicion(operacion_id, EstadoCola::EnCola)?;
        let cambiadas = self
            .conexion
            .execute(
                "UPDATE cola_local SET estado = 'en_cola', intentos = intentos + 1
                 WHERE id = ?1 AND estado = 'conflicto'",
                params![operacion_id],
            )
            .map_err(|e| ErrorCola::Guardar(e.to_string()))?;
        if cambiadas == 0 {
            return Err(ErrorCola::TransicionInvalida(
                "conflicto".to_string(),
                "en_cola".to_string(),
            ));
        }
        self.descartar_conflicto_menu(operacion_id)
    }

    /// Cuenta las operaciones en un estado dado.
    pub fn contar_por_estado(&self, estado: EstadoCola) -> Result<i64, ErrorCola> {
        self.conexion
            .query_row(
                "SELECT COUNT(*) FROM cola_local WHERE estado = ?1",
                params![estado.as_str()],
                |fila| fila.get::<_, i64>(0),
            )
            .map_err(|e| ErrorCola::Consultar(e.to_string()))
    }

    /// Cambia el estado y, si aplica, guarda la hora de sincronización.
    fn cambiar_estado(
        &self,
        id: &str,
        estado: &str,
        sincronizado_en: Option<&str>,
    ) -> Result<(), ErrorCola> {
        let destino = EstadoCola::desde_str(estado)?;
        self.validar_transicion(id, destino)?;
        let cambiadas = self
            .conexion
            .execute(
                "UPDATE cola_local SET estado = ?2,
                        sincronizado_en = COALESCE(?3, sincronizado_en)
                 WHERE id = ?1",
                params![id, estado, sincronizado_en],
            )
            .map_err(|e| ErrorCola::Guardar(e.to_string()))?;
        if cambiadas == 0 {
            return Err(ErrorCola::NoExiste(id.to_string()));
        }
        Ok(())
    }

    /// Estado actual de una operación y comprobación de la transición.
    fn validar_transicion(&self, id: &str, destino: EstadoCola) -> Result<(), ErrorCola> {
        let actual: Option<String> = self
            .conexion
            .query_row(
                "SELECT estado FROM cola_local WHERE id = ?1",
                params![id],
                |fila| fila.get(0),
            )
            .optional()
            .map_err(|e| ErrorCola::Consultar(e.to_string()))?;
        let actual = actual.ok_or_else(|| ErrorCola::NoExiste(id.to_string()))?;
        let actual = EstadoCola::desde_str(&actual)?;
        if transicion_valida(actual, destino) {
            Ok(())
        } else {
            Err(ErrorCola::TransicionInvalida(
                actual.as_str().to_string(),
                destino.as_str().to_string(),
            ))
        }
    }
}

/// Construye una operación a partir de una fila de SQLite.
fn fila_a_operacion(fila: &rusqlite::Row<'_>) -> rusqlite::Result<OperacionCola> {
    let estado: String = fila.get(4)?;
    Ok(OperacionCola {
        id: fila.get(0)?,
        clave_idempotencia: fila.get(1)?,
        tipo: fila.get(2)?,
        payload: fila.get(3)?,
        estado: EstadoCola::desde_str(&estado).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
        })?,
        intentos: fila.get(5)?,
        creado_en: fila.get(6)?,
        sincronizado_en: fila.get(7)?,
    })
}
