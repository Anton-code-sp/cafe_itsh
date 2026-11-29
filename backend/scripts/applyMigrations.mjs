#!/usr/bin/env node
// Aplica las migraciones SQL en orden sobre la base indicada por DATABASE_URL.
// Se ejecuta antes de levantar la API ( Railway: Deploy → Pre-deploy Command ).
// Usa el cliente `pg` del backend, así que no depende de tener `psql` instalado.

import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";
import pg from "pg";

const { Client } = pg;
const raiz = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const carpetaMigraciones = path.join(raiz, "migrations");

const migraciones = [
  "001_crear_esquema.sql",
  "002_seed_inicial.sql",
  "003_notificacion_mensaje.sql",
  "004_clave_idempotencia_pedido.sql",
];

function urlBase() {
  const url = process.env.DATABASE_URL;
  if (!url || !/^postgres(?:ql)?:\/\//i.test(url)) {
    console.error("DATABASE_URL debe ser una cadena postgresql:// de Railway o Supabase");
    process.exit(1);
  }
  return url;
}

async function main() {
  const client = new Client({ connectionString: urlBase() });
  await client.connect();
  try {
    const { rows } = await client.query("SELECT to_regclass('public.rol') IS NOT NULL AS existe");
    const esquemaPresente = rows[0]?.existe === true;

    for (const nombre of migraciones) {
      if (nombre.startsWith("001_") && esquemaPresente) {
        console.log("[migraciones] 001 ya aplicada: se omite (CREATE TABLE no es idempotente)");
        continue;
      }
      const sql = await readFile(path.join(carpetaMigraciones, nombre), "utf8");
      await client.query(sql);
      console.log(`[migraciones] aplicada ${nombre}`);
    }
    console.log("[migraciones] listo");
  } finally {
    await client.end();
  }
}

main().catch((error) => {
  console.error("[migraciones] error:", error instanceof Error ? error.message : error);
  process.exit(1);
});
