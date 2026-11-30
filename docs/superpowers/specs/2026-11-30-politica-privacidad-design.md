# Diseño: pantalla pública de política de privacidad

**Fecha**: 2026-11-30
**Estado**: propuesto — pendiente de aprobación

## Intención y por qué

La app maneja datos personales del alumnado, docentes y personal de la
cafetería. El proyecto necesita una pantalla pública que explique, en lenguaje
claro, qué datos se recopilan, para qué se usan, dónde se guardan y cómo
contactar al responsable. Debe ser visible desde el inicio de sesión, sin
necesitar cuenta.

## Metas

1. Ruta pública `/privacidad`, accesible desde el login y desde el registro, en
   web y en el escritorio (mismo frontend).
2. Explicar: datos recopilados, finalidad, almacenamiento, sesión, pagos,
   notificaciones, conservación y derechos del usuario.
3. Mostrar el responsable: **Luis Antonio de la Cruz Hernández**,
   **d23390170@huauchinango.tecnm.mx**.
4. No requerir autenticación ni exponer datos reales de usuarios.

## No metas

- Política legal extensa ni asesoría jurídica.
- Recopilar consentimiento nueva (no hay cambios en registro ni login).
- Modificar el manejo real de datos; sólo documentarlo.
- Pantalla distinta para el escritorio.

## Decisiones del producto

- Pública, enlazada desde el login; ruta `/privacidad`.

## Decisiones del diseñador (suposiciones registradas)

- La ruta se registra fuera de `ProtectedRoute` en `frontend/src/App.tsx`.
- El enlace "Política de privacidad" va en `LoginPage` y en `RegisterForm`,
  con área táctil ≥44 px y mismo estilo que los enlaces existentes.
- Contenido en español, con secciones cortas y lenguaje sencillo.
- Se usa una sola página compartida por web y Tauri.
- `SesionEscritorio` omite la validación del rol en las rutas públicas
  (`/privacidad` y `/login`), porque está montado fuera de `<Routes>`. En las
  rutas protegidas conserva exactamente su comportamiento anterior.

## Contenido que debe reflejar la implementación real

- **Datos recopilados**: nombre, correo electrónico, rol y contraseña
  (almacenada como hash bcrypt, nunca en texto plano).
- **Datos de uso**: pedidos anticipados y de mostrador, platillos seleccionados,
  totales, estado del pedido, pagos registrados por el sandbox y notificaciones
  de pedido listo.
- **Finalidad**: gestionar pedidos y pagos, mostrar el menú, notificar cuando un
  pedido esté listo y controlar el acceso por rol.
- **Almacenamiento**: base PostgreSQL administrada en Railway; la API se ejecuta
  en Railway. No se almacenan datos de tarjetas bancarias.
- **Sesión**: la app guarda un token JWT y los datos básicos del usuario en el
  almacenamiento local del navegador (`cafe_token`, `cafe_user`). En el
  escritorio, un archivo `config.json` local guarda la URL de la API y un token
  del WebSocket de la red local; no contiene contraseñas.
- **Almacenamiento local del escritorio** (decisión del diseñador: incluirlo
  para no afirmar que todo está sólo en el servidor): la app guarda en la
  máquina una cola SQLite con pedidos pendientes de sincronizar y cachés en el
  almacenamiento local del navegador (menú, anticipados y carrito), además del
  JWT y los datos básicos de la sesión. Esos datos se sincronizan con la API y
  permanecen en el equipo: cerrar sesión sólo elimina el JWT y los datos básicos
  (`cafe_token`, `cafe_user`), no borra las cachés ni la cola. El usuario puede
  eliminarlos desde la configuración del navegador (datos del sitio) o desde los
  archivos locales de la aplicación.
- **Conservación**: los datos se conservan mientras la cuenta esté activa y
  durante el tiempo que requiera el servicio académico; no hay borrado
  automático configurado.
- **Derechos**: acceso, corrección o eliminación mediante el correo del
  responsable.
- **Terceros**: solo la infraestructura de Railway para API y base de datos; no
  se usan servicios de analítica ni publicidad.
- **Contacto**: Luis Antonio de la Cruz Hernández —
  d23390170@huauchinango.tecnm.mx.

## Criterios de aceptación

1. `/privacidad` se abre sin sesión, desde la web y desde el escritorio.
2. Desde el login y el registro hay un enlace visible a la política.
3. La página menciona los datos reales anteriores y el contacto indicado.
4. No aparece información falsa (por ejemplo, "no guardamos datos" o pagos con
   tarjeta real).
5. `npm run lint` y `npm run build` pasan en frontend y `npm run build` pasa en
   desktop (ese proyecto no tiene script `lint`; decisión del diseñador: no
   crear configuración de lint nueva para una página de contenido).

## Lo que queda al constructor

- Crear la página, registrar la ruta pública y añadir los enlaces.
