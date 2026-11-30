//! Configuración persistida del escritorio (Critical 4).
//!
//! Un MSI lanzado desde el menú de Windows NO hereda las variables de entorno
//! de la terminal que lo compiló. Por eso la configuración vive en
//! `app_data_dir/config.json`, que se crea en el primer arranque:
//!
//! - Si el archivo no existe, se siembra con los valores por defecto
//!   compilados (URL de Railway y token LAN), o con las variables `API_URL`,
//!   `WS_TOKEN`, `WS_PUERTO` y `WS_HOST` del proceso si están definidas. Así una
//!   instalación nueva consume la API sin configuración manual.
//! - A partir de ahí, el archivo es la fuente de verdad.
//! - Si falta `apiUrl` (o está vacío), el comando `estado_configuracion` lo
//!   reporta con la ruta exacta del archivo a editar. Nunca se inventa un valor
//!   ni se escribe una credencial en el repositorio.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Nombre del archivo dentro de `app_data_dir`.
pub const NOMBRE_ARCHIVO: &str = "config.json";

/// API pública del despliegue en Railway. Se compila en el binario para que
/// una instalación nueva sepa de dónde consumir datos sin editar archivos.
pub const API_URL_PRODUCCION: &str = "https://api-production-380e9f1c.up.railway.app";

/// Token LAN por defecto, compartido por todas las pantallas de la cafetería.
/// Es sustituible con `WS_TOKEN` o editando `config.json`.
pub const WS_TOKEN_PREDETERMINADO: &str = "cafe-itsh-lan-2026";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConfiguracionApp {
    /// URL base de la API (Railway en producción), sin barra final.
    pub api_url: String,
    /// Secreto compartido del WebSocket local (nunca se devuelve al frontend).
    pub ws_token: String,
    pub ws_puerto: u16,
    /// IP privada explícita de enlace; `null` = elegir automáticamente.
    pub ws_host: Option<String>,
}

impl Default for ConfiguracionApp {
    fn default() -> Self {
        Self {
            api_url: String::new(),
            ws_token: String::new(),
            ws_puerto: 3030,
            ws_host: None,
        }
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ErrorConfig {
    #[error("no se pudo leer/crear la configuración: {0}")]
    Archivo(String),
    #[error("la configuración guardada no es válida: {0}")]
    Formato(String),
}

/// Ruta completa del archivo de configuración.
pub fn ruta_config(carpeta: &Path) -> PathBuf {
    carpeta.join(NOMBRE_ARCHIVO)
}

/// Configuración sembrada desde el entorno del proceso (sólo primer arranque).
fn desde_entorno() -> ConfiguracionApp {
    ConfiguracionApp {
        api_url: env::var("API_URL")
            .unwrap_or_else(|_| API_URL_PRODUCCION.to_string())
            .trim_end_matches('/')
            .to_string(),
        ws_token: env::var("WS_TOKEN").unwrap_or_else(|_| WS_TOKEN_PREDETERMINADO.to_string()),
        ws_puerto: env::var("WS_PUERTO")
            .ok()
            .and_then(|valor| valor.parse::<u16>().ok())
            .unwrap_or(3030),
        ws_host: env::var("WS_HOST")
            .ok()
            .map(|valor| valor.trim().to_string())
            .filter(|valor| !valor.is_empty()),
    }
}

/// Carga la configuración desde `app_data_dir`. Si no existe, la crea con los
/// valores del entorno para que el primer arranque en desarrollo no exija
/// editar un archivo a mano.
pub fn cargar(carpeta: &Path) -> Result<ConfiguracionApp, ErrorConfig> {
    let ruta = ruta_config(carpeta);
    if ruta.exists() {
        let texto = fs::read_to_string(&ruta).map_err(|e| ErrorConfig::Archivo(e.to_string()))?;
        let config: ConfiguracionApp =
            serde_json::from_str(&texto).map_err(|e| ErrorConfig::Formato(e.to_string()))?;
        return Ok(config.normalizada());
    }
    let config = desde_entorno().normalizada();
    guardar(carpeta, &config)?;
    Ok(config)
}

/// Reemplaza el archivo de configuración con los valores dados.
pub fn guardar(carpeta: &Path, config: &ConfiguracionApp) -> Result<(), ErrorConfig> {
    fs::create_dir_all(carpeta).map_err(|e| ErrorConfig::Archivo(e.to_string()))?;
    let texto = serde_json::to_string_pretty(config)
        .map_err(|e| ErrorConfig::Formato(e.to_string()))?;
    fs::write(ruta_config(carpeta), texto).map_err(|e| ErrorConfig::Archivo(e.to_string()))
}

impl ConfiguracionApp {
    /// Recorta espacios y barras finales para que la URL sea comparable.
    pub fn normalizada(mut self) -> Self {
        self.api_url = self.api_url.trim().trim_end_matches('/').to_string();
        self.ws_token = self.ws_token.trim().to_string();
        self.ws_host = self
            .ws_host
            .take()
            .map(|valor| valor.trim().to_string())
            .filter(|valor| !valor.is_empty());
        if self.ws_puerto == 0 {
            self.ws_puerto = 3030;
        }
        self
    }

    /// Claves que impiden arrancar con normalidad. `wsToken` degrada sólo el
    /// KDS en vivo; `apiUrl` bloquea cobros y sincronización.
    pub fn faltantes(&self) -> Vec<&'static str> {
        let mut faltan = Vec::new();
        if self.api_url.is_empty() {
            faltan.push("apiUrl");
        }
        if self.ws_token.is_empty() {
            faltan.push("wsToken");
        }
        faltan
    }

    pub fn listo(&self) -> bool {
        self.faltantes().is_empty()
    }

    /// Mensaje de setup explícito, con la ruta del archivo a editar. Nunca
    /// incluye valores de secretos.
    pub fn mensaje_setup(&self, carpeta: &Path) -> String {
        if self.listo() {
            return String::new();
        }
        format!(
            "Configuración incompleta: faltan {}. Edita {} (consulta \
             specs/009-escritorio-tauri-offline/quickstart.md). No se escriben \
             credenciales en el repositorio.",
            self.faltantes().join(", "),
            ruta_config(carpeta).display()
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cafeteria-config-test-{}-{}", nombre, std::process::id()))
    }

    #[test]
    fn crea_el_archivo_en_el_primer_arranque_y_lo_reutiliza() {
        let carpeta = carpeta_temporal("primero");
        let _ = fs::remove_dir_all(&carpeta);
        let inicial = ConfiguracionApp {
            api_url: "https://api.ejemplo.test/".to_string(),
            ws_token: "token-local-largo-y-secreto".to_string(),
            ..ConfiguracionApp::default()
        };
        guardar(&carpeta, &inicial).unwrap();
        let cargada = cargar(&carpeta).unwrap();
        assert_eq!(cargada.api_url, "https://api.ejemplo.test");
        assert_eq!(cargada.ws_puerto, 3030);
        assert!(cargada.listo());

        // Un cambio manual en el archivo gana sobre el entorno del proceso.
        let editada = ConfiguracionApp {
            api_url: "https://otra.ejemplo.test".to_string(),
            ws_token: cargada.ws_token.clone(),
            ws_puerto: 3131,
            ws_host: Some("192.168.1.10".to_string()),
            ..ConfiguracionApp::default()
        };
        guardar(&carpeta, &editada).unwrap();
        assert_eq!(cargar(&carpeta).unwrap(), editada.normalizada());
        let _ = fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn el_primer_arranque_ya_sabe_donde_esta_la_api() {
        let inicial = desde_entorno();
        assert_eq!(inicial.api_url, "https://api-production-380e9f1c.up.railway.app");
        assert!(!inicial.ws_token.is_empty());
        assert!(inicial.listo());
    }

    #[test]
    fn reporta_las_claves_faltantes_sin_revelar_secretos() {
        let carpeta = carpeta_temporal("incompleta");
        let config = ConfiguracionApp::default();
        assert_eq!(config.faltantes(), vec!["apiUrl", "wsToken"]);
        let mensaje = config.mensaje_setup(&carpeta);
        assert!(mensaje.contains("apiUrl") && mensaje.contains("wsToken"));
        assert!(mensaje.contains("config.json"));
        assert!(!mensaje.contains("token-local"));
        let _ = fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn un_archivo_danado_no_tumba_la_app_sino_que_se_reporta() {
        let carpeta = carpeta_temporal("danada");
        let _ = fs::remove_dir_all(&carpeta);
        fs::create_dir_all(&carpeta).unwrap();
        fs::write(ruta_config(&carpeta), "{ esto no es json").unwrap();
        assert!(matches!(cargar(&carpeta), Err(ErrorConfig::Formato(_))));
        let _ = fs::remove_dir_all(&carpeta);
    }
}
