# Modelo de datos: Escritorio offline-first para la cafetería

## ColaLocal (SQLite, máquina anfitriona)

Representa una operación pendiente de enviar a la API.

| Campo | Tipo | Regla |
|---|---|---|
| `id` | TEXT (UUID) | Primario, generado en el cliente. |
| `claveIdempotencia` | TEXT | Única por operación; se envía a la API. |
| `tipo` | TEXT | `pedido_mostrador`, `cambio_estado`, `cambio_menu`. |
| `payload` | TEXT (JSON) | Datos de la operación en centavos y con folio local. |
| `estado` | TEXT | `en_cola`, `enviando`, `sincronizado`, `conflicto`. |
| `intentos` | INTEGER | Número de reintentos; aumenta ante fallo de red. |
| `creadoEn` | TEXT (ISO) | Momento de captura local. |
| `sincronizadoEn` | TEXT (ISO) | Nulo hasta que la API confirma. |

**Transiciones**: `en_cola → enviando → sincronizado`; ante fallo,
`enviando → en_cola`; ante respuesta de conflicto, `enviando → conflicto`.

## Pedido (entidad existente ampliada)

| Campo | Tipo | Regla |
|---|---|---|
| `claveIdempotencia` | TEXT | Nueva columna, única en la tabla de pedidos. |
| `numero` | TEXT | Folio existente `PED-…` / `MOS-…`, generado localmente cuando corresponda. |
| `origen` | TEXT | `anticipado` o `mostrador`. |
| `estado` | TEXT | Uno de los seis estados existentes, validado contra `transicion_estado`. |

## CopiaLocalMenu

Instantánea de platillos, precios y disponibilidad usada sin conexión.

| Campo | Tipo | Regla |
|---|---|---|
| `platilloId` | INTEGER | Identificador del platillo. |
| `precioCentavos` | INTEGER | Precio entero en centavos. |
| `disponible` | BOOLEAN | Copia de la disponibilidad. |
| `actualizadoEn` | TEXT (ISO) | Para mostrar "sin actualizar" si es antigua. |

## CambioEnConflicto

| Campo | Tipo | Regla |
|---|---|---|
| `colaId` | TEXT | Operación local en conflicto. |
| `entidad` | TEXT | `menu`, `precio`, `disponibilidad`. |
| `valorLocal` / `valorRemoto` | TEXT (JSON) | Para mostrar la diferencia al usuario. |

## EventoWebSocket

| Campo | Tipo | Regla |
|---|---|---|
| `tipo` | TEXT | `pedido.creado`, `pedido.actualizado`, `cola.sincronizada`, `conexion.cambiada`. |
| `pedidoId` | TEXT | Opcional; folio del pedido afectado. |
| `payload` | TEXT (JSON) | Estado visible que deben reflejar los clientes. |

## SesionLocal

| Campo | Tipo | Regla |
|---|---|---|
| `token` | TEXT | JWT vigente durante todo el día. |
| `rol` | TEXT | `administrador`, `cajero` o `cocinero`. |
| `expiraEn` | TEXT (ISO) | Fin del turno; si vence sin internet se pide conexión. |
