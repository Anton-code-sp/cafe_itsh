//! Sesión local del turno: JWT y rol guardados en el estado de Tauri.
//!
//! El token no se renueva durante el turno (research.md): basta con que dure
//! todo el día para trabajar sin internet.

use std::sync::Mutex;

use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};

/// Roles que pueden usar el escritorio de la cafetería.
pub const ROLES_VALIDOS: [&str; 3] = ["administrador", "cajero", "cocinero"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SesionLocal {
    pub token: String,
    pub rol: String,
    pub expira_en: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorSesion {
    #[error("el rol {0} no tiene acceso al escritorio")]
    RolInvalido(String),
    #[error("el token de sesión está vacío")]
    TokenVacio,
    #[error("la sesión venció; inicia sesión de nuevo")]
    Vencida,
    #[error("la hora {0} no tiene formato ISO")]
    HoraInvalida(String),
}

impl SesionLocal {
    /// Crea una sesión que dura todo el día, sin renovación durante el turno.
    pub fn nueva(token: String, rol: String) -> Result<Self, ErrorSesion> {
        if token.trim().is_empty() {
            return Err(ErrorSesion::TokenVacio);
        }
        if !ROLES_VALIDOS.contains(&rol.as_str()) {
            return Err(ErrorSesion::RolInvalido(rol));
        }
        let hoy = Local::now().date_naive();
        let fin_local = hoy
            .and_hms_opt(23, 59, 59)
            .and_then(|hora| hora.and_local_timezone(Local).single())
            .ok_or_else(|| ErrorSesion::HoraInvalida("fin del turno".to_string()))?;
        // Se guarda en UTC para compararlo con la hora UTC de `main.rs`;
        // la zona horaria de la cafetería no debe acortar el turno.
        let fin_utc = fin_local.with_timezone(&Utc);
        Ok(Self {
            token,
            rol,
            expira_en: fin_utc.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        })
    }

    /// Normaliza una hora ISO a `%Y-%m-%dT%H:%M:%SZ`, con o sin la `Z` inicial.
    fn normalizar(hora: &str) -> Option<String> {
        if hora.len() == 20 && hora.ends_with('Z') {
            Some(hora.to_string())
        } else if hora.len() == 19 {
            Some(format!("{hora}Z"))
        } else {
            None
        }
    }

    /// Comprueba que la sesión siga vigente a la hora indicada (formato ISO).
    ///
    /// Con ambas horas normalizadas a la misma forma, la comparación
    /// lexicográfica equivale a la cronológica para fechas del mismo turno.
    pub fn vigente(&self, ahora: &str) -> bool {
        let ahora = match Self::normalizar(ahora) {
            Some(hora) => hora,
            None => return false,
        };
        let expira = match Self::normalizar(&self.expira_en) {
            Some(hora) => hora,
            None => return false,
        };
        ahora <= expira
    }

    /// Devuelve el JWT sólo si la sesión sigue vigente a la hora indicada.
    /// Es la comprobación que hacen los comandos antes de enviar a la API.
    pub fn token_autorizado(&self, ahora: &str) -> Result<&str, ErrorSesion> {
        if self.vigente(ahora) {
            Ok(&self.token)
        } else {
            Err(ErrorSesion::Vencida)
        }
    }
}

/// Estado compartido de Tauri; la sesión se lee desde los comandos.
#[derive(Debug, Default)]
pub struct EstadoSesion(pub Mutex<Option<SesionLocal>>);

impl EstadoSesion {
    pub fn nueva() -> Self {
        Self(Mutex::new(None))
    }
}
