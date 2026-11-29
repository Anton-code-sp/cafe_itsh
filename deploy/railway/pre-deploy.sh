#!/usr/bin/env bash
# Paso previo al despliegue en Railway: migraciones + cuentas operativas.
# Se ejecuta desde la raíz del repositorio con Railway Deploy → Pre-deploy Command.
set -euo pipefail

echo "[despliegue] aplicando migraciones"
node backend/scripts/applyMigrations.mjs

if [[ -n "${SEED_ADMIN_PASSWORD:-}" && -n "${SEED_CAJERO_PASSWORD:-}" && -n "${SEED_COCINERO_PASSWORD:-}" ]]; then
  echo "[despliegue] creando cuentas operativas"
  (cd backend && npm run seed)
else
  echo "[despliegue] SEED_* sin definir: se omiten las cuentas operativas"
  echo "[despliegue] define SEED_ADMIN_PASSWORD, SEED_CAJERO_PASSWORD y SEED_COCINERO_PASSWORD"
fi
