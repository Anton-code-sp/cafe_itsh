# Configuración de la app de escritorio

La app Tauri guarda su configuración en:

```text
%APPDATA%\com.cafeteriaitsh.escritorio\config.json
```

En esta máquina ese archivo ya quedó creado con la URL de la API en Railway:

```json
{
  "apiUrl": "https://api-production-380e9f1c.up.railway.app",
  "wsToken": "<secreto local de 48 caracteres>",
  "wsPuerto": 3030,
  "wsHost": null
}
```

`wsToken` es el secreto compartido del WebSocket local. Para que dos o tres
pantallas se vean entre sí, **todas deben tener el mismo `wsToken`**: copia este
`config.json` a las demás máquinas, en la misma ruta.

`wsHost: null` deja que la app elija sola una IP privada de la red local. Si
selecciona una interfaz virtual (VPN, WSL, Hyper-V), pon ahí la IP LAN real.

El archivo no se versiona: está fuera del repositorio y contiene un secreto.

## Cuentas de prueba sembradas

Correos (fijos, definidos en `backend/src/scripts/seedUsers.ts`):

- `admin@itsx.mx` — rol `administrador`
- `cajero@itsx.mx` — rol `cajero`
- `cocinero@itsx.mx` — rol `cocinero`

Las contraseñas son valores aleatorios generados durante el despliegue y
guardados en las variables de Railway del servicio `api`:

- `SEED_ADMIN_PASSWORD`
- `SEED_CAJERO_PASSWORD`
- `SEED_COCINERO_PASSWORD`

El conector MCP de Railway autenticado con OAuth devuelve sólo los nombres de
las variables, no sus valores; para ver las contraseñas entra a Railway →
proyecto `cafe-itsh` → servicio `api` → pestaña Variables.

También están ahí `JWT_SECRET`, `PAYMENT_API_KEY` y `NOTIFICATION_API_KEY`.
