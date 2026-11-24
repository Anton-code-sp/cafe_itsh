//! Pruebas T024 de dos y tres clientes concurrentes en el WS local.
//!
//! Todas las pantallas de la cafetería deben ver el mismo estado: el canal
//! reparte cada evento a todos los suscritos, sin copias divergentes.

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::websocket::{CanalEventos, EventoWebSocket, TipoEvento};

fn operacion(id: &str, clave: &str, tipo: &str, payload: &str) -> OperacionCola {
    OperacionCola {
        id: id.to_string(),
        clave_idempotencia: clave.to_string(),
        tipo: tipo.to_string(),
        payload: payload.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

async fn recibir(receptor: &mut tokio::sync::broadcast::Receiver<String>) -> EventoWebSocket {
    let texto = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        receptor.recv(),
    )
    .await
    .expect("el evento debe llegar sin esperar un sondeo")
    .expect("el canal debe seguir abierto");
    serde_json::from_str(&texto).expect("el evento es JSON válido")
}

#[tokio::test]
async fn dos_clientes_ven_el_mismo_pedido_creado() {
    let canal = CanalEventos::nuevo();
    let cola = ColaLocal::en_memoria_con_eventos(canal.clone());
    let (mut mostrador, mut cocina) = (canal.suscribir(), canal.suscribir());

    cola.encolar(&operacion(
        "op-dos",
        "clave-dos",
        "pedido_mostrador",
        r#"{"folioLocal":"MOS-20261123-2A2","estado":"en_cola"}"#,
    ))
    .expect("debe guardar el pedido");

    let (visto_en_mostrador, visto_en_cocina) =
        tokio::join!(recibir(&mut mostrador), recibir(&mut cocina));

    for evento in [&visto_en_mostrador, &visto_en_cocina] {
        assert_eq!(evento.tipo, TipoEvento::PedidoCreado);
        assert_eq!(evento.pedido_id.as_deref(), Some("MOS-20261123-2A2"));
    }
    assert_eq!(
        visto_en_mostrador, visto_en_cocina,
        "las dos pantallas reciben exactamente el mismo evento"
    );
}

#[tokio::test]
async fn tres_clientes_ven_el_mismo_cambio_de_estado() {
    let canal = CanalEventos::nuevo();
    let cola = ColaLocal::en_memoria_con_eventos(canal.clone());
    let (mut pantalla_1, mut pantalla_2, mut pantalla_3) =
        (canal.suscribir(), canal.suscribir(), canal.suscribir());

    cola.encolar(&operacion(
        "op-tres",
        "clave-tres",
        "cambio_estado",
        r#"{"pedidoId":"PED-7","accion":"ready","estado":"Listo"}"#,
    ))
    .expect("debe guardar el cambio de estado");

    let (uno, dos, tres) = tokio::join!(
        recibir(&mut pantalla_1),
        recibir(&mut pantalla_2),
        recibir(&mut pantalla_3)
    );

    for evento in [&uno, &dos, &tres] {
        assert_eq!(evento.tipo, TipoEvento::PedidoActualizado);
        assert_eq!(evento.pedido_id.as_deref(), Some("PED-7"));
        assert_eq!(evento.payload["estado"], "Listo");
    }
    assert_eq!(uno, dos);
    assert_eq!(dos, tres);
}
