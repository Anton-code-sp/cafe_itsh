# Contratos: API REST y WebSocket local

> Estado: contrato **ajustado a la implementación real** tras la revisión final
> de la rama `spec/009-escritorio-tauri-offline`. Los puntos que el diseño
> aspiraba a tener pero que no están implementados se marcan explícitamente
> como **aspiracionales**; no se afirman capacidades inexistentes.

## API REST (Render)

### Clave de idempotencia

La cabecera `X-Idempotency-Key` (UUID generado en el cliente) se valida y
persiste **sólo en la creación de pedidos**:

- `POST /api/counter/orders`
- `POST /api/orders`

Si la clave ya existe, la API devuelve el pedido original con `200` en vez de
crear otro. El mismo UUID se reutiliza en todos los reintentos de la cola.

**Corrección**: los cambios de estado (`/start`, `/ready`, `/deliver`,
`/cancel`) y los PATCH de menú **no registran ni validan** la cabecera. El
núcleo la envía de todos modos de forma inofensiva, pero no ofrece idempotencia
en esos endpoints: un reenvío del cambio de estado aplicaría una segunda
transición y recibiría `409`. Por eso en línea el cambio sólo se difunde por
WebSocket y sólo se encola cuando existía fallo de red.

### `POST /api/counter/orders`

- **Rol**: `cajero`.
- **Cuerpo**: `{ clienteNombre?: string, items: [{ menuDiaId, cantidad }], montoRecibido: string | number }`.
- **Respuesta**: `201` con `{ order, pago }`; `200` si la clave ya existe.
- **Error habitual de la cola**: `400` si `montoRecibido` es menor que el total.

#### Traducción del payload offline (Critical 2)

`cola.ts` guarda centavos y `clienteNombre: null`; `sync.rs` convierte ese
payload al contrato anterior antes de enviarlo:

- `montoRecibidoCentavos` → `montoRecibido` como cadena decimal (`10000` → `"100.00"`).
- `items` → sólo `{ menuDiaId, cantidad }` (se descartan `nombre` y
  `precioCentavos` de la caché).
- `clienteNombre: null` → se omite la propiedad.

**Decisión sobre el precio**: el pedido offline **no congela el total en el
backend**. `orderService.ts` recalcula siempre con los precios vigentes. Si el
precio subió desde el cobro, la API responde `400` y el núcleo lo clasifica como
`desacuerdosPrecio`: el pedido vuelve a `en_cola` y el banner explica al cajero
que debe revisar el monto recibido. No se sobrescribe la cobranza ya hecha ni
se inventa un total distinto. Esto evita modificar la lógica monetaria del
backend y hace visible el desacuerdo en vez de dejar un 400 silencioso.

### `POST /api/orders`

- **Rol**: `usuario` (cliente web).
- Misma regla de idempotencia en la creación.

### Cambios de estado (contrato real implementado)

- `POST /api/kitchen/orders/:id/start` (rol `cocinero`)
- `POST /api/kitchen/orders/:id/ready` (rol `cocinero`)
- `POST /api/counter/orders/:id/deliver` (rol `cajero`)
- `POST /api/counter/orders/:id/cancel` (rol `cajero`)

**Corrección**: ninguno admite la cabecera de idempotencia ni devuelve un
folio propio en el cuerpo; devuelven `{ order: { id, estado } }`. Las
transiciones inválidas responden `409` según la tabla `transicion_estado`, pero
**no** se registran claves. Los reintentos de la cola usan la ruta real
(`/api/kitchen/orders/:id/start`, etc.) y un cuerpo `{}`.

> Nota de operación: la sincronización usa un único JWT de sesión. Un cambio
> encolado desde cocina requiere que ese turno tenga rol `cocinero`; el role
> exacto por operación queda como mejora pendiente (ver reporte).

### Menú (Important 7)

Los cambios encolados se envían a los endpoints **que sí existen** en
`backend/src/app.ts`:

- `PATCH /api/admin/menu-day/:id` con `{ precio?, disponible?, especial? }`
  (recurso `"menu-day"`).
- `PATCH /api/dishes/:id` con `{ activo?, ... }` (recurso `"dish"`).

Ya no se envía nada a `/api/admin/menu`, que no existe. Los productores viven
en `MenuDayPage.tsx` y `DishesPage.tsx`: si la petición falla por red, la
edición entra a la cola con `platilloId`, `nombre`, `recurso` y `cambios`.

**Aspiracional — 409 con valor remoto**: los endpoints actuales no tienen
control optimista de concurrencia, así que responden `{"error": "..."}` sin el
valor remoto. `detectar_conflicto_menu` ya lee `valorRemoto`, `valor_remoto` o
`remoteValue` si el backend los añade en el futuro; mientras tanto el diálogo
muestra la razón del servidor y deja claro que no se sobrescribió nada.

## WebSocket local (solo red de la cafetería)

- **Dirección**: puerto configurable, enlazado a una IP privada de un adaptador
  físico; nunca `0.0.0.0`. `WS_HOST` permite fijar la IP. Adaptadores
  `vEthernet (WSL)`, Hyper-V, Docker, VPN, etc. se descartan. La dirección
  efectiva se expone en `estado_websocket`.
- **Autenticación**: token local compartido (`wsToken` en config.json),
  distinto del JWT de la API; viaja como subprotocolo, nunca en la URL.
- **Eventos emitidos por el anfitrión**:
  - `pedido.creado` — folio, origen, estado y hora de registro.
  - `pedido.actualizado` — folio y nuevo estado (el KDS aplica
    `payload.estado` a la tarjeta por folio/id).
  - `cola.sincronizada` — resumen con `enviadas`, `duplicados`, `conflictos`,
    `fallidas` y `desacuerdosPrecio`.
  - `conexion.cambiada` — `en_linea` o `sin_conexion`.
  - `cola.reanudada` — señal al cliente de que perdió eventos por un `Lagged`.
- **Eventos enviados por los clientes — aspiracional**: el servidor descarta
  hoy los mensajes entrantes (sólo detecta el cierre). No hay confirmaciones de
  recepción ni cambios de estado enviados por el cliente WebSocket; ésos se
  hacen con `fetch` a la API y, sin red, se encolan.
- **Reconexión — implementación real**: el cliente reintenta con retroceso
  exponencial. Al reconectar (o al recibir `cola.reanudada`) vuelve a leer el
  estado completo: el KDS con `refresh()` (API + cola local vía Tauri) y el
  banner con `hayPendientes()`/`sincronizarAhora()`. El servidor **no** envía
  un snapshot propio.

## Configuración y CSP

- El bundle permite `connect-src ... https: ws: wss:`; la URL de Render se
  resuelve en tiempo de ejecución desde `config.json` en `app_data_dir`
  (ver `quickstart.md`). No se escribe ninguna credencial en el repositorio.
- La URL y el token del WS se entregan sólo mediante el comando Tauri
  `configuracion_websocket`; por eso el KDS en vivo exige Tauri en cada
  pantalla. Un navegador en otra PC no puede aprovisionarlos de forma segura y
  queda en el sondeo de respaldo.

## Errores

Los errores de red, conflicto o validación se devuelven con códigos HTTP
apropiados y mensajes claros en español, sin stack traces ni información
interna del servidor. El desacuerdo de precio y la falta de configuración son
casos discriminados de cara al usuario.
