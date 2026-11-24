//! Pruebas del envío con idempotencia y reintento (T014), antes del código.

use std::sync::{Arc, Mutex};

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::sync::{ClienteApi, ConfigReintento, ErrorSync, RespuestaApi, ResumenSync};

#[derive(Debug, Clone)]
struct Llamada {
    clave: String,
    tipo: String,
}

/// Cliente falso: falla `fallos` veces y luego responde `respuesta`.
struct ClienteFalso {
    fallos: usize,
    respuesta: RespuestaApi,
    llamadas: Arc<Mutex<Vec<Llamada>>>,
}

impl ClienteApi for ClienteFalso {
    async fn enviar(
        &self,
        tipo: &str,
        clave_idempotencia: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        let mut llamadas = self.llamadas.lock().unwrap();
        llamadas.push(Llamada {
            clave: clave_idempotencia.to_string(),
            tipo: tipo.to_string(),
        });
        if llamadas.len() <= self.fallos {
            Err(ErrorSync::Red("sin conexión".to_string()))
        } else {
            Ok(self.respuesta.clone())
        }
    }
}

fn operacion() -> OperacionCola {
    OperacionCola {
        id: "op-sync".to_string(),
        clave_idempotencia: "clave-idempotente".to_string(),
        tipo: "pedido_mostrador".to_string(),
        payload: r#"{"folioLocal":"MOS-9"}"#.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

fn config() -> ConfigReintento {
    ConfigReintento {
        intentos: 4,
        base_ms: 1,
    }
}

async fn ejecutar(cliente: ClienteFalso) -> (Arc<Mutex<ColaLocal>>, ResumenSync) {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion()).unwrap();
    let resumen = desktop::sync::sincronizar_cola(&cola, &cliente, &config())
        .await
        .expect("la sincronización no debe fallar de forma global");
    (cola, resumen)
}

#[tokio::test]
async fn reintenta_y_marca_sincronizado_con_la_misma_clave() {
    let llamadas = Arc::new(Mutex::new(Vec::new()));
    let cliente = ClienteFalso {
        fallos: 2,
        respuesta: RespuestaApi::Creado("PED-1".to_string()),
        llamadas: llamadas.clone(),
    };

    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(llamadas.lock().unwrap().len(), 3, "dos fallos y un éxito");
    assert!(
        llamadas
            .lock()
            .unwrap()
            .iter()
            .all(|llamada| llamada.clave == "clave-idempotente"),
        "todos los reintentos llevan la misma clave de idempotencia"
    );

    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::Sincronizado);
    assert!(guardada.sincronizado_en.is_some());
    assert_eq!(guardada.intentos, 2);
    assert_eq!(resumen, ResumenSync {
        enviadas: 1,
        duplicados: 0,
        conflictos: 0,
        fallidas: 0,
    });
}

#[tokio::test]
async fn una_respuesta_duplicada_también_cuenta_como_enviada() {
    let llamadas = Arc::new(Mutex::new(Vec::new()));
    let cliente = ClienteFalso {
        fallos: 0,
        respuesta: RespuestaApi::Duplicado("MOS-9".to_string()),
        llamadas,
    };

    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::Sincronizado);
    assert_eq!(resumen.duplicados, 1);
}

#[tokio::test]
async fn un_conflicto_se_guarda_sin_sobrescribir() {
    let cliente = ClienteFalso {
        fallos: 0,
        respuesta: RespuestaApi::Conflicto("el precio remoto cambió".to_string()),
        llamadas: Arc::new(Mutex::new(Vec::new())),
    };

    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::Conflicto);
    assert_eq!(resumen.conflictos, 1);
}

#[tokio::test]
async fn si_se_agotan_los_intentos_la_operacion_vuelve_a_la_cola() {
    let cliente = ClienteFalso {
        fallos: 100,
        respuesta: RespuestaApi::Creado("PED-2".to_string()),
        llamadas: Arc::new(Mutex::new(Vec::new())),
    };

    let (cola, resumen) = ejecutar(cliente).await;
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::EnCola);
    assert_eq!(guardada.intentos, 4, "un intento por cada reintento configurado");
    assert_eq!(resumen.fallidas, 1);
}

#[test]
fn mapea_las_rutas_del_contrato() {
    let cliente = desktop::sync::ClienteRender::nuevo(
        "https://api.ejemplo.test".to_string(),
        "jwt-de-prueba".to_string(),
    )
    .unwrap();
    assert_eq!(
        cliente
            .ruta_para("pedido_mostrador", r#"{"folioLocal":"MOS-1"}"#)
            .unwrap(),
        "/api/counter/orders"
    );
    assert_eq!(
        cliente
            .ruta_para("cambio_estado", r#"{"pedidoId":"PED-1","accion":"start"}"#)
            .unwrap(),
        "/api/kitchen/orders/PED-1/start"
    );
    assert_eq!(
        cliente
            .ruta_para("cambio_menu", r#"{"platilloId":3}"#)
            .unwrap(),
        "/api/admin/menu"
    );
}
