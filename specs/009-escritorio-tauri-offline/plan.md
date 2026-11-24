# Implementation Plan: Escritorio offline-first para la cafetería

**Branch**: `009-escritorio-tauri-offline` | **Date**: 2026-11-23 | **Spec**: [spec.md](./spec.md)

**Input**: `specs/009-escritorio-tauri-offline/spec.md` y
`docs/superpowers/specs/2026-11-23-escritorio-tauri-offline-first-design.md`

## Summary

Extender el MVP con una app de Windows para todo el personal de la cafetería que
siga operando sin internet. Una única cola SQLite compartida en la máquina
anfitriona guarda pedidos y cambios; un servidor WebSocket local difunde cada
cambio a dos o tres clientes; al volver la conexión, la cola se sincroniza con
la API en Render contra la base de Supabase, usando claves de idempotencia para
no duplicar. La web de clientes y la web de la cafetería siguen consumiendo la
misma API REST.

## Technical Context

**Language/Version**: TypeScript estricto (Node.js LTS), Rust para el lado
nativo de Tauri 2.

**Primary Dependencies**: React 19 + Vite + Tailwind v4 + shadcn/ui (ya en
`frontend/`), Express 5 + Zod + Vitest (ya en `backend/`), Tauri 2,
`tauri-plugin-sql` con SQLite, Rust con Tokio/Axum para el servidor WebSocket
local.

**Storage**: Supabase (PostgreSQL administrado) en la nube; un único archivo
SQLite embebido en la máquina de la cafetería para la cola y las copias locales.

**Testing**: Vitest en backend; `cargo test` para la lógica Rust de la cola y
el WebSocket; `npm run lint` + `npm run build` en frontend.

**Target Platform**: Windows con WebView2 (escritorio); navegador web para las
dos aplicaciones web.

**Project Type**: desktop-app + web-service.

**Performance Goals**: un pedido aparece en cocina en menos de 5 segundos
dentro de la LAN; la sincronización no bloquea la captura de nuevos pedidos.

**Constraints**: sin instalación de servidor de base de datos en la cafetería;
roles y money en centavos del MVP; transiciones validadas contra
`transicion_estado`; una sola máquina anfitriona y cola compartida; sesión de
todo el día; presupuesto académico y personal con capacitación limitada.

**Scale/Scope**: dos o tres clientes WS; un turno de receso; una cola local;
tres áreas del personal (administración, caja, cocina) y dos webs.

## Constitution Check

*GATE: debe pasar antes de la fase 0 y reevaluarse tras la fase 1.*

| Principio | Evaluación |
|---|---|
| I. Alcance estricto del MVP | La feature amplía la infraestructura, no agrega funciones de producto fuera de §27. Requiere aprobación documentada: el diseño `2026-11-23-escritorio-tauri-offline-first-design.md` la registra. |
| II. Seguridad de la información | JWT + bcrypt se conservan; el puerto WS es solo LAN con token; no se almacenan datos de tarjeta; secretos en variables de entorno. |
| III. Simplicidad y mantenibilidad | Se reutilizan las pantallas React existentes; Tauri evita un servidor local instalado. Se agrega Rust como consecuencia inevitable de Tauri. |
| IV. Rapidez operativa en receso | La cola local y el WS eliminan la dependencia del internet para capturar y ver pedidos. |
| V. Calidad verificable | Pruebas obligatorias para cola, idempotencia, reconciliación y concurrencia de clientes. |

**Resultado**: pasa con la justificación de alcance registrada en el diseño.

## Project Structure

### Documentation (this feature)

```text
specs/009-escritorio-tauri-offline/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/
│   └── api-y-websocket.md
├── quickstart.md
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
backend/
├── migrations/00N_clave_idempotencia_pedido.sql
├── src/validations/orderSchemas.ts        (ampliado)
├── src/services/orderService.ts           (ampliado)
├── src/services/idempotencyService.ts     (nuevo)
└── src/**/*.test.ts                       (nuevas pruebas)

frontend/
├── src/lib/api.ts                         (cabecera de idempotencia)
└── src/pages/{admin,caja,cocina}/         (indicadores de cola y conexión)

desktop/
├── src-tauri/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs
│   │   ├── queue.rs
│   │   ├── sync.rs
│   │   └── websocket.rs
│   └── tests/
└── package.json
```

**Structure Decision**: se mantiene el monorepo sin `package.json` raíz; se agrega
`desktop/` como tercer proyecto independiente con su propio `package.json`,
siguiendo el patrón de `backend/` y `frontend/`.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Tercer proyecto (`desktop/`) y toolchain de Rust | Requerido por Tauri, plataforma elegida para Windows | Electron evita Rust pero la persona dueña del producto eligió Tauri |
| Ampliación del contrato de la API con clave de idempotencia | Garantiza "sin duplicados" al volcar la cola | Reconciliar por folio en el cliente es frágil y no escala a reintentos |
| Servidor WebSocket local en la app anfitriona | La cocina debe ver pedidos al instante sin internet | El sondeo HTTP da saltos de segundos y Realtime de Supabase necesita internet |
