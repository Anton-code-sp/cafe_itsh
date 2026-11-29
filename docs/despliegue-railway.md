# Despliegue en Railway (prueba de 30 días)

## Estado: preparación parcial

Listo: migraciones automáticas, seed, configuración de build/start y healthcheck.
**Pendiente antes de subir**: decidir cómo se sirve la web (ver "Punto abierto").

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
bash deploy/railway/pre-deploy.sh
```

Ese script aplica `001` (sólo si la base está vacía), `002`, `003` y `004`, y crea
las cuentas operativas si las variables `SEED_*` están definidas.

5. Networking → Generate Domain para obtener la URL pública de la API.
6. Verificar `GET /api/health` en ese dominio.

## Punto abierto: cómo servir la web

`frontend/src/lib/api.ts` llama a `/api/...` de forma relativa. Si la web se sirve
en otro dominio distinto al de la API, esas peticiones darán 404. Hay dos salidas:

- **Un solo servicio**: que el Express sirva `frontend/dist` con fallback a
  `index.html` para rutas profundas. Requiere agregar middleware estático en
  `backend/src/app.ts` y construir el frontend en el build.
- **Dos servicios**: configurar una URL base de API en el build del frontend
  (`VITE_API_BASE_URL`) y apuntar las peticiones a ella. El backend ya usa
  `cors()` sin restricciones, así que el dominio cruzado funciona.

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
