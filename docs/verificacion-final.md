# Verificación final — quickstarts 002–006 y 009

**Fecha**: 2026-10-14
**Rama**: `spec/006-order-tracking-notifications`
**Contexto**: cierre de T027 (Sprint 5). Corrida de punta a punta de los
quickstarts de las specs 002–006 contra el backend real (`localhost:3001`,
Postgres local) más la suite automatizada.

## Comandos de verificación

| Verificación | Comando / script | Resultado |
|---|---|---|
| V7 backend (tests + typecheck) | `cd backend && npm test && npm run typecheck` | ✅ 178 tests en verde, `tsc --noEmit` sin errores |
| Build backend | `cd backend && npm run build` | ✅ |
| Frontend | `cd frontend && npm run lint && npm run build` | ✅ sin errores |
| Quickstarts 002–005 (API) | `smoke-quickstarts.ps1` (Fase A cutoff 00:00 + Fase B 23:59/UTC) | ✅ 42/42 checks |
| Quickstart 006 V1–V4 | `smoke-v1v4.ps1` | ✅ |
| Quickstart 006 V5–V6 | `smoke-v5v6.ps1` | ✅ |

## Resultados por quickstart

### 002 — Fundación y autenticación

- **V1 login**: 4 roles (`admin@itsx.mx`, `cajero@itsx.mx`,
  `cocinero@itsx.mx`, alumno recién registrado) → `200`; password incorrecta →
  `401 "Credenciales inválidas"`. ✅
- **V2 permisos básicos**: cocinero en `/api/users` → `403`; sin token →
  `401`. ✅
- **V3 registro de cliente**: dominio `itsx.mx` → `200` + login automático;
  correo repetido → `409`; dominio no permitido (`@gmail.com`) → `400`. ✅
  - **Hallazgo corregido en este cierre**: `isAllowedEmailDomain` estaba
    declarado en `env.ts` pero no se validaba en el registro (002 V3 lo
    exige). Fix en `backend/src/services/userService.ts` (commit
    `36c8903`) + test unitario (178 → 178 con el nuevo caso incluido).
- **V4 seed**: `npm run seed` dos corridas seguidas → `exit 0` sin duplicados
  (`ON CONFLICT DO NOTHING`). ✅
- **V5 usuarios operativos**: admin crea cajero (`password_hash` nunca
  expuesto) → login OK; `PATCH {activo:false}` → login posterior rechazado
  con `403 "Cuenta desactivada"`. ✅

### 003 — Gestión de menú

- **V1 consulta**: `GET /api/menu` con sesión de alumno → `200` con
  `fecha` + `items`. ✅
- **V2 catálogo**: crear platillo → `201`; sin nombre → `400`;
  deshabilitar otro platillo → la fila **sigue existiendo** marcada inactiva
  (se conserva el historial) y la Torta creada permanece activa para
  publicarse. ✅
- **V3 publicación**: publicar Torta en el menú de hoy → `201`; publicar el
  mismo platillo dos veces el mismo día → `409`. ✅
- **V4 reflejo inmediato**: `PATCH` de `disponible:false` y de `precio:45`
  sobre la fila del día → el siguiente `GET /api/menu` del alumno refleja
  ambos cambios. ✅
- **V5 permisos**: cocinero en `/api/dishes` → `403`; sin sesión → `401`. ✅

### 004 — Pedido anticipado y pago

- **V1 preview/quote**: `GET /api/orders/quote` → `200` con `total`
  calculado por el servidor y `canOrder:true`. ✅
- **V2 flujo con pago**: crear → folio `PED-…` + estado `Pendiente`;
  `POST /payments/:id/confirm` → `Pagado`; segunda confirmación → `409`;
  `GET /orders/:id` refleja estado y pago. ✅
- **V3 ventana de 10 minutos**:
  - Con corte rebasado (`CUTOFF_TIME=00:00`, hora local 00:10): quote →
    `canOrder:false`; creación → `409` "al menos 10 minutos". ✅
  - Con corte abierto (`CUTOFF_TIME=23:59`): creación permitida. ✅
- **V4 sin pago**: pedido sin confirmar queda `Pendiente` con `pago:null`. ✅
- **V5 platillo no disponible**: marcar `disponible:false` → quote y
  creación rechazados. ✅
- **V6 cancelaciones**: cancelar `Pendiente` y cancelar `Pagado` →
  `Cancelado`. ✅
- **Permisos/validación**: pedido inexistente → `404`; pedido ajeno → `403`;
  `items:[]` → `400`; sin sesión → `401`. ✅

### 005 — Mostrador y cocina

- **V1 cobro de mostrador**: `POST /api/counter/orders` → folio
  `MOS-…`, estado `Pagado`, pago `efectivo` y visible en
  `/counter/orders/recent`. ✅
- **V2 deshacer**: `undo` → `Cancelado`; segundo `undo` → `409`. ✅
- **V3 cola FIFO**: con anticipado `Pagado` y mostrador `Pagado`, la cola
  (`GET /kitchen/orders`) viene ordenada por `creado_en ASC`, con badge de
  origen (`tipo`); el pedido del alumno **sin pagar** y los cancelados no
  aparecen. ✅
- **V4 avance de estados**: `start` → `En preparación`; `ready` → `Listo`
  (la tarjeta sale de la cola); `start` sobre `Listo` → `409`; `ready`
  sobre `Pagado` → `409`. ✅
- **V6 permisos cruzados**: cocinero en caja `403`, cajero en cocina `403`,
  alumno en ambos `403`. ✅
- **V5 (UI en vivo, 10 s)**: pendiente de demo en navegador.

### 006 — Seguimiento, notificaciones y pulido (Sprint 5)

- **V1 lista de pedidos**: `/api/my-orders` ordenada con detalle, total y
  fecha de recolección. ✅
- **V2 refetch**: cambios de estado (cocina → `Listo`) se reflejan en
  `/my-orders` sin recarga manual. ✅
- **V3 notificación sandbox**: transición a `Listo` genera el aviso con
  asunto correcto, fila `enviada` en `/notifications` y log sandbox. ✅
- **V4 aislamiento**: alumno A sobre pedido de alumno B → `403` (detalle y
  avisos); listas separadas. ✅
- **V5 reporte admin**: permisos `401`/`403`, rango inválido → `400`,
  consistencia `resumen` vs SQL del día y `porEstado`/`porTipo` sumando el
  mismo total. ✅
- **V6 cancelación en UI/API**: `409` en `En preparación` y `Listo` (la UI
  oculta el botón y muestra el mensaje); flujo alumno → cocina → `Listo`
  visible en `/my-orders`. ✅
- **V7 pruebas**: 178 tests + typecheck. ✅

## Notas y pendientes

1. **Dominio institucional (002 V3)**: el registro ahora valida
   `ALLOWED_EMAIL_DOMAINS` (`itsx.mx`, `its.edu.mx`); commit `36c8903`.
2. **Desvíos de datos de corridas previas**: el cajero de prueba del smoke
   queda desactivado a propósito (002 V5) y un platillo de prueba queda
   inactivo (003 V2); el menú del día puede conservar filas publicadas por
   los smokes (comportamiento esperado: no hay limpieza automática).
3. **Demo en navegador** (usuario): resuelta en el cierre v1.0.1 con la
   demostración funcional final registrada en `docs/acta-cierre-demo.pdf`
   (login, health, menú y `/privacidad` en `200`, quickstarts y evidencias QA).
4. Los scripts de verificación `smoke-*.ps1` referidos arriba no están en el
   repo (nota histórica); la verificación del cierre se hizo con los comandos
   `npm`/`cargo` de la sección "Cierre v1.0.1" al final de este documento.

---

# Verificación final — Sprint 009 (Escritorio offline-first)

**Fecha**: 2026-11-23
**Rama**: `spec/009-escritorio-tauri-offline`
**Quickstart**: `specs/009-escritorio-tauri-offline/quickstart.md`
**Contexto**: cierre de T048. Se ejecutaron todos los comandos del quickstart
que son ejecutables en este entorno. Los escenarios 1–4 requieren la API
desplegada en Render, Supabase, WebView2 y dos o tres clientes en la LAN;
T045 (despliegue) está fuera de este lote por decisión del controlador, así que
se registran como **pendientes de despliegue**, no como fallos.

## Comandos ejecutados

| Comando (directorio) | Resultado | Salida representativa |
| --- | --- | --- |
| `npm test` (`backend/`) | ✅ | `Test Files 31 passed (31)` / `Tests 211 passed (211)` |
| `npm run typecheck` (`backend/`) | ✅ | `tsc --noEmit`, sin errores |
| `npm run build` (`backend/`) | ✅ | `tsc -p tsconfig.json`, sin errores |
| `npm run lint` (`frontend/`) | ✅ | `eslint .`, sin errores |
| `npm run build` (`frontend/`) | ✅ | `✓ 2030 modules transformed`, `✓ built in 660ms` |
| `npm run build` (`desktop/`) | ✅ | `✓ 2029 modules transformed`, `✓ built in 6.51s` |
| `cargo test --manifest-path src-tauri/Cargo.toml` (`desktop/`) | ✅ | 11 destinos, **54 pruebas** en verde, 0 fallos |
| `cargo check --manifest-path src-tauri/Cargo.toml --all-targets` | ✅ | `Finished dev profile ... in 2.31s`, sin advertencias |
| `npm run tauri build` (`desktop/`) | ⚠️ | Compila `target\release\desktop.exe` en 4m35s; falla el **empaquetado MSI**: `Couldn't find a .ico icon` |

Las 211 pruebas del backend incluyen las dos nuevas de T046 (validación de la
cadena PostgreSQL de Supabase, `src/config/env.test.ts`). Las 54 pruebas Rust
incluyen las tres nuevas de T047 (token largo/sin espacios, comparación sin
coincidencias parciales y rechazo del token débil antes de enlazar,
`tests/websocket_test.rs`).

## Resultado de los escenarios del quickstart

### Escenario 1 — Pedido de mostrador sin internet

**Pendiente de despliegue y de entorno.** Requiere la app de escritorio abierta
(en Windows con WebView2), desconectar el internet y dos clientes más en la LAN.
En este entorno sólo se puede verificar la lógica local: `cargo test` cubre el
guardado sin red con UUID y folio (`queue_offline`), la difusión de
`pedido.creado` a los clientes (`websocket_events`) y la recepción concurrente
(`concurrent_clients`). La latencia < 5 s y la visualización en pantalla no se
pudieron medir sin la ventana real.

### Escenario 2 — Reconexión y sincronización

**Pendiente de despliegue.** Necesita la API de Render y Supabase para confirmar
que los pedidos llegaron una sola vez. Evidencia local: `sync_test` (marcado
`sincronizado` con la misma clave), `sync_retry` (reanudación sin duplicar) y
`sync_lock` (una sola pasada concurrente), además de las pruebas de idempotencia
del backend.

### Escenario 3 — Conflicto de menú

**Pendiente de despliegue.** Requiere editar el precio desde la web con internet
y desde el escritorio sin él. Evidencia local: `sync_menu_conflict` (conflicto
detectado, operación conservada, reintento sin sobrescribir) y el
`ConflictDialog` del frontend verificado por `lint`/`build`.

### Escenario 4 — Reintento interrumpido

**Pendiente de despliegue.** Requiere cortar la conexión a mitad del envío contra
la API real. Evidencia local: `sync_retry` (reanudación con la misma clave) y
`orderService.idempotency.test.ts` (mismo folio y una sola creación). El
archivo `syncService.test.ts` al que se hacía referencia aquí fue eliminado:
la lógica equivalente vive en las pruebas Rust de `desktop/src-tauri/tests/`.

## Criterios de éxito (SC-001 a SC-006)

| Criterio | Estado |
| --- | --- |
| SC-001 — visibilidad en cocina < 5 s sin internet | Pendiente de despliegue/entorno (lógica local en verde) |
| SC-002 — reconexión sin duplicados en la API | Pendiente de despliegue (pruebas locales en verde) |
| SC-003 — reintento interrumpido sin pérdida | Pendiente de despliegue (pruebas locales en verde) |
| SC-004 — flujo de mostrador sin asistencia ni errores de red | Pendiente de demo en la máquina anfitriona |
| SC-005 — clientes con estados idénticos | Pendiente de entorno LAN (pruebas de concurrencia en verde) |
| SC-006 — verificaciones existentes en verde + pruebas nuevas | ✅ 211 tests backend, 54 tests Rust, lint/build backend, frontend y desktop |

## Hallazgos y pendientes

1. **Empaquetado MSI**: `npm run tauri build` termina el binario de release
   (`desktop\src-tauri\target\release\desktop.exe`) pero no genera el instalador:
   Tauri pide un archivo `.ico` y `tauri.conf.json` declara
   `bundle.targets: ["msi"]` sin `bundle.icon`. No se modificó la configuración
   de Tauri (restricción de la tarea). Hace falta un icono `.ico` y declararlo,
   o desactivar el objetivo MSI, antes de distribuir la app.
2. **Demo en vivo**: sin WebView2 ni clientes LAN en este entorno no se pudieron
   abrir `/admin`, `/caja` y `/cocina` en la ventana empaquetada, ni cronometrar
   el escenario 1. Queda para la máquina anfitriona tras T045.
3. **Despliegue (T045)**: Render y Supabase siguen sin configurarse; por eso los
   cuatro escenarios de integración están marcados como pendientes y no como
   fallos. El repo sólo contiene plantillas sin secretos (T046).
4. El aviso `[PLUGIN_TIMINGS]` de Tailwind durante `npm run build` en `desktop/`
   es informativo: el build termina con `✓ built`.

---

# Correcciones de la revisión final (sprint-7)

**Fecha**: 2026-11-23. Se corrigieron los hallazgos de integración de la revisión
final de la rama. Los resultados de esta pasada (no incluidos en la tabla
anterior, que corresponde al cierre de T048) son:

| Comando (directorio) | Resultado | Salida representativa |
| --- | --- | --- |
| `npm test` (`backend/`) | ✅ | `Test Files 32 passed (32)` / `Tests 215 passed (215)` (4 nuevos de `orderSchemas.cola.test.ts`) |
| `cargo test --manifest-path desktop/src-tauri/Cargo.toml` | ✅ | 11 destinos, **64 pruebas** en verde, 0 fallos (3 de configuración, 6 nuevos de mapeo/clasificación/WS) |
| `cargo check --manifest-path desktop/src-tauri/Cargo.toml --all-targets` | ✅ | `Finished dev profile`, sin errores |
| `npm run lint` (`frontend/`) | ✅ | `eslint .`, sin salida de error |
| `npm run build` (`frontend/`) | ✅ | `✓ 2031 modules transformed`, `✓ built in 665ms` |
| `npm run build` (`desktop/`) | ✅ | `✓ 2030 modules transformed`, `✓ built in 604ms` |

## Afirmaciones corregidas en esta pasada

1. **Idempotencia**: `X-Idempotency-Key` sólo se persiste en la creación de
   pedidos. `/start`, `/ready`, `/deliver`, `/cancel` y los PATCH de menú no la
   registran: la afirmación anterior de que "cada una admite la cabecera" era
   falsa. Ver `specs/009-escritorio-tauri-offline/contracts/api-y-websocket.md`.
2. **409 con valor remoto**: los endpoints reales de menú no tienen control
   optimista de concurrencia, así que no devuelven el valor remoto. El código
   ya lo lee si aparece, pero se marca como **aspiracional**.
3. **Confirmaciones WS**: el servidor local descarta los mensajes entrantes; no
   hay confirmaciones de recepción del cliente. Se documenta como aspiracional.
4. **Estado completo al reconectar**: no existe un snapshot enviado por el
   servidor; el cliente vuelve a leer API + cola (`refresh()`, `hayPendientes()`).
5. **Referencia eliminada**: `syncService.test.ts` no existe; la cobertura
   equivalente está en `orderService.idempotency.test.ts` y en
   `desktop/src-tauri/tests/sync_retry.test.rs`.
6. **Dirección de la cola**: `cambio_menu` ya no apunta a `/api/admin/menu`
   (inexistente), sino a `PATCH /api/admin/menu-day/:id` y `PATCH /api/dishes/:id`.

El detalle de cada hallazgo, decisiones y preocupaciones está en
`.superpowers/sdd/sdd-plan/final-fix-report.md`.

---

# Cierre v1.0.1 — verificación definitiva (2026-11-30)

**Rama**: `master` · **Tag**: `v1.0.1` · **Entorno**: Railway + PostgreSQL
administrado · **Producción**: https://api-production-380e9f1c.up.railway.app

Verificación fresca ejecutada en el cierre del MVP. Sustituye, como referencia
definitiva, a las tablas históricas anteriores (eran de ramas `spec/00N-*`).

## Comandos ejecutados

| Verificación | Comando | Resultado |
|---|---|---|
| Pruebas backend | `cd backend && npm test` | ✅ **257/257** en 40 archivos, 0 fallos |
| Tipos backend | `cd backend && npm run typecheck` | ✅ `tsc --noEmit` sin errores |
| Build backend | `cd backend && npm run build` | ✅ |
| Lint frontend | `cd frontend && npm run lint` | ✅ `eslint .` sin errores |
| Build frontend | `cd frontend && npm run build` | ✅ `tsc -b && vite build` |
| Build escritorio | `cd desktop && npm run build` | ✅ CSS del bundle 33.73 kB (`@source`) |
| Instalador MSI | `desktop/installer/CafeteriaITSH_1.0.0_x64.msi` | ✅ existe, SHA-256 `18A60E0D…48B708832` |

## Comprobaciones HTTP contra producción

| petición | resultado |
|---|---|
| `GET /api/health` | `200 {"status":"ok"}` |
| `POST /api/auth/login` (admin@itsx.mx) | `200` + JWT |
| `GET /api/menu` (con JWT) | `200` |
| `GET /privacidad` (web y escritorio) | `200` |
| `POST /api/admin/menu-day/copy` (destino lleno) | `200` `{"copiados":0,"omitidos":56}` — no duplica |

## Datos y migraciones

- Migraciones `001`–`005` aplicadas en orden; `005_platillo_nombre_unico.sql`
  crea `uq_platillo_nombre UNIQUE(nombre)` antes del seed.
- `backend/scripts/predeploy.sh` (migraciones + seed idempotente + rehash) se
  ejecuta como `preDeployCommand` (`sh /app/backend/scripts/predeploy.sh`).
- Catálogo: 10 platillos, 10 nombres distintos; menú `2026-12-01`: 10
  platillos variados, 10 nombres distintos.
- Consulta de trazabilidad: `docs/evidencias/consulta-evidencia.sql`.

## Evidencias y acta

- `docs/evidencias/`: 7 fichas `qa-*.png`, 4 salidas `qa-NN-*-test.txt` y la
  consulta SQL (expediente académico local, no versionado en GitHub).
- `docs/acta-cierre-demo.pdf`: acta de cierre y demostración funcional.
- `docs/expediente-entrega.md`: inventario de los 22 archivos locales y los
  últimos pasos manuales (publicar Notion, subir a Moodle, firma).

## Alcance congelado (siguiente entrega, no pendiente del MVP)

Pasarela de pago real, pruebas E2E y de carga, métricas del piloto y validación
en la LAN del plantel con WebView2 y 2–3 clientes. Quedan documentados en
`docs/expediente-entrega.md`; no bloquean el cierre de la v1.0.1.
