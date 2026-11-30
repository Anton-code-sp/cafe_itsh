# Versiones del sistema

## v1.0.1 — 2026-11-30 (versión de entrega / cierre del MVP)

Versión **publicada y desplegada**. Consolida el MVP, la app de escritorio y el
cierre académico. Es la referencia definitiva: el tag `v1.0.0` quedó como
instantánea previa al despliegue (apunta a un commit anterior) y no se fuerza.

**Incluye**
- API en **Railway** con PostgreSQL administrado: `https://api-production-380e9f1c.up.railway.app`
  (`GET /api/health` → `{"status":"ok"}`), migraciones `001`–`005` aplicadas y
  `backend/scripts/predeploy.sh` como `preDeployCommand`.
- Menú, pedidos anticipados y de mostrador, pagos sandbox, cocina, estados,
  seguimiento y notificaciones. Cambio de contraseña, repetir/limpiar menú y
  control de duplicados (`005_platillo_nombre_unico.sql`, `ON CONFLICT DO NOTHING`).
- Política de privacidad pública en `/privacidad` (web y escritorio), con
  responsable y correo de contacto.
- App de escritorio **Tauri 2** offline-first (cola SQLite, WebSocket LAN,
  sincronización idempotente), instalador MSI con icono propio y sin consola
  en release: `desktop/installer/CafeteriaITSH_1.0.0_x64.msi`
  (SHA-256 `18A60E0D1C2E365AE52199AC48B82B37C6FE7C81DDBA8214382C6EF48B708832`).
- Catálogo de 10 platillos con nombres únicos y menú `2026-12-01` con 10
  platillos variados.
- Cierre documental: `docs/acta-cierre-demo.pdf`, 7 evidencias QA + consulta
  SQL en `docs/evidencias/`, y `docs/expediente-entrega.md`.

**Verificación**: 257/257 pruebas backend, `typecheck` y `build` del backend,
`lint` y `build` del frontend, `build` del escritorio; login, health, menú y
`/privacidad` con `200`. Detalle en `docs/verificacion-final.md` (sección
"Cierre v1.0.1").

**Alcance congelado**: pasarela de pago real, pruebas E2E/carga, métricas de
piloto y validación en LAN quedan como siguiente entrega, no como pendiente del
MVP (`docs/expediente-entrega.md`).

> **Expediente académico**: el acta (`docs/acta-cierre-demo.pdf`), las evidencias
> (`docs/evidencias/`), el plan de pruebas y `docs/expediente-entrega.md` son
> archivos **locales** que se entregan por Drive/Moodle y no se versionan en
> GitHub, por decisión del responsable. Este repositorio conserva el código,
> las migraciones, las specs y el historial de versiones/sprints/verificación.

## v1.0.0 — 2026-11-24

Versión de cierre del MVP más la extensión de escritorio del sprint 7.

**Incluye**
- MVP completo: autenticación y roles, menú, pedidos anticipados y de
  mostrador, pagos, cocina, estados, seguimiento y notificación de pedido listo.
- App de escritorio para Windows (Tauri) para administrador, cajero y cocinero;
  los clientes siguen usando la web.
- Operación sin internet: cola SQLite compartida, WebSocket en la red local,
  sincronización idempotente con la API y aviso de reconexión.
- API desplegable en Render con base de datos Supabase.

**Pendiente para esta versión** *(resuelto en v1.0.1, 2026-11-30)*
- T045: el despliegue se hizo en **Railway** con PostgreSQL administrado (no
  Render/Supabase); la migración `004` se aplica desde `predeploy.sh`. ✅
- Validación manual en Windows/WebView2 y en la red local del plantel: queda
  como línea de la siguiente entrega, documentada en el expediente. ✅ registro
- Icono `.ico` e instalador MSI generado y distribuido. ✅

**Verificación**: 215 pruebas backend, 64 pruebas Rust, lint y build de
backend, frontend y escritorio en verde. Detalle en
`docs/verificacion-final.md`. La verificación definitiva del cierre es la de
v1.0.1 (257 pruebas).
