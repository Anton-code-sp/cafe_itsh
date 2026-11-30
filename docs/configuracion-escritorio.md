# Configuración de la app de escritorio

La app Tauri **ya trae compilada** la URL de la API de Railway, así que una
instalación nueva consume datos sin configuración manual:

```text
https://api-production-380e9f1c.up.railway.app
```

En el primer arranque se crea `%APPDATA%\com.cafeteriaitsh.escritorio\config.json`
con esa URL, un token LAN compartido, puerto 3030 y `wsHost: null`. Ese archivo
es la fuente de verdad a partir de entonces; se puede editar para apuntar a
otra API o cambiar el token del WebSocket.

Para que dos o tres pantallas se vean entre sí en la LAN, todas deben usar el
mismo `wsToken`. Como el valor por defecto está compilado, basta instalar la
misma versión en cada máquina; si una cambió el token, copia su `config.json`
a las demás en la misma ruta.

El archivo no se versiona: está fuera del repositorio y contiene el token local.

## Cuentas sembradas

Correos fijos (definidos en `backend/src/scripts/seedUsers.ts`):

- `admin@itsx.mx` — rol `administrador`
- `cajero@itsx.mx` — rol `cajero`
- `cocinero@itsx.mx` — rol `cocinero`

Las contraseñas se guardan con hash bcrypt. Si cambias `SEED_ADMIN_PASSWORD`,
`SEED_CAJERO_PASSWORD` o `SEED_COCINERO_PASSWORD` en Railway y vuelves a
desplegar, el comando previo ejecuta `backend/dist/scripts/updatePasswords.js`,
que vuelve a hashear y actualiza las tres cuentas existentes. Para leer o editar
esos valores entra a Railway → proyecto `cafe-itsh` → servicio `api` → Variables.
