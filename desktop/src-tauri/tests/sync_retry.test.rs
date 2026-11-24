//! US3 / T032. Un reintento puede interrumpirse justo cuando la operación
//! estaba `enviando`: al reiniciar debe reanudarse con la MISMA clave, sin
//! duplicar el envío, y con retroceso exponencial entre intentos.

use std::sync::{Arc, Mutex};

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::sync::{
    configuracion, espera_para_intento, sincronizar_cola, ClienteApi, ConfigReintento, ErrorSync,
    RespuestaApi, ResumenSync,
};

fn operacion() -> OperacionCola {
    OperacionCola {
        id: "op-reanudar".to_string(),
        clave_idempotencia: "clave-reanudar".to_string(),
        tipo: "pedido_mostrador".to_string(),
        payload: r#"{"folioLocal":"MOS-REANUDAR","totalCentavos":8500}"#.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 1,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

fn config() -> ConfigReintento {
    ConfigReintento {
        intentos: 3,
        base_ms: 1,
    }
}

/// Cliente que registra cada clave recibida y puede fallar mientras esté
/// `caido`. Simula una interrupción de red sin servidor ni internet.
struct ClienteRed {
    caido: Arc<Mutex<bool>>,
    claves: Arc<Mutex<Vec<String>>>,
}

impl ClienteApi for ClienteRed {
    async fn enviar(
        &self,
        _tipo: &str,
        clave_idempotencia: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        self.claves.lock().unwrap().push(clave_idempotencia.to_string());
        if *self.caido.lock().unwrap() {
            return Err(ErrorSync::Red("sin conexión".to_string()));
        }
        Ok(RespuestaApi::Creado("PED-100".to_string()))
    }
}

#[tokio::test]
async fn una_operacion_atascada_en_enviando_se_reanuda_y_se_envia_una_sola_vez() {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion()).unwrap();
    // La app se cerró después de marcar `enviando`, antes de recibir respuesta.
    cola.lock().unwrap().marcar_enviando("op-reanudar").unwrap();

    let claves = Arc::new(Mutex::new(Vec::new()));
    let cliente = ClienteRed {
        caido: Arc::new(Mutex::new(false)),
        claves: claves.clone(),
    };

    let resumen = sincronizar_cola(&cola, &cliente, &config()).await.unwrap();

    assert_eq!(claves.lock().unwrap().as_slice(), ["clave-reanudar"]);
    assert_eq!(resumen.enviadas, 1);
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::Sincronizado);
    assert!(guardada.sincronizado_en.is_some());
}

#[tokio::test]
async fn un_fallo_y_la_reanudacion_usan_la_misma_clave_sin_duplicar() {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion()).unwrap();

    let caido = Arc::new(Mutex::new(true));
    let claves = Arc::new(Mutex::new(Vec::new()));
    let cliente = ClienteRed {
        caido: caido.clone(),
        claves: claves.clone(),
    };

    // Primera pasada: falla la red, la operación vuelve a la cola.
    let fallida = sincronizar_cola(&cola, &cliente, &config()).await.unwrap();
    assert_eq!(fallida, ResumenSync {
        enviadas: 0,
        duplicados: 0,
        conflictos: 0,
        fallidas: 1,
        desacuerdos_precio: 0,
    });
    assert_eq!(
        cola.lock().unwrap().todas().unwrap()[0].estado,
        EstadoCola::EnCola
    );

    // Vuelve la conexión: una sola pasada exitosa con la clave original.
    *caido.lock().unwrap() = false;
    claves.lock().unwrap().clear();
    let resumen = sincronizar_cola(&cola, &cliente, &config()).await.unwrap();

    assert_eq!(claves.lock().unwrap().as_slice(), ["clave-reanudar"]);
    assert_eq!(resumen.enviadas, 1);
    assert_eq!(resumen.duplicados, 0);
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::Sincronizado);
    assert_eq!(guardada.clave_idempotencia, "clave-reanudar");
}

#[test]
fn el_retroceso_es_exponencial_y_esta_acotado() {
    let config = configuracion(4, 500);
    assert_eq!(espera_para_intento(&config, 0), 500);
    assert_eq!(espera_para_intento(&config, 1), 1_000);
    assert_eq!(espera_para_intento(&config, 2), 2_000);
    assert_eq!(espera_para_intento(&config, 3), 4_000);
    // Un número de intentos desbordado no debe desbordar la duración.
    assert_eq!(espera_para_intento(&config, 80), u64::MAX);
}
