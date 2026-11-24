//! Prueba de la sesión de todo el día (T015), antes del código.

use desktop::session::SesionLocal;

#[test]
fn la_sesion_cubre_todo_el_turno_y_no_se_renueva() {
    let sesion = SesionLocal::nueva("jwt-del-turno".to_string(), "cajero".to_string())
        .expect("el cajero puede iniciar sesión en el escritorio");

    assert_eq!(sesion.token, "jwt-del-turno");
    assert_eq!(sesion.rol, "cajero");
    assert!(
        sesion.expira_en.ends_with("23:59:59"),
        "el fin del turno es el final del día local"
    );
    assert!(sesion.vigente("2026-11-23T08:00:00"));
    assert!(sesion.vigente("2026-11-23T20:30:00"));
    assert!(
        !sesion.vigente("2026-11-24T00:00:01"),
        "al día siguiente la sesión ya no es vigente"
    );

    assert!(
        SesionLocal::nueva("jwt".to_string(), "usuario".to_string()).is_err(),
        "el rol usuario no tiene acceso al escritorio"
    );
    assert!(SesionLocal::nueva("".to_string(), "cocinero".to_string()).is_err());
}
