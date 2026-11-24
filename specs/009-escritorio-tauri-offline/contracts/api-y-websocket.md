# Contratos: API REST y WebSocket local

## API REST (Render)

### Clave de idempotencia

Toda creación de pedido acepta la cabecera `X-Idempotency-Key` con un UUID
generado en el cliente. La API la valida y la persiste como columna única en el
pedido. Si llega una clave ya registrada, devuelve el pedido existente con el
mismo folio y el código `200` en vez de crear otro.

### `POST /api/counter/orders`

- **Rol**: `cajero`.
- **Cuerpo**: el existente (`clienteNombre`, `items`, `montoRecibido`…), sin
  datos de tarjeta.
- **Cabecera**: `X-Idempotency-Key` obligatoria para operaciones que vienen de
  la cola local.
- **Respuesta**: `201` con `{ id, numero, estado, total }`; `200` si la clave ya
  existe (pedido duplicado reintentado); `400` si la cabecera es inválida.

### `POST /api/orders`

- **Rol**: `usuario` (cliente web).
- Igual regla de idempotencia cuando la operación se origina en la cola local.

### Cambios de estado

Se conservan los contratos actuales:

- `POST /api/kitchen/orders/:id/start`
- `POST /api/kitchen/orders/:id/ready`
- `POST /api/counter/orders/:id/deliver`
- `POST /api/counter/orders/:id/cancel`

Cada una admite la cabecera de idempotencia y rechaza transiciones inválidas
con `409`, sin cambiar la tabla `transicion_estado`.

### Menú

Los cambios de menú y precios encolados se envían a los endpoints existentes del
administrador con la cabecera de idempotencia. Si el recurso cambió desde que se
hizo la copia local, la API responde `409` con el valor remoto para que la app
muestra el conflicto.

## WebSocket local (solo red de la cafetería)

- **Dirección**: puerto configurable del dispositivo anfitrión, enlazado a la
  interfaz de red local, nunca a todas las interfaces públicas.
- **Autenticación**: token local compartido, distinto del JWT de la API.
- **Eventos emitidos por el anfitrión**:
  - `pedido.creado` — folio, origen, estado y hora de registro.
  - `pedido.actualizado` — folio y nuevo estado.
  - `cola.sincronizada` — cantidad de operaciones enviadas y hora.
  - `conexion.cambiada` — `en_linea` o `sin_conexion`.
- **Eventos enviados por los clientes**: confirmación de recepción y cambios de
  estado hechos en esa pantalla, con la misma clave de idempotencia.
- **Reconexión**: el cliente reintenta con retroceso exponencial; al volver,
  recibe el estado completo de la cola compartida.

## Errores

Los errores de red, conflicto o validación se devuelven con códigos HTTP
apropiados y mensajes claros en español, sin stack traces ni información
interna del servidor.
