import bcrypt from "bcryptjs";
import { pool } from "../db/pool.js";

/**
 * Vuelve a hashear las contraseñas operativas cuando cambian las variables
 * SEED_*. El seed original usa ON CONFLICT DO NOTHING, así que no actualiza
 * cuentas existentes; este script sí reemplaza el password_hash.
 */

export interface Contrasenas {
  administrador?: string;
  cajero?: string;
  cocinero?: string;
}

const CUENTAS = [
  ["administrador", "admin@itsx.mx"],
  ["cajero", "cajero@itsx.mx"],
  ["cocinero", "cocinero@itsx.mx"],
] as const;

export interface ResultadoContrasenas {
  actualizadas: number;
  omitidas: number;
}

export async function actualizarContrasenas(
  contrasenas: Contrasenas,
): Promise<ResultadoContrasenas> {
  let actualizadas = 0;
  let omitidas = 0;

  for (const [rol, correo] of CUENTAS) {
    const valor = contrasenas[rol];
    if (!valor) {
      omitidas += 1;
      continue;
    }

    const hash = await bcrypt.hash(valor, 12);
    const { rowCount } = await pool.query(
      `UPDATE usuario SET password_hash = $1, actualizado_en = CURRENT_TIMESTAMP
        WHERE correo = $2`,
      [hash, correo],
    );

    if ((rowCount ?? 0) > 0) {
      actualizadas += 1;
    } else {
      omitidas += 1;
      console.warn(`[contrasenas] No existe la cuenta ${correo}; se omite.`);
    }
  }

  return { actualizadas, omitidas };
}

const esPrincipal = process.argv[1]?.includes("updatePasswords");
if (esPrincipal) {
  const { env } = await import("../config/env.js");
  actualizarContrasenas({
    administrador: env.SEED_ADMIN_PASSWORD,
    cajero: env.SEED_CAJERO_PASSWORD,
    cocinero: env.SEED_COCINERO_PASSWORD,
  })
    .then(async (resultado) => {
      console.log(
        `[contrasenas] Listo — actualizadas: ${resultado.actualizadas}, omitidas: ${resultado.omitidas}`,
      );
      await pool.end();
      process.exit(0);
    })
    .catch(async (error: unknown) => {
      console.error(
        "[contrasenas] Error:",
        error instanceof Error ? error.message : "error desconocido",
      );
      await pool.end();
      process.exit(1);
    });
}
