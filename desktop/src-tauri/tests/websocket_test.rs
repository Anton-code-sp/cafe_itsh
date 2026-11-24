//! Pruebas mínimas del WebSocket local (T013): eventos, token y enlace LAN.

use std::net::IpAddr;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use desktop::websocket::{
    verificar_token, CanalEventos, ErrorWebSocket, EventoWebSocket, TipoEvento,
};
use tower::ServiceExt;

#[test]
fn serializa_los_cuatro_eventos_del_contrato() {
    let tipos = [
        TipoEvento::PedidoCreado,
        TipoEvento::PedidoActualizado,
        TipoEvento::ColaSincronizada,
        TipoEvento::ConexionCambiada,
    ];
    let esperados = [
        "pedido.creado",
        "pedido.actualizado",
        "cola.sincronizada",
        "conexion.cambiada",
    ];

    for (tipo, esperado) in tipos.iter().zip(esperados.iter()) {
        assert_eq!(tipo.as_str(), *esperado);
        let evento = EventoWebSocket {
            tipo: *tipo,
            pedido_id: Some("MOS-1".to_string()),
            payload: serde_json::json!({ "estado": "en_cola" }),
            emitido_en: "2026-11-23T10:00:00Z".to_string(),
        };
        let json = serde_json::to_value(&evento).expect("el evento debe serializarse");
        assert_eq!(json["tipo"], *esperado);
        assert_eq!(json["pedido_id"], "MOS-1");
        assert_eq!(json["payload"]["estado"], "en_cola");
    }
}

#[test]
fn valida_el_token_local_compartido() {
    assert!(verificar_token(Some("token-secreto"), "token-secreto"));
    assert!(!verificar_token(Some("otro"), "token-secreto"));
    assert!(!verificar_token(None, "token-secreto"));
    assert!(!verificar_token(Some("token-secreto"), ""));
}

#[test]
fn solo_considera_lan_las_direcciones_privadas() {
    let casos: [(IpAddr, bool); 7] = [
        ("127.0.0.1".parse().unwrap(), false),
        ("0.0.0.0".parse().unwrap(), false),
        ("8.8.8.8".parse().unwrap(), false),
        ("192.168.1.10".parse().unwrap(), true),
        ("10.0.0.2".parse().unwrap(), true),
        ("172.16.5.4".parse().unwrap(), true),
        ("::1".parse().unwrap(), false),
    ];
    for (ip, esperado) in casos {
        assert_eq!(
            desktop::websocket::es_ip_lan(ip),
            esperado,
            "la dirección {ip} debe ser LAN={esperado}"
        );
    }
}

#[tokio::test]
async fn difunde_un_evento_a_los_clientes_suscritos() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();
    let evento = EventoWebSocket {
        tipo: TipoEvento::PedidoCreado,
        pedido_id: Some("MOS-7".to_string()),
        payload: serde_json::json!({ "folio": "MOS-7" }),
        emitido_en: "2026-11-23T10:00:00Z".to_string(),
    };

    assert_eq!(canal.emitir(&evento).unwrap(), 1);
    let mensaje = receptor.recv().await.expect("debe recibir el evento");
    let recibido: EventoWebSocket = serde_json::from_str(&mensaje).unwrap();
    assert_eq!(recibido, evento);
}

#[tokio::test]
async fn el_endpoint_de_estado_exige_el_token() {
    let canal = CanalEventos::nuevo();
    let router = desktop::websocket::router(canal, "token-secreto".to_string());

    let sin_token = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/estado")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sin_token.status(), StatusCode::UNAUTHORIZED);

    let con_token = router
        .oneshot(
            Request::builder()
                .uri("/estado?token=token-secreto")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(con_token.status(), StatusCode::OK);
}

#[test]
fn la_direccion_de_enlace_nunca_es_publica() {
    match desktop::websocket::direccion_lan(3030) {
        Ok(direccion) => {
            assert!(
                desktop::websocket::es_ip_lan(direccion.ip()),
                "el enlace debe quedar en la LAN"
            );
            assert_eq!(direccion.port(), 3030);
        }
        // Si la máquina no tiene interfaz privada, debe fallar antes que
        // enlazar a todas las interfaces.
        Err(ErrorWebSocket::SinInterfazLocal) => {}
        Err(otro) => panic!("error inesperado al buscar la interfaz LAN: {otro}"),
    }
}
