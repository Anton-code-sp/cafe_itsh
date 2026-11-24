//! US3 / T037. Un cambio de menú hecho sin conexión no debe sobrescribir un
//! cambio ajeno hecho desde la web: el 409 se convierte en un aviso visible y
//! la operación queda en `conflicto` con su contenido original intacto.

use std::sync::{Arc, Mutex};

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::sync::{
    detectar_conflicto_menu, sincronizar_cola, ClienteApi, ConfigReintento, ErrorSync,
    RespuestaApi,
};

fn operacion_menu() -> OperacionCola {
    OperacionCola {
        id: "op-menu".to_string(),
        clave_idempotencia: "clave-menu".to_string(),
        tipo: "cambio_menu".to_string(),
        payload: r#"{"platilloId":12,"nombre":"Café de olla","precioCentavos":2500}"#
            .to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

fn config() -> ConfigReintento {
    ConfigReintento {
        intentos: 2,
        base_ms: 1,
    }
}

struct ClienteConflicto;

impl ClienteApi for ClienteConflicto {
    async fn enviar(
        &self,
        _tipo: &str,
        _clave: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        Ok(RespuestaApi::Conflicto(
            r#"{"error":"Ese platillo ya está publicado en esa fecha"}"#.to_string(),
        ))
    }
}

struct ClienteExito;

impl ClienteApi for ClienteExito {
    async fn enviar(
        &self,
        _tipo: &str,
        _clave: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        Ok(RespuestaApi::Creado("MENU-1".to_string()))
    }
}

#[test]
fn un_409_de_menu_se_detecta_y_anuncia_sin_sobrescribir() {
    let operacion = operacion_menu();
    let conflicto = detectar_conflicto_menu(
        &operacion,
        r#"{"error":"Ese platillo ya está publicado en esa fecha"}"#,
    )
    .expect("un 409 de menú debe detectarse como conflicto");

    assert_eq!(conflicto.operacion_id, "op-menu");
    assert_eq!(conflicto.platillo, "Café de olla");
    assert!(conflicto.mensaje.contains("Ese platillo ya está publicado"));
    assert!(conflicto.mensaje.contains("No se sobrescribió"));
    assert_eq!(
        conflicto.valor_remoto, None,
        "el endpoint actual no devuelve el valor remoto en el 409; se documenta la limitación"
    );
    assert!(!conflicto.detectado_en.is_empty());
}

#[test]
fn el_aviso_ya_entiende_el_valor_remoto_cuando_el_backend_lo_devuelva() {
    // Aspiracional: hoy los endpoints reales no incluyen `valorRemoto` en el
    // 409 (no hay concurrencia optimista), pero el contrato está listo para
    // mostrarlo sin inventar datos (Important 7).
    let conflicto = detectar_conflicto_menu(
        &operacion_menu(),
        r#"{"error":"precio cambiado","valorRemoto":"60.00"}"#,
    )
    .unwrap();
    assert_eq!(conflicto.valor_remoto.as_deref(), Some("60.00"));
}

#[test]
fn un_409_de_otro_tipo_no_se_confunde_con_conflicto_de_menu() {
    let mut pedido = operacion_menu();
    pedido.tipo = "pedido_mostrador".to_string();
    assert!(detectar_conflicto_menu(&pedido, r#"{"error":"folio cambiado"}"#).is_none());

    assert!(detectar_conflicto_menu(&operacion_menu(), r#"{"error":""}"#).is_none());
}

#[tokio::test]
async fn el_conflicto_queda_guardado_y_la_operacion_conserva_su_contenido() {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    let original = operacion_menu();
    cola.lock().unwrap().encolar(&original).unwrap();

    let resumen = sincronizar_cola(&cola, &ClienteConflicto, &config())
        .await
        .unwrap();

    assert_eq!(resumen.conflictos, 1);
    let guardada = &cola.lock().unwrap().todas().unwrap()[0];
    assert_eq!(guardada.estado, EstadoCola::Conflicto);
    assert_eq!(guardada.payload, original.payload, "no se sobrescribió el cambio local");

    let conflictos = cola.lock().unwrap().consultar_conflictos_menu().unwrap();
    assert_eq!(conflictos.len(), 1, "el aviso debe persistir para la interfaz");
    assert_eq!(conflictos[0].operacion_id, "op-menu");
    assert!(conflictos[0].mensaje.contains("No se sobrescribió"));
}

#[tokio::test]
async fn reintentar_un_conflicto_devuelve_la_operacion_a_la_cola_y_la_envia() {
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    let original = operacion_menu();
    cola.lock().unwrap().encolar(&original).unwrap();
    sincronizar_cola(&cola, &ClienteConflicto, &config())
        .await
        .unwrap();
    assert_eq!(
        cola.lock().unwrap().todas().unwrap()[0].estado,
        EstadoCola::Conflicto
    );

    // El usuario revisó el menú y pide reenviar SU cambio, sin que nadie
    // sobrescriba el ajeno: la operación conserva payload y clave.
    cola.lock()
        .unwrap()
        .reintentar_conflicto_menu("op-menu")
        .unwrap();
    {
        let guarda = cola.lock().unwrap();
        let operacion = &guarda.todas().unwrap()[0];
        assert_eq!(operacion.estado, EstadoCola::EnCola);
        assert_eq!(operacion.payload, original.payload);
        assert_eq!(operacion.clave_idempotencia, original.clave_idempotencia);
        assert!(
            guarda.consultar_conflictos_menu().unwrap().is_empty(),
            "el aviso se quita al resolverse"
        );
    }

    let resumen = sincronizar_cola(&cola, &ClienteExito, &config())
        .await
        .unwrap();
    assert_eq!(resumen.enviadas, 1);
    assert_eq!(
        cola.lock().unwrap().todas().unwrap()[0].estado,
        EstadoCola::Sincronizado
    );
}
