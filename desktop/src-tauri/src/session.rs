//! Sesión local del turno: JWT y rol guardados en el estado de Tauri.
//!
//! El token no se renueva durante el turno (research.md): basta con que dure
//! todo el día para trabajar sin internet.

use std::sync::Mutex;

use chrono::Local;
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
        let fin = hoy
            .and_hms_opt(23, 59, 59)
            .ok_or_else(|| ErrorSesion::HoraInvalida("fin del turno".to_string()))?;
        Ok(Self {
            token,
            rol,
            expira_en: fin.format("%Y-%m-%dT%H:%M:%S").to_string(),
        })
    }

    /// Comprueba que la sesión siga vigente a la hora indicada (formato ISO).
    ///
    /// Ambas cadenas usan `%Y-%m-%dT%H:%M:%S`, por lo que la comparación
    /// lexicográfica equivale a la cronológica sin depender de zonas horarias.
    pub fn vigente(&self, ahora: &str) -> bool {
        ahora.len() == 19 && ahora <= self.expira_en.as_str()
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
