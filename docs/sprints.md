# Roadmap de Sprints — Sistema de Pedidos Anticipados Cafetería ITSH

**Creado**: 2026-10-11
**Spec maestra**: `specs/001-advance-order-system/spec.md`
**Duración**: 5 sprints × 2 semanas (10 semanas)

Cada sprint es una feature independiente de speckit con su propio directorio
`specs/00N-*/`. La spec maestra (001) define el producto completo; cada spec de
sprint es un subconjunto trazable de ella (historias, FRs y criterios).

## Ciclo speckit por sprint

1. Arrancar la feature del sprint: trabajar sobre `specs/00N-*/spec.md`.
2. Generar el plan: `/speckit.plan` → `plan.md` (+ research, data-model,
   contracts) y **revisarlo** antes de continuar.
3. Generar tareas: `/speckit.tasks` → `tasks.md`.
4. Implementar siguiendo `tasks.md`, con commits pequeños y tests (Vitest).
5. **Demo del sprint**: validar los criterios de aceptación con la patrocinadora.
6. Actualizar este documento marcando el sprint como completado.

## Vista general

| Sprint | Semanas (est.) | Feature speckit | Historias de 001 | Demo del sprint |
|---|---|---|---|---|
| 1 | 1–2 (2026-10-13 → 10-26) | `specs/002-foundation-auth/` | US6 + infraestructura | Login por rol y rutas protegidas |
| 2 | 3–4 (2026-10-27 → 11-09) | `specs/003-menu-management/` | US7 + US1 | Admin publica el menú; alumno lo consulta en el móvil |
| 3 | 5–6 (2026-11-10 → 11-23) | `specs/004-advance-orders-payment/` | US2 | Flujo alumno: menú → pedido → pago anticipado |
| 4 | 7–8 (2026-11-24 → 12-07) | `specs/005-counter-kitchen/` | US3 + US4 | Cajero captura mostrador; cocina procesa en pantalla |
| 5 | 9–10 (2026-12-08 → 12-21) | `specs/006-order-tracking-notifications/` | US5 + pulido | Notificación de pedido listo + demo completa |
| 7 | 11 (2026-11-23 → cierre 11-30) | `specs/009-escritorio-tauri-offline/` | US1–US4 de 009 | ✅ Escritorio offline-first desplegado en Railway + MSI |

> Las fechas son estimadas; se ajustan al calendario real del plantel.

## Cierre del proyecto (v1.0.1 — 2026-11-30)

**Estado general: ✅ TERMINADO.** Los sprints 1–5 y el sprint 7 están cerrados;
el MVP quedó desplegado en Railway, con app de escritorio Tauri offline-first,
257 pruebas en verde, evidencias QA, acta de cierre y expediente de entrega.
Las demos de navegador de los sprints 3–5 se integraron en la demostración
funcional final registrada en `docs/acta-cierre-demo.pdf` y
`docs/verificacion-final.md`. El detalle de versión está en `docs/versiones.md`;
el inventario de entrega y los últimos pasos manuales (publicar Notion, subir a
Moodle, firma de la patrocinadora) en `docs/expediente-entrega.md`. El trabajo
post-MVP (pasarela real, E2E/carga, métricas de piloto, validación en LAN) está
congelado como siguiente entrega y no forma parte de este cierre.

### Feature transversal — Base de diseño (`specs/007-ui-foundation/`)

**Estado**: ✅ Implementado (2026-10-13) — 18/18 tareas; tokens de
`.stitch/DESIGN.md` aplicados en `frontend/src/index.css` (paleta crema/espresso/
verde institucional, escala tipográfica Plus Jakarta Sans + Inter, radios),
componentes shadcn/ui en `frontend/src/components/ui/` (button, card, input,
label, badge, dialog) + `StatusBadge` para los 6 estados de pedido, y todas las
pantallas migradas del estilo ámbar/stone previo. Verificación: `tsc -b` +
`vite build` + `eslint` en verde, cero clases `amber-`/`stone-`/`bg-red-`/`bg-green-`
en el frontend. Sin tests unitarios (feature de presentación).

### Feature transversal — Rediseño operativo de UI (`specs/008-ui-redesign/`)

**Estado**: ✅ Completado (2026-10-14) — 24/24 tareas. Rediseño de las 4
áreas: drawer + bottom bar en los 4 layouts (`RoleNavDrawer`/`BottomBar`),
landing de administrador en `/admin` (4 tarjetas + resumen del menú), caja
partida en 4 pantallas (Capturar con buscador/chips/stepper 44 px y barra
flotante, Cobro en un solo paso con resultado éxito/error, Entregas, home
con "Últimos pedidos"), KDS con sondeo a 4 s + indicador "act. hace X s" /
"Sin conexión — reintentando…" y tarjeta rediseñada (folio, chip origen,
cliente, hora registro/recolección, "¡Retrasado!", partidas ≥20 px, CTA
48 px), y menú del cliente con búsqueda en vivo, chips de categoría
derivados del catálogo, total flotante con `formatCents`, más aviso
"¡Listo para recoger!" (borde `status-ready`) en mis pedidos, detalle y
confirmación. Backend: endpoints `GET /api/counter/orders/ready`,
`POST /api/counter/orders/:id/deliver` y `POST /api/counter/orders/:id/cancel`
(FR-016/FR-021); `getKitchenQueue` ahora incluye cliente y hora de
recolección. Verificación final: 192 tests backend + `tsc` + build en verde;
frontend `eslint` + `tsc -b` + `vite build` en verde, 0 clases prohibidas.
Fuente de diseño: `design/*.md` (puntos 4–5) con tokens de
`.stitch/DESIGN.md`.

---

## Sprint 1 — Fundamentos y autenticación

**Feature**: `specs/002-foundation-auth/`

**Estado**: ✅ Completado (2026-10-12) — 43/43 tareas, 37 tests backend en
verde, build frontend OK, quickstart verificado a nivel API (login 4 roles,
registro, 403/409/400/404, seed idempotente). Demo en navegador aprobada
por la patrocinadora (2026-10-12).

**Objetivo**: base técnica y de seguridad: base de datos, login con JWT, y el
esqueleto del frontend (app única con rutas por rol).

**Entra**:
- Framework de migraciones y esquema inicial de `usuarios` y `roles` en PostgreSQL.
- Backend: `POST /api/auth/login`, `POST /api/auth/register` (solo clientes),
  JWT + bcrypt, middleware de autorización por rol.
- Seed de cuentas operativas iniciales (admin, cajero, cocinero).
- Frontend: scaffold Vite + React + TS, Tailwind + shadcn/ui, React Router con
  `/login`, `/admin`, `/caja`, `/cocina`, `/menu`, `/mis-pedidos` protegidas.
- Pantalla de login y layouts por rol.
- Gestión de usuarios operativos (US6): el administrador crea, edita y
  deshabilita cajeros y cocineros desde `/admin`.

**No entra**: menú, pedidos, pagos y notificaciones. El registro de clientes
(alumno/docente) sí entra.

**Criterios de aceptación**:
- Credenciales válidas de cada rol redirigen a su ruta; inválidas muestran
  mensaje claro sin revelar si la cuenta existe.
- Acceder a una ruta sin sesión redirige a `/login`; con otro rol, se deniega.
- Las contraseñas nunca viajan ni se almacenan en texto plano.
- `npm test` y `npm run typecheck` en verde (backend y frontend).

---

## Sprint 2 — Gestión de menú y consulta de menú

**Feature**: `specs/003-menu-management/`

**Estado**: ✅ Completado (2026-10-12) — 30/30 tareas, 67 tests backend en
verde, build + lint frontend OK, quickstart verificado a nivel API (V1–V5:
consulta, catálogo, publicación con 409, reflejo de precio/disponibilidad,
permisos 403/401). Demo en navegador aprobada por la patrocinadora
(2026-10-12).

**Objetivo**: el admin publica el menú del día y los alumnos/docentes lo
consultan.

**Entra**:
- Migraciones: tablas `platillos`, `menu_del_dia`, especiales del día.
- Backend CRUD: platillos, menú del día, especiales, precios, disponibilidad.
- Frontend admin (`/admin`): gestión de platillos y menú del día.
- Frontend clientes (`/menu`): consulta del menú con precios, disponibilidad y
  especiales del día.

**No entra**: pedidos, carrito, pagos.

**Criterios de aceptación**:
- Un platillo marcado no disponible aparece identificado como tal y no se puede
  seleccionar para pedir.
- Los cambios de precio/disponibilidad se reflejan de inmediato en `/menu`.
- El menú se consulta sin esperas perceptibles en horario de receso (móvil).

---

## Sprint 3 — Pedido anticipado y pago

**Feature**: `specs/004-advance-orders-payment/`

**Objetivo**: el alumno/docente completa el pedido anticipado con pago; nacen
los estados de pedido.

**Entra**:
- Migraciones: `pedidos`, `detalle_pedidos`, `pagos`; estados `Pendiente` y
  `Pagado`.
- Backend: creación de pedido anticipado (validación de 10 minutos, platillos
  disponibles, total), integración de pago externo (sin datos de tarjeta),
  detalle del pedido creado.
- Frontend clientes: carrito/confirmación, flujo de pago, confirmación con
  folio y estado del pedido.

**No entra**: listado completo de "mis pedidos" con seguimiento en vivo (sprint
5), mostrador, cocina.

**Criterios de aceptación**:
- No se admite un pedido con menos de 10 minutos de anticipación (mensaje claro).
- Un pedido sin pago confirmado no pasa a `Pagado`.
- El pedido registrado se envía a cocina en estado `Pagado`.

**Estado**: ✅ Implementado (2026-10-12) — 29/29 tareas, 109 tests backend en
verde, typecheck backend + build/lint frontend OK, quickstart verificado a
nivel API (V1–V7: cotización, flujo completo con folio `PED-…` y pago
`Pagado`, ventana de 10 min con rechazo 409, pago no confirmado se queda
`Pendiente`, platillo no disponible 409, cancelaciones, permisos 401/403/404
y validaciones 400). Demo integrada en la demostración funcional final (acta v1.0.1).

---

## Sprint 4 — Mostrador (cajero) y cocina

**Feature**: `specs/005-counter-kitchen/`

> **Base de diseño aplicada antes de iniciar** (2026-10-13): la feature
> transversal `specs/007-ui-foundation/` unificó tokens y componentes shadcn/ui
> en todo el frontend; las pantallas nuevas de este sprint deben usar
> `frontend/src/components/ui/` y `StatusBadge` (ver sección arriba).

**Objetivo**: operación interna: captura de mostrador y pantalla de cocina con
todos los estados operativos.

**Entra**:
- Migraciones: extensión de estados (`En preparación`, `Listo`, `Entregado`,
  `Cancelado`) y flujo de transiciones.
- Backend: pedidos de mostrador (captura + cobro), transiciones de estado con
  validación del flujo, lista de pedidos para cocina.
- Frontend cajero (`/caja`): captura rápida de pedidos presenciales y cobro.
- Frontend cocina (`/cocina`): KDS con pedidos entrantes (anticipados y de
  mostrador), orden de preparación, botones "Iniciar preparación" y "Marcar
  listo", actualización sin recarga manual.

**No entra**: notificaciones a clientes, listado "mis pedidos".

**Criterios de aceptación**:
- Cajero y pedidos anticipados operan a la vez sin interferirse.
- Cocina ve ambos orígenes en una sola pantalla, ordenados por llegada.
- Transiciones inválidas (saltos de estado, cambiar Entregado/Cancelado) se
  rechazan.

**Estado**: ✅ Implementado (2026-10-13) — 30/30 tareas, 144 tests backend en
verde, typecheck + build backend OK, lint + build frontend OK, quickstart
verificado a nivel API (V1–V7: captura/cobro de mostrador con folio `MOS-…` y
pago `efectivo`, deshacer → `Cancelado` y `409` al repetir, cola FIFO con
anticipados + mostrador y alumno pendiente ausente, `start`/`ready` con `409`
en transiciones inválidas, permisos `403` cruzados incluyendo alumno).
CTA ≥ 44 px verificados en `/caja` y `/cocina`. Demo integrada en la demostración funcional final (acta v1.0.1).

---

## Sprint 5 — Seguimiento, notificaciones y pulido

**Feature**: `specs/006-order-tracking-notifications/`

**Objetivo**: el cliente ve el recorrido completo de su pedido y recibe el aviso
de listo; cierre del MVP con pruebas y demo final.

**Entra**:
- Frontend clientes (`/mis-pedidos`): lista de pedidos con estado y detalle.
- Notificación de pedido listo (módulo separado de la lógica de pedidos; en-app
  como mínimo, servicio externo si está disponible).
- Pulido de UI según DESIGN.md, pruebas críticas pendientes (pagos, estados,
  permisos), preparación de la demo final ante la patrocinadora.

**No entra**: funcionalidades fuera del alcance del MVP (reseñas, inventario,
puntos de lealtad).

**Criterios de aceptación**:
- El 100 % de los pedidos que llegan a `Listo` genera el aviso al usuario.
- Flujo completo demostrable: menú → selección → pedido → pago → cocina →
  preparación → listo → notificación → recogida.
- Pruebas de estados, pagos y permisos en verde (Vitest).

**Estado**: ✅ Implementado (2026-10-14) — 28/28 tareas, 178 tests backend en
verde, typecheck + build backend OK, lint + build frontend OK; quickstarts
002-006 corridos de punta a punta y registrados en
`docs/verificacion-final.md` (42/42 checks de API para 002-005 y V1-V7 del
006: seguimiento en `/mis-pedidos`, notificación sandbox al llegar a `Listo`
con fila enviada y log, reporte admin consistente vs SQL, cancelaciones
`409` en estados protegidos, permisos `401`/`403`/`404`/`400`; registro con
validación de dominio institucional — fix `36c8903`). CTA ≥ 44 px
verificados. Demo integrada en la demostración funcional final (acta v1.0.1).

---

## Sprint 7 — Escritorio offline-first para la cafetería

**Feature**: `specs/009-escritorio-tauri-offline/`
**Diseño**: `docs/superpowers/specs/2026-11-23-escritorio-tauri-offline-first-design.md`
**Estado**: ✅ **Completado (cierre v1.0.1, 2026-11-30)** — T001–T050. Despliegue
real (T045) en **Railway** con PostgreSQL administrado (decisión final en lugar
de Render/Supabase), migraciones `001`–`005` aplicadas por `predeploy.sh`,
instalador MSI con icono propio y build de release sin consola.

Objetivo: mostrador operativo sin internet, cocina en vivo por la red local y
sincronización sin duplicados, con API en Railway y base PostgreSQL administrada.

**Entra**: app Tauri para todo el personal, cola SQLite compartida, WebSocket
local, clave de idempotencia, aviso de reconexión, conflicto de menú y despliegue.
**No entra**: nuevas funciones de producto fuera de `docs/reglas.md` §27, app
para clientes, Supabase Auth/Realtime.

Criterios: `specs/009-escritorio-tauri-offline/spec.md` (SC-001 a SC-006).

**Verificación**: 257 pruebas backend, 64 pruebas Rust, `cargo check
--all-targets` y lint/build de backend, frontend y desktop en verde. API en
producción con `/api/health`, login, menú y `/privacidad` en `200`. Instalador
`desktop/installer/CafeteriaITSH_1.0.0_x64.msi` (SHA-256 `18A60E0D…48B708832`).
Detalle en `docs/verificacion-final.md` ("Cierre v1.0.1") y en el acta
`docs/acta-cierre-demo.pdf`. Las plantillas de `backend/.env.example` no
contienen secretos (T046) y el token del WS local se exige largo y sin espacios
(T047).

**Cierre**: los cuatro escenarios de integración del quickstart que dependen de
LAN/WebView2 y la firma de la patrocinadora quedan registrados en
`docs/expediente-entrega.md` como últimos pasos manuales y como siguiente
entrega; no bloquean el cierre del MVP. El alcance del sprint se considera
entregado con la v1.0.1.

---

## Reglas de trazabilidad

- Cada spec de sprint referencia las user stories y FRs de la spec maestra 001;
  no se agregan funcionalidades nuevas sin actualizar primero la spec maestra y
  `docs/reglas.md` (§27 Alcance).
- Un sprint no arranca hasta que el anterior tenga su demo aprobada.
- Los sprints son la unidad de planificación; la constitución
  (`.specify/memory/constitution.md`) gana en cualquier conflicto.
