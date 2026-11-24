# Feature Specification: Escritorio offline-first para la cafetería

**Feature Branch**: `009-escritorio-tauri-offline`

**Created**: 2026-11-23

**Status**: Draft

**Input**: Diseño `docs/superpowers/specs/2026-11-23-escritorio-tauri-offline-first-design.md`,
derivado del alcance cerrado en `docs/reglas.md` §27 y de la restricción de
conectividad limitada del plantel (§28).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Seguir tomando pedidos en mostrador sin internet (Priority: P1)

Como cajero de la cafetería, quiero capturar y cobrar pedidos presenciales
aunque falle el internet, para no interrumpir el servicio durante el receso.

**Why this priority**: Es la razón de ser de esta feature; sin ella el mostrador
sigue dependiendo de la conexión que ya falla hoy.

**Independent Test**: Se desconecta el internet, se captura un pedido de
mostrador y se cobra en efectivo; el pedido queda registrado con folio y estado
visible, sin mensajes de error de red.

**Acceptance Scenarios**:

1. **Given** el internet caído, **When** el cajero captura un pedido de
   mostrador y cobra en efectivo, **Then** el sistema le muestra el folio y el
   pedido queda guardado localmente.
2. **Given** un pedido guardado sin conexión, **When** el cajero lo consulta,
   **Then** aparece marcado como pendiente de sincronización.
3. **Given** un platillo no disponible, **When** el cajero intenta agregarlo al
   pedido, **Then** el sistema lo rechaza usando la copia local del menú.
4. **Given** un pedido con menos de 10 minutos de anticipación, **When** se
   intenta crear como anticipado, **Then** se rechaza con un mensaje claro
   aunque no haya internet.

---

### User Story 2 - Ver los pedidos en cocina al instante dentro de la cafetería (Priority: P1)

Como cocinero, quiero ver en pantalla los pedidos del mostrador en el momento
en que se capturan, aunque no haya internet, para empezar a prepararlos sin
esperar ni preguntar en voz alta.

**Why this priority**: Si la cocina no ve el pedido, el ahorro de tiempo del
pedido anticipado se pierde y reaparecen los errores de comunicación verbal.

**Independent Test**: Con el internet caído, se captura un pedido desde el
mostrador y se verifica que aparece en la pantalla de cocina sin recargar ni
esperar un sondeo.

**Acceptance Scenarios**:

1. **Given** la cocina abierta en la red local, **When** el cajero captura un
   pedido, **Then** el pedido aparece en la cola de cocina en segundos.
2. **Given** dos o tres pantallas conectadas, **When** cambia el estado de un
   pedido, **Then** todas ven el mismo estado sin copias divergentes.
3. **Given** un pedido anticipado creado en la web antes de la caída del
   internet, **When** la cocina trabaja sin conexión, **Then** ve una copia de
   esos pedidos identificada como "sin actualizar".
4. **Given** el cocinero inicia la preparación o marca un pedido listo,
   **When** no hay internet, **Then** el cambio queda registrado localmente y
   se refleja en las demás pantallas de la cafetería.

---

### User Story 3 - Reconexión sin pérdida ni duplicados (Priority: P1)

Como cajero, quiero que al volver el internet se me avise y se muestren los
pedidos como sincronizados, para saber con certeza que lo que capturó ya quedó
registrado una sola vez.

**Why this priority**: La duda sobre si el pedido entró es el problema original
que motiva el proyecto; sin confirmación visible la solución no genera confianza.

**Independent Test**: Se capturan varios pedidos sin internet, se restaura la
conexión y se verifica el aviso de reconexión, el cambio de estado a
"sincronizado" y la ausencia de duplicados.

**Acceptance Scenarios**:

1. **Given** pedidos en cola, **When** vuelve el internet, **Then** aparece un
   aviso de reconexión y los pedidos pasan a mostrarse como sincronizados.
2. **Given** un pedido en cola que se reintenta, **When** se sincroniza,
   **Then** se registra una sola vez en el sistema central.
3. **Given** un pedido que no logra sincronizarse, **When** falla el envío,
   **Then** permanece en la cola, se reintenta y no se pierde.
4. **Given** un cambio de menú o precio hecho sin conexión, **When** alguien más
   modificó el mismo dato desde la web, **Then** se anuncia el conflicto y no
   se sobrescribe sin confirmación.

---

### User Story 4 - Un mismo personal, acceso en web y escritorio (Priority: P2)

Como integrante del personal de la cafetería, quiero usar mi misma cuenta y mis
mismos permisos tanto en la web como en la app de escritorio, para no depender
de dos cuentas distintas.

**Why this priority**: Mantiene la autorización por rol del MVP y evita abrir un
nuevo sistema de identidades.

**Independent Test**: Se inicia sesión con una cuenta de cada rol en ambas
superficies y se verifican las rutas permitidas y denegadas.

**Acceptance Scenarios**:

1. **Given** una cuenta de cajero, **When** inicia sesión en el escritorio y en
   la web, **Then** accede solo a las funciones de cajero en ambos.
2. **Given** una sesión iniciada al comenzar el turno, **When** se cae el
   internet, **Then** el personal puede seguir trabajando durante todo el día.
3. **Given** un alumno o docente, **When** intenta usar la app de escritorio,
   **Then** no tiene acceso; su experiencia sigue siendo la web de clientes.
4. **Given** una acción que necesita conexión, como gestionar usuarios o pagos
   en línea, **When** no hay internet, **Then** se muestra un mensaje claro y
   no se expone información interna del servidor.

---

### Edge Cases

- Caída del internet justo después de presionar "cobrar": el pedido debe quedar
  en la cola una sola vez, con el mismo folio que se mostró al cajero.
- Dos o tres pantallas conectadas al mismo tiempo: todas deben reflejar la
  misma cola compartida, sin duplicar pedidos por pantalla.
- Menú sin actualizar: la copia local puede quedar desactualizada; la interfaz
  debe indicarlo en vez de presentarla como vigente.
- Conflicto entre un cambio local y uno remoto del mismo platillo: no se
  sobrescribe silenciosamente.
- Reintento de sincronización interrumpido: se reanuda sin crear un segundo
  pedido.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El cajero MUST poder capturar pedidos de mostrador sin conexión.
- **FR-002**: El cajero MUST poder registrar el cobro en efectivo sin conexión.
- **FR-003**: Cada pedido capturado MUST quedar guardado localmente con un
  identificador único que impida duplicados al sincronizar.
- **FR-004**: La cocina MUST ver los pedidos del mostrador en la red local sin
  depender del internet y sin recarga manual.
- **FR-005**: Los cambios de estado hechos en cocina MUST reflejarse en las
  demás pantallas de la cafetería conectadas.
- **FR-006**: El sistema MUST sincronizar la cola local con el sistema central
  en cuanto vuelva la conexión, conservando los pedidos que no se puedan enviar.
- **FR-007**: El sistema MUST mostrar un aviso de reconexión y marcar los datos
  sincronizados de forma visible para el cajero.
- **FR-008**: El sistema MUST mostrar claramente qué datos están desactualizados
  cuando no hay conexión.
- **FR-009**: El personal de la cafetería MUST acceder desde la app de
  escritorio con los mismos roles y permisos que en la web.
- **FR-010**: Los clientes (alumnos y docentes) MUST seguir usando únicamente la
  web.
- **FR-011**: Las acciones que requieran conexión MUST informar la falta de
  internet con un mensaje claro, sin exponer errores internos.
- **FR-012**: La edición de menú y precios MAY realizarse sin conexión, pero
  MUST avisar del conflicto si otro cambio remoto afectó el mismo dato.
- **FR-013**: La lógica de cola, identificadores únicos y sincronización MUST
  contar con pruebas antes de considerarse completa.
- **FR-014**: El backend MUST desplegarse en el servicio de hosting acordado y
  la base MUST ser administrada por el proveedor acordado, sin instalar una
  base de datos en la cafetería.

### Key Entities

- **Cola local**: pedidos y cambios pendientes de enviar, con identificador
  único, tipo de operación, estado y número de intentos.
- **Pedido**: pedido existente del MVP, ampliado con una clave única de
  identificación generada antes de enviarlo.
- **Copia local del menú**: instantánea de platillos, precios y disponibilidad,
  con indicador de vigencia.
- **Cambio en conflicto**: registro de un dato editado local y remotamente, con
  el aviso que debe mostrar la interfaz.
- **Sesión del personal**: sesión con rol vigente durante todo el turno.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con el internet caído, el 100 % de los pedidos de mostrador
  capturados quedan registrados localmente y son visibles en cocina en menos de
  5 segundos.
- **SC-002**: El 100 % de los pedidos capturados sin conexión aparecen en el
  sistema central tras la reconexión, sin duplicados.
- **SC-003**: Ningún pedido de los probados se pierde al interrumpir un reintento
  de sincronización.
- **SC-004**: El personal completa el flujo de mostrador sin conexión sin
  asistencia y sin mensajes de error de red.
- **SC-005**: Los dos o tres clientes conectados ven estados idénticos en el
  100 % de las pruebas de concurrencia.
- **SC-006**: Las verificaciones existentes de backend y frontend siguen en
  verde y se agregan pruebas de la cola, el identificador único y la
  reconciliación.

## Assumptions

- Hay una sola máquina y una pantalla en la cafetería, con una cola compartida.
- Se conectan dos clientes al servicio local y posiblemente un tercero.
- Las máquinas comparten la misma conexión a internet; si cae, cae para todas.
- El token de sesión dura todo el día, así que no se renueva durante un turno.
- El personal de la cafetería usa administrador, cajero y cocinero; los alumnos
  y docentes comparten el rol `usuario` y solo usan la web.
- El servicio de hosting y el proveedor de base ya están decididos en el diseño
  aprobado.
