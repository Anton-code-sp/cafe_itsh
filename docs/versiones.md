# Versiones del sistema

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

**Pendiente para esta versión**
- T045: despliegue real en Render y aplicación de la migración
  `migrations/004_clave_idempotencia_pedido.sql` en Supabase.
- Validación manual en Windows/WebView2 y en la red local del plantel.
- Icono `.ico` para generar el instalador MSI (el ejecutable de release sí
  compila).

**Verificación**: 215 pruebas backend, 64 pruebas Rust, lint y build de
backend, frontend y escritorio en verde. Detalle en
`docs/verificacion-final.md`.
