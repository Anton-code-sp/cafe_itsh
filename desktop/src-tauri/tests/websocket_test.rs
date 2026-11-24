//! Pruebas mínimas del WebSocket local (T013): eventos, token y enlace LAN.

use std::net::IpAddr;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use desktop::websocket::{
    accion_para, direccion_lan_con_host, elegir_ip_lan, es_adaptador_virtual, token_de_cabeceras,
    verificar_token, AccionEvento, CanalEventos, ErrorWebSocket, EventoWebSocket, TipoEvento,
    CABECERA_TOKEN,
};
use tokio::sync::broadcast::error::RecvError;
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
fn exige_un_token_local_largo_y_sin_espacios() {
    use desktop::websocket::{token_suficiente, LONGITUD_MINIMA_TOKEN};

    assert!(LONGITUD_MINIMA_TOKEN >= 16);
    assert!(token_suficiente("token-local-secreto-y-largo"));
    assert!(!token_suficiente("corto"));
    assert!(!token_suficiente(""));
    assert!(!token_suficiente("token con espacios y largo"));
    assert!(!token_suficiente("token-con-salto\n-y-largo"));
}

#[test]
fn una_coincidencia_parcial_o_longitud_distinta_no_autoriza() {
    assert!(!verificar_token(
        Some("token-local-secreto-X"),
        "token-local-secreto-Y"
    ));
    assert!(!verificar_token(
        Some("token-local-secreto"),
        "token-local-secreto-y-largo"
    ));
    assert!(verificar_token(
        Some("token-local-secreto-y-largo"),
        "token-local-secreto-y-largo"
    ));
}

#[tokio::test]
async fn el_servidor_rechaza_un_token_debil_antes_de_enlazar() {
    let resultado =
        desktop::websocket::iniciar_servidor(CanalEventos::nuevo(), "corto".to_string(), 3030).await;
    assert!(matches!(resultado, Err(ErrorWebSocket::TokenDebil)));
}

#[test]
fn el_token_se_lee_de_la_cabecera_y_nunca_de_la_url() {
    let mut cabeceras = axum::http::HeaderMap::new();
    cabeceras.insert(CABECERA_TOKEN, "token-secreto".parse().unwrap());
    assert_eq!(token_de_cabeceras(&cabeceras), Some("token-secreto"));
    assert!(token_de_cabeceras(&axum::http::HeaderMap::new()).is_none());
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

    let token_en_url = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/estado?token=token-secreto")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        token_en_url.status(),
        StatusCode::UNAUTHORIZED,
        "el token en la cadena de consulta no debe autorizar"
    );

    let con_token = router
        .oneshot(
            Request::builder()
                .uri("/estado")
                .header(CABECERA_TOKEN, "token-secreto")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(con_token.status(), StatusCode::OK);
}

#[test]
fn un_lagged_no_desconecta_al_cliente() {
    assert_eq!(
        accion_para(Ok("evento".to_string())),
        AccionEvento::Enviar("evento".to_string())
    );
    assert_eq!(
        accion_para(Err(RecvError::Lagged(3))),
        AccionEvento::Reanudar
    );
    assert_eq!(accion_para(Err(RecvError::Closed)), AccionEvento::Detener);
}

#[tokio::test]
async fn un_cliente_retrasado_puede_reanudar_el_stream() {
    let canal = CanalEventos::nuevo();
    let mut receptor = canal.suscribir();
    let evento = EventoWebSocket {
        tipo: TipoEvento::PedidoActualizado,
        pedido_id: None,
        payload: serde_json::json!({}),
        emitido_en: "2026-11-23T10:00:00Z".to_string(),
    };

    for _ in 0..70 {
        canal.emitir(&evento).unwrap();
    }
    let resultado = receptor.recv().await;
    assert_eq!(accion_para(resultado), AccionEvento::Reanudar);
}

#[test]
fn elige_una_ip_privada_de_forma_determinista() {
    let interfaces = [
        ("Ethernet", "192.168.1.10".parse::<IpAddr>().unwrap()),
        ("Wi-Fi", "10.0.0.2".parse().unwrap()),
        ("Ethernet", "127.0.0.1".parse().unwrap()),
        ("Ethernet", "8.8.8.8".parse().unwrap()),
        ("Adaptador VPN", "10.9.0.1".parse().unwrap()),
    ];
    assert_eq!(
        elegir_ip_lan(interfaces.iter().map(|(nombre, ip)| (*nombre, *ip))),
        Some("10.0.0.2".parse().unwrap()),
        "se elige la menor IP privada de un adaptador físico"
    );

    let solo_vpn = [("VPN", "10.9.0.1".parse::<IpAddr>().unwrap())];
    assert_eq!(
        elegir_ip_lan(solo_vpn.iter().map(|(nombre, ip)| (*nombre, *ip))),
        None,
        "un adaptador virtual no expone el servidor a la cafetería"
    );

    // Important 5: WSL/Hyper-V/Docker tienen IPs privadas pero no son la LAN.
    let adaptadores = [
        ("vEthernet (WSL)", "10.9.0.1".parse::<IpAddr>().unwrap()),
        ("vEthernet (Default Switch)", "172.17.0.1".parse().unwrap()),
        ("Docker Desktop", "10.9.0.2".parse().unwrap()),
        ("Hyper-V Virtual Switch", "192.168.100.1".parse().unwrap()),
    ];
    assert_eq!(
        elegir_ip_lan(adaptadores.iter().map(|(nombre, ip)| (*nombre, *ip))),
        None,
        "ningún adaptador virtual debe convertirse en el enlace del KDS"
    );
}

#[test]
fn descarta_adaptadores_virtuales_de_wsl_hyperv_y_docker() {
    for nombre in [
        "vEthernet (WSL)",
        "vEthernet (Default Switch)",
        "Hyper-V Virtual Ethernet Adapter",
        "DockerNAT",
        "VirtualBox Host-Only Network",
        "VMware Virtual Ethernet Adapter",
        "Adaptador VPN",
    ] {
        assert!(es_adaptador_virtual(nombre), "{nombre} es virtual");
    }
    for nombre in ["Ethernet", "Wi-Fi", "Conexión local"] {
        assert!(!es_adaptador_virtual(nombre), "{nombre} es físico");
    }
}

#[test]
fn ws_host_explicito_se_valida_y_se_devuelve_en_la_direccion() {
    let direccion = direccion_lan_con_host(3030, Some(" 192.168.1.50 ")).unwrap();
    assert_eq!(direccion.ip().to_string(), "192.168.1.50");
    assert_eq!(direccion.port(), 3030);
    assert!(direccion_lan_con_host(3030, Some("8.8.8.8")).is_err());
    assert!(direccion_lan_con_host(3030, Some("127.0.0.1")).is_err());
    assert!(direccion_lan_con_host(3030, Some("no-es-una-ip")).is_err());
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
