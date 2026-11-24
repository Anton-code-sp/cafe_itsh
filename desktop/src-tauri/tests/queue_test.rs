//! Pruebas mínimas del esquema de la cola local (T012), escritas antes del código.

use desktop::queue::{ColaLocal, ErrorCola, EstadoCola, OperacionCola};

fn operacion(id: &str, clave: &str) -> OperacionCola {
    OperacionCola {
        id: id.to_string(),
        clave_idempotencia: clave.to_string(),
        tipo: "pedido_mostrador".to_string(),
        payload: r#"{"folioLocal":"MOS-1","totalCentavos":8500}"#.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

#[test]
fn guarda_y_lee_una_operacion_sin_red() {
    let cola = ColaLocal::en_memoria().expect("la base en memoria debe abrirse");
    cola.encolar(&operacion("op-1", "clave-1"))
        .expect("debe guardar la operación");

    let leida = cola
        .siguiente_pendiente()
        .expect("debe consultar la cola")
        .expect("debe haber una operación pendiente");

    assert_eq!(leida.id, "op-1");
    assert_eq!(leida.clave_idempotencia, "clave-1");
    assert_eq!(leida.estado, EstadoCola::EnCola);
    assert_eq!(leida.intentos, 0);
    assert_eq!(leida.sincronizado_en, None);
    assert_eq!(cola.contar_por_estado(EstadoCola::EnCola).unwrap(), 1);
}

#[test]
fn aplica_las_transiciones_de_estado() {
    let cola = ColaLocal::en_memoria().unwrap();
    cola.encolar(&operacion("op-2", "clave-2")).unwrap();

    cola.marcar_enviando("op-2").unwrap();
    assert_eq!(
        cola.todas().unwrap()[0].estado,
        EstadoCola::Enviando,
        "antes de enviar debe quedar en enviando"
    );

    cola.marcar_sincronizado("op-2", "2026-11-23T10:01:00Z")
        .unwrap();
    let sincronizada = &cola.todas().unwrap()[0];
    assert_eq!(sincronizada.estado, EstadoCola::Sincronizado);
    assert_eq!(
        sincronizada.sincronizado_en.as_deref(),
        Some("2026-11-23T10:01:00Z")
    );

    // Un fallo sigue la ruta en_cola → enviando → en_cola.
    cola.encolar(&operacion("op-6", "clave-6")).unwrap();
    cola.marcar_enviando("op-6").unwrap();
    cola.marcar_en_cola("op-6").unwrap();
    let reintentada = cola
        .todas()
        .unwrap()
        .into_iter()
        .find(|op| op.id == "op-6")
        .unwrap();
    assert_eq!(reintentada.estado, EstadoCola::EnCola);
    assert_eq!(reintentada.intentos, 1, "cada fallo aumenta los intentos");

    // Un conflicto sigue la ruta en_cola → enviando → conflicto.
    cola.marcar_enviando("op-6").unwrap();
    cola.marcar_conflicto("op-6").unwrap();
    assert_eq!(
        cola.todas()
            .unwrap()
            .into_iter()
            .find(|op| op.id == "op-6")
            .unwrap()
            .estado,
        EstadoCola::Conflicto
    );
}

#[test]
fn rechaza_transiciones_que_no_estan_en_el_modelo() {
    let cola = ColaLocal::en_memoria().unwrap();
    cola.encolar(&operacion("op-7", "clave-7")).unwrap();

    assert!(matches!(
        cola.marcar_sincronizado("op-7", "2026-11-23T10:01:00Z"),
        Err(ErrorCola::TransicionInvalida(_, _))
    ));
    assert!(matches!(
        cola.marcar_conflicto("op-7"),
        Err(ErrorCola::TransicionInvalida(_, _))
    ));

    cola.marcar_enviando("op-7").unwrap();
    assert!(matches!(
        cola.marcar_enviando("op-7"),
        Err(ErrorCola::TransicionInvalida(_, _))
    ));
    cola.marcar_sincronizado("op-7", "2026-11-23T10:01:00Z")
        .unwrap();

    // La operación ya sincronizada no puede volver a enviarse ni a la cola.
    assert!(matches!(
        cola.marcar_enviando("op-7"),
        Err(ErrorCola::TransicionInvalida(_, _))
    ));
    assert!(matches!(
        cola.marcar_en_cola("op-7"),
        Err(ErrorCola::TransicionInvalida(_, _))
    ));
    assert_eq!(
        cola.todas().unwrap()[0].estado,
        EstadoCola::Sincronizado,
        "una transición rechazada no debe alterar el estado"
    );
}

#[test]
fn rechaza_tipo_invalido_y_clave_de_idempotencia_repetida() {
    let cola = ColaLocal::en_memoria().unwrap();
    let mut mala = operacion("op-3", "clave-3");
    mala.tipo = "tipo_inexistente".to_string();
    assert!(cola.encolar(&mala).is_err(), "el tipo debe validarse");

    cola.encolar(&operacion("op-4", "clave-unica")).unwrap();
    assert!(
        cola.encolar(&operacion("op-5", "clave-unica")).is_err(),
        "la clave de idempotencia es única por operación"
    );
    assert_eq!(cola.todas().unwrap().len(), 1);
}
