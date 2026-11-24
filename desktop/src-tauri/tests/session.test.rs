//! Sesión vigente todo el turno con el mismo JWT de la web (US4, T039).
//!
//! El personal inicia sesión una vez y su token sirve en web y escritorio
//! durante todo el día; los clientes (rol `usuario`) no entran al escritorio.

use chrono::{DateTime, Duration, Utc};
use desktop::session::{ErrorSesion, SesionLocal, EstadoSesion};

#[test]
fn la_sesion_cubre_todo_el_turno_y_no_se_renueva() {
    let sesion = SesionLocal::nueva("jwt-del-turno".to_string(), "cajero".to_string())
        .expect("el cajero puede iniciar sesión en el escritorio");

    assert_eq!(sesion.token, "jwt-del-turno");
    assert_eq!(sesion.rol, "cajero");
    assert!(sesion.expira_en.ends_with('Z'), "expira_en va en UTC con Z");
    let expira = DateTime::parse_from_rfc3339(&sesion.expira_en)
        .unwrap()
        .with_timezone(&Utc);
    assert!(expira > Utc::now(), "el fin del turno es futuro al iniciar sesión");
    assert!(sesion.vigente(&Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()));
    let hora = (expira - Duration::hours(1))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    assert!(sesion.vigente(&hora));
    assert!(sesion.vigente(hora.trim_end_matches('Z')), "acepta hora sin Z");
    assert!(
        !sesion.vigente(
            &(expira + Duration::seconds(1))
                .format("%Y-%m-%dT%H:%M:%SZ")
                .to_string()
        ),
        "pasado el fin del turno la sesión ya no es vigente"
    );

    assert!(
        SesionLocal::nueva("jwt".to_string(), "usuario".to_string()).is_err(),
        "el rol usuario no tiene acceso al escritorio"
    );
    assert!(SesionLocal::nueva("".to_string(), "cocinero".to_string()).is_err());
}

#[test]
fn una_sesion_del_dia_anterior_no_autoriza_el_token() {
    let vencida = SesionLocal {
        token: "jwt-antiguo".to_string(),
        rol: "cajero".to_string(),
        expira_en: "2026-11-23T23:59:59Z".to_string(),
    };

    assert_eq!(
        vencida.token_autorizado("2026-11-23T23:00:00Z").unwrap(),
        "jwt-antiguo"
    );
    assert!(vencida.token_autorizado("2026-11-24T08:00:00Z").is_err());
    assert!(!vencida.vigente("hora-invalida"));
}

/// El JWT que viene de la web (cualquier token opaco firmado por la API) se
/// conserva intacto desde la primera hora del turno hasta la última.
#[test]
fn el_mismo_jwt_de_la_web_autoriza_todo_el_turno_en_el_escritorio() {
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJyb2wiOiJjYWplcm8ifQ.firma-opaca";
    let sesion = SesionLocal::nueva(jwt.to_string(), "cajero".to_string()).unwrap();
    let fin = DateTime::parse_from_rfc3339(&sesion.expira_en)
        .unwrap()
        .with_timezone(&Utc);
    let inicio = (fin - Duration::hours(12)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let ultimo = (fin - Duration::seconds(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string();

    assert_eq!(sesion.token_autorizado(&inicio).unwrap(), jwt);
    assert_eq!(sesion.token_autorizado(&ultimo).unwrap(), jwt);
}

/// Nadie puede colarse al escritorio con un token `usuario` guardado a mano en
/// el estado: el rol se comprueba cada vez que se entrega el JWT.
#[test]
fn el_estado_solo_entrega_el_jwt_si_el_rol_es_del_personal_y_la_sesion_esta_vigente() {
    let estado = EstadoSesion::nueva();
    assert!(matches!(estado.token_autorizado("2026-11-23T10:00:00Z"), Err(ErrorSesion::SinSesion)));

    let sesion = SesionLocal::nueva("jwt-web".to_string(), "administrador".to_string()).unwrap();
    let fin = DateTime::parse_from_rfc3339(&sesion.expira_en)
        .unwrap()
        .with_timezone(&Utc);
    let hora = (fin - Duration::hours(2)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    *estado.0.lock().unwrap() = Some(sesion);

    assert_eq!(estado.token_autorizado(&hora).unwrap(), "jwt-web");
    assert!(estado.sesion_actual(&hora).unwrap().is_some());
    assert!(matches!(
        estado.token_autorizado(&(fin + Duration::seconds(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        Err(ErrorSesion::Vencida)
    ));

    *estado.0.lock().unwrap() = Some(SesionLocal {
        token: "jwt-cliente".to_string(),
        rol: "usuario".to_string(),
        expira_en: fin.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    });
    assert!(matches!(
        estado.token_autorizado(&hora),
        Err(ErrorSesion::RolInvalido(rol)) if rol == "usuario"
    ));
    assert!(estado.sesion_actual(&hora).is_err());
}

/// Al cerrar sesión en la interfaz, el núcleo deja de autorizar el JWT: nadie
/// puede seguir sincronizando con la cuenta anterior (US4, T041).
#[test]
fn cerrar_la_sesion_impide_seguir_usando_el_jwt() {
    let estado = EstadoSesion::nueva();
    *estado.0.lock().unwrap() = Some(
        SesionLocal::nueva("jwt-web".to_string(), "cajero".to_string()).unwrap(),
    );
    let fin = DateTime::parse_from_rfc3339(
        &estado.sesion_actual("2026-11-23T10:00:00Z").unwrap().unwrap().expira_en,
    )
    .unwrap()
    .with_timezone(&Utc);
    let hora = (fin - Duration::hours(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string();

    assert_eq!(estado.token_autorizado(&hora).unwrap(), "jwt-web");
    estado.cerrar().unwrap();
    assert!(matches!(
        estado.token_autorizado(&hora),
        Err(ErrorSesion::SinSesion)
    ));
}

/// Un proceso nuevo nace sin sesión aunque el JWT siga guardado en la WebView:
/// basta con volver a registrar ese mismo token para seguir sincronizando
/// (fix round 1, Important 1).
#[test]
fn reabrir_el_escritorio_recupera_la_sesion_persistida() {
    let jwt_persistido = "jwt-guardado-en-localstorage";
    let proceso_nuevo = EstadoSesion::nueva();
    assert!(matches!(
        proceso_nuevo.token_autorizado("2026-11-23T10:00:00Z"),
        Err(ErrorSesion::SinSesion)
    ));

    let sesion =
        SesionLocal::nueva(jwt_persistido.to_string(), "cocinero".to_string()).unwrap();
    let fin = DateTime::parse_from_rfc3339(&sesion.expira_en)
        .unwrap()
        .with_timezone(&Utc);
    let hora = (fin - Duration::hours(1))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    *proceso_nuevo.0.lock().unwrap() = Some(sesion);

    assert_eq!(
        proceso_nuevo.token_autorizado(&hora).unwrap(),
        jwt_persistido
    );
}
