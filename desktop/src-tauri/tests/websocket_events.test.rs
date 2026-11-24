//! Pruebas T023 de los eventos `pedido.creado` y `pedido.actualizado`.
//!
//! Se escriben antes del código de producción: la cola compartida debe difundir
//! el acontecimiento en el momento de guardar la operación, y un reintento con
//! la misma clave de idempotencia no debe repetir el evento.

use axum::http::HeaderMap;
use desktop::queue::{ColaLocal, OperacionCola};
use desktop::sync::ResumenSync;
use desktop::websocket::{
    emitir_cola_sincronizada, emitir_conexion_cambiada, senal_reanudada, token_de_peticion,
    CanalEventos, EventoWebSocket, TipoEvento, CABECERA_TOKEN, PROTOCOLO_TOKEN,
};

fn operacion(id: &str, clave: &str, tipo: &str, payload: &str) -> OperacionCola {
    OperacionCola {
        id: id.to_string(),
        clave_idempotencia: clave.to_string(),
        tipo: tipo.to_string(),
        payload: payload.to_string(),
        estado: desktop::queue::EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

#[tokio::test]
async fn guardar_un_pedido_emite_pedido_creado_una_sola_vez() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();
    let cola = ColaLocal::en_memoria_con_eventos(canal);
    let payload = r#"{"folioLocal":"MOS-20261123-A1B2","totalCentavos":8500}"#;

    cola.encolar_idempotente(&operacion(
        "op-1",
        "clave-unica-1",
        "pedido_mostrador",
        payload,
    ))
    .expect("debe guardar el pedido");

    let texto = receptor.recv().await.expect("debe recibir el evento");
    let evento: EventoWebSocket = serde_json::from_str(&texto).expect("el evento es JSON válido");
    assert_eq!(evento.tipo, TipoEvento::PedidoCreado);
    assert_eq!(evento.pedido_id.as_deref(), Some("MOS-20261123-A1B2"));
    assert_eq!(evento.payload["folio"], "MOS-20261123-A1B2");
    assert_eq!(evento.payload["origen"], "mostrador");
    assert_eq!(evento.payload["estado"], "en_cola");
    assert_eq!(evento.payload["registradoEn"], "2026-11-23T10:00:00Z");

    // Un reintento con la misma clave devuelve la operación original y no
    // vuelve a avisar a la cocina: el folio no cambia ni se duplica el aviso.
    let repetida = operacion(
        "op-nueva",
        "clave-unica-1",
        "pedido_mostrador",
        payload,
    );
    assert_eq!(
        cola.encolar_idempotente(&repetida).expect("reintento").id,
        "op-1"
    );
    assert!(
        receptor.try_recv().is_err(),
        "el reintento no debe reemitir pedido.creado"
    );
}

#[tokio::test]
async fn guardar_un_cambio_de_estado_emite_pedido_actualizado() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();
    let cola = ColaLocal::en_memoria_con_eventos(canal);
    let payload = r#"{"pedidoId":"PED-42","accion":"start","estado":"En preparación"}"#;

    cola.encolar_idempotente(&operacion(
        "op-2",
        "clave-unica-2",
        "cambio_estado",
        payload,
    ))
    .expect("debe guardar el cambio de estado");

    let texto = receptor.recv().await.expect("debe recibir el evento");
    let evento: EventoWebSocket = serde_json::from_str(&texto).expect("el evento es JSON válido");
    assert_eq!(evento.tipo, TipoEvento::PedidoActualizado);
    assert_eq!(evento.pedido_id.as_deref(), Some("PED-42"));
    assert_eq!(evento.payload["folio"], "PED-42");
    assert_eq!(evento.payload["estado"], "En preparación");
    assert_eq!(evento.payload["accion"], "start");
    assert!(!evento.emitido_en.is_empty(), "toda difusión lleva su hora");
}

#[tokio::test]
async fn terminar_una_pasada_emite_cola_sincronizada_con_el_resumen() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();
    let resumen = ResumenSync {
        enviadas: 2,
        duplicados: 1,
        conflictos: 0,
        fallidas: 0,
        desacuerdos_precio: 0,
    };

    assert_eq!(emitir_cola_sincronizada(&canal, &resumen).unwrap(), 1);
    let evento: EventoWebSocket =
        serde_json::from_str(&receptor.recv().await.unwrap()).unwrap();
    assert_eq!(evento.tipo, TipoEvento::ColaSincronizada);
    assert_eq!(evento.payload["enviadas"], 2);
    assert_eq!(evento.payload["duplicados"], 1);
    assert_eq!(evento.payload["conflictos"], 0);
    assert!(!evento.emitido_en.is_empty());
}

#[tokio::test]
async fn la_reconexion_emite_conexion_cambiada_hacia_las_pantallas() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();

    emitir_conexion_cambiada(&canal, true).unwrap();
    let evento: EventoWebSocket =
        serde_json::from_str(&receptor.recv().await.unwrap()).unwrap();
    assert_eq!(evento.tipo, TipoEvento::ConexionCambiada);
    assert_eq!(evento.payload["en_linea"], true);

    emitir_conexion_cambiada(&canal, false).unwrap();
    let evento: EventoWebSocket =
        serde_json::from_str(&receptor.recv().await.unwrap()).unwrap();
    assert_eq!(evento.payload["en_linea"], false);
}

#[test]
fn un_reanudamiento_avisar_para_pedir_el_estado_completo() {
    let senal: serde_json::Value =
        serde_json::from_str(&senal_reanudada()).expect("la señal debe ser JSON válido");
    assert_eq!(senal["tipo"], "cola.reanudada");
    assert!(
        senal["emitido_en"].as_str().is_some_and(|hora| !hora.is_empty()),
        "la señal lleva hora para poder descartar una antigua"
    );
}

#[test]
fn el_navegador_puede_enviar_el_token_como_subprotocolo_sin_usar_la_url() {
    let mut cabeceras = HeaderMap::new();
    cabeceras.insert(CABECERA_TOKEN, "token-secreto".parse().unwrap());
    assert_eq!(
        token_de_peticion(&cabeceras).as_deref(),
        Some("token-secreto")
    );

    let mut del_navegador = HeaderMap::new();
    del_navegador.insert(
        axum::http::header::SEC_WEBSOCKET_PROTOCOL,
        format!("{PROTOCOLO_TOKEN}, token-secreto").parse().unwrap(),
    );
    assert_eq!(
        token_de_peticion(&del_navegador).as_deref(),
        Some("token-secreto"),
        "WebSocket del navegador no fija cabeceras arbitrarias"
    );
    assert!(token_de_peticion(&HeaderMap::new()).is_none());
}
