# Tasks: Escritorio offline-first para la cafetería

**Input**: Design documents from `/specs/009-escritorio-tauri-offline/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: incluidas porque FR-013 y la constitución (principio V) las exigen.

**Organization**: agrupadas por user story para permitir implementación y prueba
independientes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: se puede ejecutar en paralelo (archivos distintos, sin dependencias).
- **[Story]**: user story a la que pertenece (US1–US4).

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: estructura del tercer proyecto y dependencias base.

- [x] T001 Crear `desktop/package.json` y `desktop/tsconfig.json` con Vite + React + Tauri 2
- [x] T002 Crear `desktop/src-tauri/Cargo.toml` con tauri, tauri-plugin-sql (SQLite), tokio, axum y serde
- [x] T003 [P] Crear `desktop/src-tauri/tauri.conf.json` con el protocolo local y la ventana de Windows
- [x] T004 [P] Documentar prerrequisitos (Rust, WebView2, Node LTS) en `docs/ejecutar-migraciones.md`
- [x] T005 [P] Agregar `.superpowers/` a `.gitignore`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: contrato de idempotencia, cola local, WebSocket y sincronización; bloquea todas las historias.

**⚠️ CRITICAL**: ninguna user story empieza antes de terminar esta fase.

- [x] T006 Crear migración `backend/migrations/00N_clave_idempotencia_pedido.sql` con columna única
- [x] T007 [P] Ampliar `backend/src/validations/orderSchemas.ts` con la cabecera de idempotencia
- [x] T008 [P] Crear `backend/src/services/idempotencyService.ts` con búsqueda y registro de claves
- [x] T009 Ampliar `backend/src/services/orderService.ts` para devolver el pedido existente si la clave ya está registrada
- [x] T010 Crear prueba `backend/src/services/idempotencyService.test.ts` de reintento sin duplicado
- [x] T011 Crear prueba `backend/src/services/orderService.idempotency.test.ts` de folio repetido
- [x] T012 [P] Crear `desktop/src-tauri/src/queue.rs` con el esquema SQLite de `ColaLocal` (data-model.md)
- [x] T013 [P] Crear `desktop/src-tauri/src/websocket.rs` con servidor axum solo LAN y token local
- [x] T014 [P] Crear `desktop/src-tauri/src/sync.rs` con envío de la cola a la API de Render
- [x] T015 Crear `desktop/src-tauri/src/main.rs` conectando queue, websocket y sync, con el token de 8 h → todo el día en la sesión local

**Checkpoint**: contrato y cola listos; ya se puede empezar cualquier historia.

---

## Phase 3: User Story 1 - Mostrar sin internet (Priority: P1) 🎯 MVP

**Goal**: el cajero captura y cobra pedidos de mostrador sin conexión.

**Independent Test**: desconectar internet, capturar y cobrar un pedido, verificar folio y estado en cola.

### Tests for User Story 1

- [x] T016 [P] [US1] Crear `desktop/src-tauri/tests/queue_offline.test.rs` de guardado y lectura sin red
- [x] T017 [P] [US1] Crear `backend/src/routes/counterRoutes.idempotency.test.ts` de `X-Idempotency-Key` inválida y duplicada

### Implementation for User Story 1

- [x] T018 [US1] Implementar `desktop/src/lib/cola.ts` para encolar pedido y cobro con UUID y folio local
- [x] T019 [US1] Ampliar `frontend/src/pages/caja/` con indicador "en cola" y folio local (T018)
- [x] T020 [US1] Crear `desktop/src/lib/menuCache.ts` con instantánea local de platillos, precios y disponibilidad
- [x] T021 [US1] Ampliar `frontend/src/lib/api.ts` con la cabecera `X-Idempotency-Key` en creación de pedidos
- [x] T022 [US1] Verificar que los botones de caja mantienen áreas táctiles ≥ 44 px en `frontend/src/pages/caja/`

**Checkpoint**: US1 funciona de forma independiente.

---

## Phase 4: User Story 2 - Cocina en vivo en la LAN (Priority: P1)

**Goal**: la cocina ve los pedidos del mostrador al instante sin internet.

**Independent Test**: capturar un pedido con internet caído y verlo en cocina sin recargar en < 5 s.

### Tests for User Story 2

- [x] T023 [P] [US2] Crear `desktop/src-tauri/tests/websocket_events.test.rs` de `pedido.creado` y `pedido.actualizado`
- [x] T024 [P] [US2] Crear `desktop/src-tauri/tests/concurrent_clients.test.rs` con dos y tres clientes

### Implementation for User Story 2

- [x] T025 [US2] Emitir `pedido.creado` desde `desktop/src-tauri/src/queue.rs` al guardar un pedido
- [x] T026 [US2] Suscribir `frontend/src/pages/cocina/` a los eventos WebSocket y actualizar la cola sin recarga
- [x] T027 [US2] Replicar cambios de estado de cocina a la cola compartida en `desktop/src/lib/cola.ts`
- [x] T028 [US2] Emitir `pedido.actualizado` desde `desktop/src-tauri/src/websocket.rs` a todos los clientes
- [x] T029 [US2] Mostrar anticipados en caché con etiqueta "sin actualizar" en `frontend/src/pages/cocina/`
- [x] T030 [US2] Verificar que el KDS conserva el sondeo actual como respaldo cuando el WS no está disponible

**Checkpoint**: US1 y US2 funcionan de forma independiente.

---

## Phase 5: User Story 3 - Reconexión sin duplicados (Priority: P1)

**Goal**: avisar de la reconexión, marcar datos sincronizados y no duplicar pedidos.

**Independent Test**: llenar la cola sin internet, reconectar y verificar aviso, estado y ausencia de duplicados.

### Tests for User Story 3

- [x] T031 [P] [US3] Crear `backend/src/services/syncService.test.ts` de reintento interrumpido sin duplicado
  — sustituido por `desktop/src-tauri/tests/sync_retry.test.rs` y
  `backend/src/services/orderService.idempotency.test.ts`; el archivo TS citado
  no existe en el estado final.
- [x] T032 [P] [US3] Crear `desktop/src-tauri/tests/sync_retry.test.rs` de fallo y reanudación de envío

### Implementation for User Story 3

- [x] T033 [US3] Implementar `desktop/src-tauri/src/sync.rs` con retroceso exponencial y estados `en_cola/enviando/sincronizado`
- [x] T034 [US3] Emitir `cola.sincronizada` y `conexion.cambiada` desde `desktop/src-tauri/src/websocket.rs`
- [x] T035 [US3] Crear `frontend/src/components/SyncStatusBanner.tsx` con aviso de reconexión y datos sincronizados
- [x] T036 [US3] Integrar el banner en `frontend/src/pages/caja/` y `frontend/src/pages/cocina/`
- [x] T037 [US3] Implementar detección de conflicto de menú y estado `conflicto` en `desktop/src-tauri/src/sync.rs`
- [x] T038 [US3] Crear `frontend/src/components/ConflictDialog.tsx` para avisar sin sobrescribir cambios ajenos

**Checkpoint**: US1, US2 y US3 funcionan de forma independiente.

---

## Phase 6: User Story 4 - Misma cuenta en web y escritorio (Priority: P2)

**Goal**: el personal usa sus mismos roles en ambas superficies, los clientes solo web.

**Independent Test**: iniciar sesión con cada rol en escritorio y web, comprobar rutas permitidas y denegadas.

### Tests for User Story 4

- [x] T039 [P] [US4] Crear `desktop/src-tauri/tests/session.test.rs` de sesión vigente todo el turno
- [x] T040 [P] [US4] Crear `backend/src/middlewares/requireRole.test.ts` adicional para el cliente de escritorio

### Implementation for User Story 4

- [x] T041 [US4] Adaptar `frontend/src/lib/api.ts` para usar la misma sesión JWT en web y escritorio
- [x] T042 [US4] Ajustar `frontend/src/App.tsx` para que las rutas `/admin`, `/caja` y `/cocina` funcionen en Tauri
- [x] T043 [US4] Mostrar mensaje claro sin errores internos en acciones que requieran conexión en `frontend/src/lib/api.ts`
- [x] T044 [US4] Verificar que el rol `usuario` no tiene acceso al escritorio en `backend/src/middlewares/requireRole.ts`

**Checkpoint**: las cuatro historias son independientes y funcionales.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: despliegue, seguridad, documentación y cierre del sprint.

- [ ] T045 [P] Configurar `DATABASE_URL` de Supabase y desplegar la API en Render
  — **Pendiente**: fuera de alcance por decisión del controlador del sprint. No
  se configuraron los entornos reales de Supabase/Render ni se desplegó; el
  repositorio sólo contiene plantillas sin secretos. Los cuatro escenarios de
  integración de `quickstart.md` siguen marcados como pendientes de despliegue.
- [x] T046 [P] Ajustar `backend/src/config/env.ts` para la nueva URL sin exponer secretos
- [x] T047 [P] Endurecer el WebSocket local: enlace solo a LAN y validación del token en `desktop/src-tauri/src/websocket.rs`
- [x] T048 Ejecutar `quickstart.md` de punta a punta y registrar resultados en `docs/verificacion-final.md`
- [x] T049 Actualizar `docs/sprints.md` con el estado de este sprint
- [x] T050 Actualizar `docs/reglas.md` §27 sólo si la aprobación de alcance lo exige
  — no se requirió; `docs/reglas.md` se deja intacto por restricción de la
  revisión final.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias.
- **Foundational (Phase 2)**: depende de Setup; bloquea todas las historias.
- **User Stories (Phase 3–6)**: dependen de Foundational; pueden ir en paralelo
  si hay equipo, o en orden P1 → P2.
- **Polish (Phase 7)**: depende de las historias que se entreguen.

### Parallel Opportunities

- T003, T004 y T005 pueden ejecutarse en paralelo.
- T007, T008, T012, T013 y T014 pueden ejecutarse en paralelo.
- Las pruebas de cada historia se escriben antes que su implementación.

## Implementation Strategy

### MVP First (US1 + US2)

1. Completar Setup y Foundational.
2. Implementar US1 y validar el mostrador sin internet.
3. Implementar US2 y validar la cocina en vivo.
4. Detenerse a validar antes de seguir con US3 y US4.

### Incremental Delivery

1. Fundamento listo → US1 → demo de mostrador offline.
2. US2 → demo de cocina en vivo.
3. US3 → demo de reconexión sin duplicados.
4. US4 → demo de roles en web y escritorio.

## Notes

- Agrupar commits pequeños con mensajes convencionales en español y scope
  `sprint-7`, con los IDs de tarea, por ejemplo
  `feat(sprint-7): cola local de pedidos (T012-T018)`.
- No crear un `package.json` en la raíz del repositorio.
- Mantener el dinero en centavos y los estados validados contra
  `transicion_estado`.
