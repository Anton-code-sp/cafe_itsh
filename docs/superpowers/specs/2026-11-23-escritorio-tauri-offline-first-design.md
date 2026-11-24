# Diseño: app de escritorio Tauri offline-first para la cafetería

**Fecha**: 2026-11-23
**Estado**: propuesto — pendiente de revisión y conversión a spec/sprint

## Intención y por qué

El MVP web ya está construido y verificado, pero el mostrador de la cafetería
depende de que el internet del plantel funcione: cuando cae, las peticiones se
quedan en cola y nadie sabe si el pedido entró. Las reglas del proyecto ya
reconocen la conectividad limitada como restricción (`docs/reglas.md` §28).

La solución es una app de escritorio **exclusiva para el personal de la
cafetería** que permita seguir operando sin internet, con la cocina viendo los
pedidos al instante dentro de la red local. El backend completo se despliega en
Render y usa Supabase como base de datos; los clientes siguen en la web, y el
personal de la cafetería tiene acceso tanto web como de escritorio.

## Metas

1. App de Windows con **Tauri** para administrador, cajero y cocinero; los
   alumnos/docentes nunca usan escritorio, solo la web de clientes.
2. Backend completo en **Render**, con **Supabase** reemplazando a la base
   PostgreSQL administrada. La API es la fuente de verdad; la web de clientes y
   la web de la cafetería consumen esa misma API.
3. Operación desconectada: captura de pedidos de mostrador, cobro en efectivo,
   consulta del menú desde copia local, estados, entregas y cancelaciones.
4. La cocina ve los pedidos **al instante** aunque no haya internet, mediante
   WebSocket sobre la red local de la cafetería.
5. Sin instalación de un sistema de base de datos: una sola cola **compartida**
   en un archivo **SQLite embebido** en la máquina de la cafetería (decisión del
   diseñador).
6. Al volver el internet: notificación de reconexión, datos marcados como
   sincronizados y cola vaciada contra Render/Supabase.
7. Ningún pedido se pierde ni se duplica: identificadores únicos generados en
   el cliente y aviso explícito si hay conflicto al sincronizar.

## No metas

- App nativa o de escritorio para los clientes (alumnos/docentes).
- Migrar la autenticación a Supabase Auth: se conserva JWT + bcrypt propios.
- Instalar PostgreSQL, Supabase self-hosted o cualquier servidor de base de
  datos en las computadoras de la cafetería.
- Cobro con tarjeta en mostrador (fuera del MVP; el mostrador cobra en efectivo).
- Funciones nuevas de producto fuera del alcance cerrado en `docs/reglas.md` §27.
- Elección automática de máquina anfitriona o tolerancia a fallos entre máquinas.

## Anti-metas (lo que sería un fracaso aunque funcione)

- Perder un pedido capturado sin conexión.
- Registrar dos veces el mismo pedido o cobrarlo dos veces.
- Que la cocina no vea un pedido del mostrador durante un receso.
- Que el cajero no sepa si un pedido en cola ya quedó registrado.
- Que la solución exija capacitación o hardware que el plantel no tiene.

## Restricciones

- **Plataforma**: Windows con WebView2; toolchain de Rust para compilar Tauri.
- **Stack existente a reutilizar**: React 19 + Vite + Tailwind v4 + shadcn/ui;
  rutas y páginas de `/admin`, `/caja` y `/cocina`; tokens de `.stitch/DESIGN.md`
  en `frontend/src/index.css`; roles `administrador`, `cajero`, `cocinero`,
  `usuario`; dinero en centavos; transiciones validadas contra la tabla
  `transicion_estado` de la base.
- **Infraestructura**: Render para la API; Supabase para la base; red local de
  la cafetería; presupuesto académico y personal con capacitación limitada.
- **Topología**: una sola máquina y una pantalla en la cafetería; dos clientes
  WebSocket y posiblemente un tercero; una única cola compartida.
- **Alcance**: el MVP está cerrado; cualquier cambio de alcance necesita
  aprobación previa según la constitución (principio I).

## Decisiones ya tomadas

Decisiones del proyecto (dichas por la persona dueña del producto):

- Tauri, no Electron.
- Todo el personal de la cafetería usa el escritorio; solo los clientes quedan
  fuera.
- Backend completo en Render, con Supabase como base de datos.
- La cocina debe ver los pedidos al instante, incluso sin internet.
- No se instala un sistema de base de datos pesado en la cafetería.
- La pantalla se extiende por la red mediante un puerto del dispositivo; se
  sugirió WebSocket.
- Al reconectar: notificación y datos mostrados como sincronizados.
- Una sola máquina y una pantalla, con cola compartida y dos o tres clientes
  WebSocket conectados.
- El token de sesión dura todo el día, así que no se renueva durante un turno.

Decisiones del diseñador (suposiciones registradas, no aprobadas explícitamente):

- WebSocket en la LAN, con la **máquina única de la cafetería como anfitriona**
  del puerto; los otros dos o tres clientes se conectan a ella. No se implementa
  elección automática de anfitrión.
- Una sola cola SQLite compartida en la máquina anfitriona; no hay colas por rol
  ni reconciliación entre máquinas.
- SQLite embebido, sin servidor de base de datos.
- Identificadores únicos generados en el cliente para evitar duplicados. El
  contrato de la API y el esquema se amplían para aceptar esa clave de
  idempotencia (validación Zod y columna única en la tabla de pedidos); sin
  ese cambio no se puede garantizar "sin duplicados".
- La cola compartida se sincroniza con Render/Supabase desde la máquina
  anfitriona, que a su vez difunde cada cambio a los clientes por WebSocket.
  No existen copias divergentes por rol.
- La cocina muestra también los pedidos anticipados desde una instantánea local
  con la etiqueta "sin actualizar" cuando no hay internet; los del mostrador
  llegan en vivo por WebSocket.
- Funciones que requieren conexión: primer login si no hay token vigente (el
  token dura todo el día), gestión de usuarios y roles, y pagos en línea.
- Edición de menú y precios permitida offline, con aviso de conflicto al
  sincronizar en vez de sobrescritura silenciosa.
- No se usa Supabase Auth ni Supabase Realtime como sustituto de la LAN: Realtime
  necesita internet.

## Criterios de aceptación

1. Con el internet caído, el cajero captura un pedido de mostrador y lo cobra en
   efectivo; la cocina lo ve en su pantalla en segundos sin recargar.
2. Varios pedidos capturados sin conexión aparecen marcados como "en cola"; al
   volver el internet aparece el aviso de reconexión y todos pasan a
   "sincronizado" sin duplicarse.
3. Los dos o tres clientes conectados ven exactamente el mismo estado de la cola
   compartida, sin copias divergentes ni pedidos duplicados por cliente.
4. Si un pedido en cola no puede sincronizarse, la app lo conserva y lo reintenta
   sin perderlo ni duplicarlo.
5. Un conflicto de edición de menú se anuncia claramente y no sobrescribe cambios
   ajenos sin confirmación.
6. Las acciones que requieren conexión muestran un mensaje claro cuando no hay
   internet, sin stack traces ni errores internos.
7. Backend y frontend siguen pasando las verificaciones actuales
   (`npm test`, `typecheck`, `build`, `lint`) y se agregan pruebas para la cola,
   el identificador único y la reconciliación.

## Lo que queda al constructor

- Diseño del esquema SQLite local y del formato de la cola.
- Protocolo WebSocket (eventos, reconexión, token de acceso solo en LAN).
- Algoritmo de sincronización bidireccional con Render/Supabase y resolución de
  conflictos por entidad.
- Estrategia de migración de las migraciones SQL existentes a Supabase.
- Empaquetado Tauri, firma/instalador de Windows y configuración del puerto.
- Detalles de UX de los indicadores de estado y de los avisos.
- Pruebas unitarias y de integración de la lógica offline.
- Despliegue de la API en Render y configuración de variables de entorno.
