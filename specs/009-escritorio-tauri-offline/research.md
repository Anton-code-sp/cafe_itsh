# Research: Escritorio offline-first para la cafetería

## Decisiones resueltas

### Plataforma de escritorio

- **Decisión**: Tauri 2 con frontend React existente.
- **Rationale**: es la plataforma elegida para Windows; permite reutilizar las
  páginas de administración, caja y cocina sin reescribirlas.
- **Alternativas**: Electron (más simple en TypeScript, pero descartado por la
  decisión del producto); WPF/WinForms (no reutiliza React).

### Persistencia local

- **Decisión**: un único archivo SQLite embebido en la máquina anfitriona, vía
  `tauri-plugin-sql`, sin instalar servidor de base de datos.
- **Rationale**: cumple la restricción de no instalar un sistema pesado y permite
  que la cola sea compartida por los clientes de la red local.
- **Alternativas**: IndexedDB por cliente (descartado: daría copias divergentes);
  PostgreSQL local (descartado: es justo lo que se quiere evitar).

### Difusión en la red local

- **Decisión**: servidor WebSocket en la app anfitriona, con token de acceso
  válido solo en la LAN; dos o tres clientes se conectan a él.
- **Rationale**: empuja cambios en segundos sin internet ni sondeo.
- **Alternativas**: HTTP con sondeo (menos inmediato); Supabase Realtime
  (requiere internet, por lo que no sirve durante la caída).

### Identidad de pedidos y duplicados

- **Decisión**: clave de idempotencia generada en el cliente, enviada en cada
  creación de pedido y persistida como columna única en la base.
- **Rationale**: un reintento después de una caída debe devolver el pedido ya
  creado, no crear otro. La numeración actual por `COUNT` no basta.
- **Alternativas**: reconciliar por folio en el cliente (frágil ante reintentos
  simultáneos).

### Autenticación

- **Decisión**: conservar JWT propio con vigencia de todo el día; no usar
  Supabase Auth.
- **Rationale**: evitar rehacer la autenticación del MVP; la sesión cubre el
  turno completo, así que no hace falta renovarla sin internet.
- **Alternativas**: Supabase Auth (cambio de alcance y de Contraseñas/JWT).

### Base de datos en la nube

- **Decisión**: Supabase como base administrada, con la API en Render.
- **Rationale**: es la decidida por el producto; las migraciones SQL existentes
  se aplican sobre PostgreSQL compatible.
- **Alternativas**: PostgreSQL autoadministrado en Render (descartado).

### Edición de menú sin conexión

- **Decisión**: permitirla, encolarla y avisar de conflictos al sincronizar.
- **Rationale**: bloquear al administrador por falta de conexión no es aceptable;
  el aviso evita sobrescrituras silenciosas.
- **Alternativas**: bloquear la edición offline (rechazado por el producto).
