# Quickstart: validación del escritorio offline-first

## Prerrequisitos

- Node.js LTS, Rust y WebView2 (Windows).
- `backend/.env` copiado de `.env.example` con `DATABASE_URL` apuntando a
  Supabase y el resto de variables configuradas.
- API desplegada en Render y migraciones aplicadas en Supabase.
- Una máquina anfitriona con la app de escritorio instalada y dos o tres clientes
  conectados a la misma red local.

## Configuración del equipo con el MSI instalado

Un MSI abierto desde el menú de Windows **no hereda** las variables de entorno
de la terminal. La app lee su configuración de un archivo JSON que crea en el
primer arranque, dentro de `app_data_dir` (en Windows,
`%APPDATA%\com.cafeteriaitsh.escritorio\config.json`). Si el archivo no existe,
se siembra con `API_URL`, `WS_TOKEN`, `WS_PUERTO` y `WS_HOST` del proceso: esto
sólo cubre el desarrollo desde terminal.

Edítalo con valores reales del entorno (nunca con credenciales en el repo):

```json
{
  "apiUrl": "<URL_DE_LA_API_EN_RENDER>",
  "wsToken": "<SECRETO_COMPARTIDO_LARGO_SIN_ESPACIOS>",
  "wsPuerto": 3030,
  "wsHost": "192.168.1.50"
}
```

- `apiUrl` es obligatoria: sin ella la app muestra un aviso de setup con la ruta
  del archivo y no intenta cobrar ni sincronizar.
- `wsToken` habilita el KDS en vivo; si falta, la cocina sigue con el sondeo de
  respaldo de 4 s y el aviso lo explica. Debe tener al menos 16 caracteres
  ASCII sin espacios.
- `wsHost` es opcional. Fija la IP privada de enlace cuando la detección
  automática elige una interfaz inalcanzable (por ejemplo `vEthernet (WSL)`).
  Si se omiten, se elige la menor IP privada de un adaptador físico.
- El comando Tauri `estado_configuracion` expone `listo`, `faltan`, `ruta` y
  `apiUrl`, pero **nunca** devuelve `wsToken`.

**El KDS en vivo exige Tauri en cada pantalla.** La URL y el token del
WebSocket local se entregan únicamente mediante el comando Tauri
`configuracion_websocket`; un navegador corriendo en otra PC no puede obtenerlos
y, por tanto, no recibe eventos en vivo (usa el sondeo de respaldo). No hay
aprovisionamiento seguro de esas credenciales para navegadores: si se necesita,
debe diseñarse con autenticación por pantalla antes de habilitarse.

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
