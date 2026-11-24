//! Prueba de la sesión de todo el día (T015), antes del código.

use chrono::{DateTime, Duration, Utc};
use desktop::session::SesionLocal;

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
