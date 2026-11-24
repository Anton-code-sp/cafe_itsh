//! Pruebas del envío con idempotencia y reintento (T014), antes del código.

use std::sync::{Arc, Mutex};

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::sync::{
    cuerpo_para, ClienteApi, ConfigReintento, ErrorSync, RespuestaApi, ResumenSync,
};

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

fn operacion_menu() -> OperacionCola {
    let mut operacion = operacion();
    operacion.tipo = "cambio_menu".to_string();
    operacion.payload = r#"{"platilloId":12,"nombre":"Café de olla"}"#.to_string();
    operacion
}

fn config() -> ConfigReintento {
    ConfigReintento {
        intentos: 4,
        base_ms: 1,
    }
}

/// Cliente que devuelve una respuesta distinta en cada llamada.
struct ClientePorPasos {
    pasos: Vec<Result<RespuestaApi, ErrorSync>>,
    llamadas: Arc<Mutex<usize>>,
}

impl ClienteApi for ClientePorPasos {
    async fn enviar(
        &self,
        _tipo: &str,
        _clave_idempotencia: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        let mut contador = self.llamadas.lock().unwrap();
        let indice = *contador;
        *contador += 1;
        drop(contador);
        match self.pasos.get(indice) {
            Some(paso) => paso.clone(),
            None => Ok(RespuestaApi::Creado("PED-1".to_string())),
        }
    }
}

async fn ejecutar<C: ClienteApi>(cliente: C) -> (Arc<Mutex<ColaLocal>>, ResumenSync) {
    ejecutar_con(cliente, operacion()).await
}

async fn ejecutar_con<C: ClienteApi>(
    cliente: C,
    operacion: OperacionCola,
) -> (Arc<Mutex<ColaLocal>>, ResumenSync) {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion).unwrap();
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
            .all(|llamada| {
                llamada.clave == "clave-idempotente" && llamada.tipo == "pedido_mostrador"
            }),
        "todos los reintentos llevan la misma clave de idempotencia y tipo"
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
        desacuerdos_precio: 0,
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
async fn un_conflicto_de_menu_se_guarda_sin_sobrescribir() {
    let cliente = ClienteFalso {
        fallos: 0,
        respuesta: RespuestaApi::Conflicto("el precio remoto cambió".to_string()),
        llamadas: Arc::new(Mutex::new(Vec::new())),
    };

    let (cola, resumen) = ejecutar_con(cliente, operacion_menu()).await;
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

#[tokio::test]
async fn un_500_se_reintenta_y_nunca_se_marca_como_conflicto() {
    let llamadas = Arc::new(Mutex::new(0));
    let cliente = ClientePorPasos {
        pasos: vec![
            Err(ErrorSync::Api(500, "falló el servidor".to_string())),
            Err(ErrorSync::Api(503, "no disponible".to_string())),
        ],
        llamadas: llamadas.clone(),
    };

    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(*llamadas.lock().unwrap(), 3, "dos 5xx y un éxito");
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::Sincronizado);
    assert_eq!(guardada.intentos, 2);
    assert_eq!(resumen.conflictos, 0);
    assert_eq!(resumen.enviadas, 1);
}

#[tokio::test]
async fn un_500_persistente_vuelve_a_la_cola_para_reintentarse_despues() {
    let cliente = ClientePorPasos {
        pasos: vec![Err(ErrorSync::Api(500, "falló".to_string())); 4],
        llamadas: Arc::new(Mutex::new(0)),
    };

    let (cola, resumen) = ejecutar(cliente).await;
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::EnCola);
    assert_eq!(guardada.intentos, 4);
    assert_eq!(resumen.fallidas, 1);
    assert_eq!(resumen.conflictos, 0, "un 5xx no es un conflicto");
}

#[tokio::test]
async fn solo_un_409_de_menu_marca_conflicto() {
    let llamadas = Arc::new(Mutex::new(0));
    let cliente = ClientePorPasos {
        pasos: vec![Err(ErrorSync::Api(409, "platillo publicado".to_string()))],
        llamadas: llamadas.clone(),
    };
    let (cola, resumen) = ejecutar_con(cliente, operacion_menu()).await;
    assert_eq!(*llamadas.lock().unwrap(), 1);
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::Conflicto);
    assert_eq!(resumen.conflictos, 1);

    // Un 400 no es conflicto: vuelve a la cola y no se reintenta en esta pasada.
    let llamadas = Arc::new(Mutex::new(0));
    let cliente = ClientePorPasos {
        pasos: vec![Err(ErrorSync::Api(400, "cabecera inválida".to_string()))],
        llamadas: llamadas.clone(),
    };
    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(*llamadas.lock().unwrap(), 1);
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::EnCola);
    assert_eq!(resumen.conflictos, 0);
    assert_eq!(resumen.fallidas, 1);
}

#[tokio::test]
async fn un_409_que_no_es_de_menu_vuelve_a_la_cola_sin_ser_conflicto_terminal() {
    let llamadas = Arc::new(Mutex::new(0));
    let cliente = ClientePorPasos {
        pasos: vec![Err(ErrorSync::Api(409, "folio cambiado".to_string()))],
        llamadas: llamadas.clone(),
    };
    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(*llamadas.lock().unwrap(), 1, "no se reintenta en la misma pasada");
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::EnCola);
    assert_eq!(resumen.conflictos, 0, "un 409 de pedido no es un conflicto de menú");
    assert_eq!(resumen.fallidas, 1);

    // Lo mismo si el transporte entrega el 409 como RespuestaApi::Conflicto.
    let cliente = ClienteFalso {
        fallos: 0,
        respuesta: RespuestaApi::Conflicto("estado inválido".to_string()),
        llamadas: Arc::new(Mutex::new(Vec::new())),
    };
    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(cola.lock().unwrap().todas().unwrap()[0].estado, EstadoCola::EnCola);
    assert_eq!(resumen.conflictos, 0);
    assert_eq!(resumen.fallidas, 1);
}

#[tokio::test]
async fn un_mutex_envenenado_no_deja_la_operacion_en_enviando() {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion()).unwrap();

    let otra = cola.clone();
    let _ = std::panic::catch_unwind(move || {
        let _guarda = otra.lock().unwrap();
        panic!("pánico simulado en otro hilo");
    });

    let cliente = ClienteFalso {
        fallos: 0,
        respuesta: RespuestaApi::Creado("PED-3".to_string()),
        llamadas: Arc::new(Mutex::new(Vec::new())),
    };
    let resumen = desktop::sync::sincronizar_cola(&cola, &cliente, &config())
        .await
        .expect("el mutex envenenado debe recuperarse");

    let guarda = cola.lock().unwrap_or_else(|envenenado| envenenado.into_inner());
    assert_eq!(guarda.todas().unwrap()[0].estado, EstadoCola::Sincronizado);
    assert_eq!(resumen.enviadas, 1);
}

#[test]
fn no_se_anuncia_en_linea_si_hay_conflictos_o_fallos() {
    assert!(desktop::sync::en_linea(&ResumenSync::default()));
    assert!(!desktop::sync::en_linea(&ResumenSync {
        conflictos: 1,
        ..ResumenSync::default()
    }));
    assert!(!desktop::sync::en_linea(&ResumenSync {
        fallidas: 1,
        ..ResumenSync::default()
    }));
    assert!(desktop::sync::en_linea(&ResumenSync {
        duplicados: 1,
        ..ResumenSync::default()
    }));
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
            .ruta_para("cambio_menu", r#"{"platilloId":3,"cambios":{"precio":45}}"#)
            .unwrap(),
        "/api/admin/menu-day/3"
    );
    assert_eq!(
        cliente
            .ruta_para(
                "cambio_menu",
                r#"{"platilloId":9,"recurso":"dish","cambios":{"activo":false}}"#
            )
            .unwrap(),
        "/api/dishes/9"
    );
    let cuerpo = cuerpo_para(
        "cambio_menu",
        r#"{"platilloId":9,"recurso":"dish","cambios":{"activo":false}}"#,
    )
    .unwrap();
    assert_eq!(cuerpo, r#"{"activo":false}"#);
}

/// El payload exacto que guarda `cola.ts`, convertido al contrato de la API.
#[test]
fn traduce_el_payload_de_la_cola_al_contrato_real() {
    let cola = r#"{
        "folioLocal":"MOS-20261123-AB12",
        "origen":"mostrador",
        "estado":"en_cola",
        "items":[
            {"menuDiaId":12,"cantidad":2,"nombre":"Café","precioCentavos":3500},
            {"menuDiaId":7,"cantidad":1,"nombre":"Pan","precioCentavos":1200}
        ],
        "totalCentavos":8200,
        "montoRecibidoCentavos":10000,
        "clienteNombre":null,
        "registradoEn":"2026-11-23T10:00:00Z"
    }"#;

    let cuerpo = desktop::sync::cuerpo_counter_order(cola).unwrap();
    let json: serde_json::Value = serde_json::from_str(&cuerpo).unwrap();
    assert_eq!(json["montoRecibido"], "100.00");
    assert!(json.get("clienteNombre").is_none(), "null se omite, no se envía");
    assert_eq!(json["items"].as_array().unwrap().len(), 2);
    assert_eq!(json["items"][0], serde_json::json!({"menuDiaId":12,"cantidad":2}));
    assert_eq!(json["items"][1], serde_json::json!({"menuDiaId":7,"cantidad":1}));
    assert!(
        json.get("totalCentavos").is_none() && json.get("montoRecibidoCentavos").is_none(),
        "los campos internos de la cola no se filtran a la API"
    );
}

#[test]
fn conserva_el_nombre_del_cliente_cuando_existe() {
    let cola = r#"{
        "items":[{"menuDiaId":1,"cantidad":1}],
        "montoRecibidoCentavos":5050,
        "clienteNombre":"  Ana  "
    }"#;
    let json: serde_json::Value =
        serde_json::from_str(&desktop::sync::cuerpo_counter_order(cola).unwrap()).unwrap();
    assert_eq!(json["montoRecibido"], "50.50");
    assert_eq!(json["clienteNombre"], "Ana");
}

#[test]
fn un_200_solo_es_duplicado_en_la_creacion_de_pedidos() {
    assert_eq!(
        desktop::sync::clasificar_ok("pedido_mostrador", " MOS-1 ".to_string()),
        RespuestaApi::Duplicado(" MOS-1 ".to_string())
    );
    assert_eq!(
        desktop::sync::clasificar_ok("cambio_estado", "ok".to_string()),
        RespuestaApi::Creado("ok".to_string())
    );
    assert_eq!(
        desktop::sync::clasificar_ok("cambio_menu", "ok".to_string()),
        RespuestaApi::Creado("ok".to_string())
    );
    assert_eq!(desktop::sync::metodo_para("cambio_menu"), "PATCH");
    assert_eq!(desktop::sync::metodo_para("pedido_mostrador"), "POST");
}

#[tokio::test]
async fn un_400_por_precio_cambiado_se_reporta_y_no_se_cuenta_como_fallo_opaco() {
    let cliente = ClientePorPasos {
        pasos: vec![Err(ErrorSync::Api(
            400,
            "Datos inválidos — montoRecibido: El monto recibido es menor que el total del pedido"
                .to_string(),
        ))],
        llamadas: Arc::new(Mutex::new(0)),
    };
    let (cola, resumen) = ejecutar(cliente).await;
    assert_eq!(
        cola.lock().unwrap().todas().unwrap()[0].estado,
        EstadoCola::EnCola,
        "sigue en la cola para que el cajero lo revise"
    );
    assert_eq!(resumen.desacuerdos_precio, 1);
    assert_eq!(resumen.fallidas, 0);
    assert!(!desktop::sync::en_linea(&resumen), "no se anuncia 'todo al día'");
    assert!(desktop::sync::es_desacuerdo_precio(
        "pedido_mostrador",
        "El monto recibido es menor que el total del pedido"
    ));
    assert!(!desktop::sync::es_desacuerdo_precio(
        "cambio_menu",
        "El monto recibido es menor que el total del pedido"
    ));
}
