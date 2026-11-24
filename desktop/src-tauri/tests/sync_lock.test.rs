//! Revisión de US3 (Critical). Dos comandos `sincronizar` concurrentes no deben
//! reenviar la misma operación: el cerrojo global deja pasar a una sola pasada.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::Barrier;

use desktop::queue::{ColaLocal, EstadoCola, OperacionCola};
use desktop::sync::{
    configuracion, sincronizar_cola, CerrojoSincronizacion, ClienteApi, ConfigReintento, ErrorSync,
    RespuestaApi,
};

fn operacion() -> OperacionCola {
    OperacionCola {
        id: "op-cerrojo".to_string(),
        clave_idempotencia: "clave-cerrojo".to_string(),
        tipo: "cambio_estado".to_string(),
        payload: r#"{"pedidoId":"PED-9","accion":"start"}"#.to_string(),
        estado: EstadoCola::EnCola,
        intentos: 0,
        creado_en: "2026-11-23T10:00:00Z".to_string(),
        sincronizado_en: None,
    }
}

fn config() -> ConfigReintento {
    configuracion(2, 1)
}

struct ClienteContador {
    llamadas: AtomicUsize,
}

impl ClienteApi for ClienteContador {
    async fn enviar(
        &self,
        _tipo: &str,
        _clave: &str,
        _payload: &str,
    ) -> Result<RespuestaApi, ErrorSync> {
        self.llamadas.fetch_add(1, Ordering::SeqCst);
        Ok(RespuestaApi::Creado("ok".to_string()))
    }
}

#[test]
fn solo_una_pasada_puede_obtener_el_cerrojo_y_se_libera_al_terminar() {
    let cerrojo = CerrojoSincronizacion::nueva();
    let guarda = cerrojo.intentar().expect("la primera pasada entra");
    assert!(
        cerrojo.intentar().is_err(),
        "una segunda pasada debe rechazarse sin tocar la cola"
    );
    drop(guarda);
    assert!(cerrojo.intentar().is_ok(), "al terminar se libera el cerrojo");
}

#[tokio::test]
async fn dos_pasadas_concurrentes_no_reenvian_la_misma_operacion() {
    let cerrojo = Arc::new(CerrojoSincronizacion::nueva());
    let cola = Arc::new(Mutex::new(ColaLocal::en_memoria().unwrap()));
    cola.lock().unwrap().encolar(&operacion()).unwrap();
    let cliente = Arc::new(ClienteContador {
        llamadas: AtomicUsize::new(0),
    });
    // Las dos pasadas intentan el cerrojo antes de que cualquiera termine:
    // sin barrera la primera podría liberarlo antes de que la segunda intente.
    let barrera = Arc::new(Barrier::new(3));

    let mut tareas = Vec::new();
    for _ in 0..2 {
        let cerrojo = cerrojo.clone();
        let cola = cola.clone();
        let cliente = cliente.clone();
        let barrera = barrera.clone();
        tareas.push(tokio::spawn(async move {
            let resultado = cerrojo.intentar();
            barrera.wait().await;
            let _guarda = match resultado {
                Ok(guarda) => guarda,
                Err(_) => return false,
            };
            sincronizar_cola(&cola, &*cliente, &config())
                .await
                .expect("la pasada que obtuvo el cerrojo debe terminar");
            true
        }));
    }

    barrera.wait().await;
    let mut ganadores = 0;
    for tarea in tareas {
        if tarea.await.unwrap() {
            ganadores += 1;
        }
    }
    assert_eq!(ganadores, 1, "sólo una pasada debió ejecutarse");
    assert_eq!(
        cliente.llamadas.load(Ordering::SeqCst),
        1,
        "un cambio de estado duplicado recibiría un 409 y quedaría atascado"
    );
    assert_eq!(
        cola.lock().unwrap().todas().unwrap()[0].estado,
        EstadoCola::Sincronizado
    );
}
