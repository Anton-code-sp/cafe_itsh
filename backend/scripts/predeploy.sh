#!/bin/sh
# Pasos previos al despliegue en Railway. Se ejecuta desde /app.
set -eu

node /app/backend/scripts/applyMigrations.mjs
cd /app/backend
npm run seed
node /app/backend/dist/scripts/updatePasswords.js
