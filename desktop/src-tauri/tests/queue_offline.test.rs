//! Pruebas permanentes de guardado y lectura sin red de la cola local (US1, T016).
//!
//! El "cliente" (el código que llama a la cola) genera el UUID de la operación,
//! el UUID de idempotencia y el folio `MOS-…` antes de guardar. En un reintento
//! reutiliza la misma clave y el mismo folio; la cola no debe crear un duplicado.

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use serde_json::Value;
use uuid::Uuid;

/// Folio local generado en el cliente a partir de un UUID, sin consultar la API.
fn folio_local() -> String {
    let corto = Uuid::new_v4().simple().to_string();
    format!("MOS-20261123-{}", &corto[..4].to_uppercase())
}

/// Pedido de mostrador ya cobrado: dinero siempre en centavos enteros.
fn pedido_de_mostrador(clave: &str, folio: &str) -> OperacionCola {
    let payload = serde_json::json!({
        "folioLocal": folio,
        "totalCentavos": 8_500,
        "montoRecibidoCentavos": 10_000,
        "items": [{ "menuDiaId": 42, "cantidad": 2, "precioCentavos": 4_250 }]
    });
    OperacionCola {
        id: Uuid::new_v4().to_string(),
        clave_idempotencia: clave.to_string(),
        tipo: "pedido_mostrador".to_string(),
        payload: payload.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

#[test]
fn guarda_y_lee_un_pedido_sin_red_con_uuid_y_folio_local() {
    // Base en memoria: no hay archivo remoto ni petición de red alguna.
    let cola = ColaLocal::en_memoria().expect("la base local debe abrirse sin red");
    let clave = Uuid::new_v4().to_string();
    let folio = folio_local();
    let original = pedido_de_mostrador(&clave, &folio);

    cola.encolar(&original).expect("debe guardar el pedido localmente");

    let leida = cola
        .siguiente_pendiente()
        .expect("debe consultar la cola sin red")
        .expect("debe haber un pedido pendiente");

    assert_eq!(leida.id, original.id);
    assert_eq!(leida.clave_idempotencia, clave);
    assert!(Uuid::parse_str(&leida.id).is_ok(), "el id debe ser UUID");
    assert!(
        Uuid::parse_str(&leida.clave_idempotencia).is_ok(),
        "la clave debe ser UUID generado en el cliente"
    );
    assert_eq!(leida.estado, EstadoCola::EnCola);
    assert_eq!(leida.intentos, 0);
    assert_eq!(leida.sincronizado_en, None);
    assert_eq!(cola.contar_por_estado(EstadoCola::EnCola).unwrap(), 1);

    let payload: Value = serde_json::from_str(&leida.payload).expect("payload JSON válido");
    assert_eq!(payload["folioLocal"].as_str(), Some(folio.as_str()));
    assert!(folio.starts_with("MOS-"), "el folio es local, no viene de la API");
    assert_eq!(payload["totalCentavos"].as_i64(), Some(8_500));
    assert_eq!(payload["montoRecibidoCentavos"].as_i64(), Some(10_000));
}

#[test]
fn la_clave_de_idempotencia_se_reutiliza_en_el_reintento() {
    let cola = ColaLocal::en_memoria().unwrap();
    let clave = Uuid::new_v4().to_string();
    let folio = folio_local();
    let original = pedido_de_mostrador(&clave, &folio);

    let guardada = cola
        .encolar_idempotente(&original)
        .expect("debe guardar la operación");
    assert_eq!(guardada.id, original.id);

    // Segundo intento del cliente: misma clave y mismo folio, otro id de envío.
    let reintento = pedido_de_mostrador(&clave, &folio);
    let reutilizada = cola
        .encolar_idempotente(&reintento)
        .expect("el reintento con la misma clave debe resolverse sin error");

    assert_eq!(reutilizada.id, guardada.id, "debe devolverse la operación original");
    assert_eq!(reutilizada.clave_idempotencia, clave);
    assert_eq!(reutilizada.payload, guardada.payload, "el folio no cambia en el reintento");
    assert_eq!(cola.todas().unwrap().len(), 1, "la clave única impide el duplicado");
}

#[test]
fn un_fallo_de_red_reintienta_conserve_la_clave_y_el_folio() {
    let cola = ColaLocal::en_memoria().unwrap();
    let clave = Uuid::new_v4().to_string();
    let folio = folio_local();
    let guardada = cola
        .encolar_idempotente(&pedido_de_mostrador(&clave, &folio))
        .unwrap();

    // La cola es la misma con o sin internet: el reintento no toca la red.
    cola.marcar_enviando(&guardada.id).unwrap();
    cola.marcar_en_cola(&guardada.id).unwrap();

    let pendiente = cola.siguiente_pendiente().unwrap().unwrap();
    assert_eq!(pendiente.clave_idempotencia, clave, "la clave se reutiliza");
    assert_eq!(pendiente.intentos, 1);
    let payload: Value = serde_json::from_str(&pendiente.payload).unwrap();
    assert_eq!(payload["folioLocal"].as_str(), Some(folio.as_str()));
}
