# Quickstart: validación del escritorio offline-first

## Prerrequisitos

- Node.js LTS, Rust y WebView2 (Windows).
- `backend/.env` copiado de `.env.example` con `DATABASE_URL` apuntando a
  Supabase y el resto de variables configuradas.
- API desplegada en Render y migraciones aplicadas en Supabase.
- Una máquina anfitriona con la app de escritorio instalada y dos o tres clientes
  conectados a la misma red local.

## Comandos

```bash
# Backend
cd backend
npm test
npm run typecheck
npm run build

# Frontend
cd ../frontend
npm run lint
npm run build

# Escritorio
cd ../desktop
npm run tauri build
cargo test --manifest-path src-tauri/Cargo.toml
```

## Escenario 1 — Pedido de mostrador sin internet

1. Abrir la app de cocina y dos clientes más en la red local.
2. Desconectar el internet de la máquina anfitriona.
3. Capturar un pedido en `/caja` y cobrar en efectivo.
4. **Esperado**: aparece el folio `MOS-…` y el pedido se muestra en cocina en
   menos de 5 segundos, sin recargar.

## Escenario 2 — Reconexión y sincronización

1. Repetir el escenario 1 varias veces para llenar la cola.
2. Restaurar el internet.
3. **Esperado**: aviso de reconexión, operaciones marcadas como sincronizadas y
   los mismos pedidos en la API de Render, sin duplicados.

## Escenario 3 — Conflicto de menú

1. Cambiar el precio de un platillo desde la web con internet.
2. Sin internet, cambiar el mismo precio desde el escritorio.
3. Reconectar.
4. **Esperado**: aviso de conflicto y ninguna sobrescritura silenciosa.

## Escenario 4 — Reintento interrumpido

1. Enviar un pedido de la cola y cortar la conexión a mitad del envío.
2. Reconectar.
3. **Esperado**: el pedido reaparece con el mismo folio y se sincroniza una sola
   vez.

## Verificación final

- `npm test` backend en verde, incluidas las pruebas nuevas de cola,
  idempotencia y reconciliación.
- `cargo test` en verde para la lógica local.
- `npm run lint` y `npm run build` frontend en verde.
- Criterios SC-001 a SC-006 de `spec.md` comprobados.
