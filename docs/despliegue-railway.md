# Despliegue en Railway (prueba de 30 días)

## Estado: listo para desplegar

Listo: migraciones automáticas, seed, build del backend y del frontend, API que
sirve la web compilada con fallback de SPA, healthcheck y configuración de
inicio. Sólo faltan las variables de entorno y generar el dominio en Railway.

## Services

1. Crear proyecto en Railway desde el repositorio, con `railway.json` en la raíz.
2. `railway add --database postgres --json` → toma `serviceName` (por defecto `Postgres`).
3. En Variables del servicio de la API:

```text
DATABASE_URL=${{Postgres.DATABASE_URL}}
JWT_SECRET=<mínimo 16 caracteres>
PAYMENT_API_KEY=<valor del sandbox>
NOTIFICATION_API_KEY=<valor del sandbox>
NODE_ENV=production
CUTOFF_TIME=13:00
TZ=America/Mexico_City
ALLOWED_EMAIL_DOMAINS=itsx.mx
SEED_ADMIN_PASSWORD=<mínimo 8 caracteres>
SEED_CAJERO_PASSWORD=<mínimo 8 caracteres>
SEED_COCINERO_PASSWORD=<mínimo 8 caracteres>
```

`PORT` la inyecta Railway; el backend ya escucha en `process.env.PORT`.

4. En Settings → Deploy → **Pre-deploy Command**:

```bash
node /app/backend/scripts/applyMigrations.mjs && cd /app/backend && npm run seed && node /app/backend/dist/scripts/updatePasswords.js
```

Ese script aplica `001` (sólo si la base está vacía), `002`, `003` y `004`, y crea
las cuentas operativas si las variables `SEED_*` están definidas.

5. Networking → Generate Domain para obtener la URL pública de la API.
   Dominio generado: `https://api-production-380e9f1c.up.railway.app`.
6. Verificar `GET /api/health` en ese dominio.

## Cómo se sirve la web

`frontend/src/lib/api.ts` llama a `/api/...` de forma relativa, así que web y API
comparten el mismo dominio. `backend/src/app.ts` sirve `frontend/dist` con
fallback a `index.html` para rutas profundas, después de las rutas `/api`.
`railway.json` construye backend y frontend antes de iniciar la API. No hace
falta `VITE_API_BASE_URL` ni CORS especial.

## Escritorio

Cada máquina con la app Tauri debe actualizar `config.json` en `app_data_dir`
con la URL nueva de la API (`API_URL`). El WebSocket local no cambia.

## Verificación previa

```bash
cd backend && npm test && npm run typecheck && npm run build
cd ../frontend && npm run lint && npm run build
cd ../desktop && npm run build
node --check backend/scripts/applyMigrations.mjs
```
