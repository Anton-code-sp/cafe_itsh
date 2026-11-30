import bcrypt from "bcryptjs";
import { pool } from "../db/pool.js";
import { badRequest, unauthorized } from "../errors.js";

interface PasswordHashRow {
  password_hash: string;
}

// Mensaje único para no revelar si el usuario existe o si la contraseña es incorrecta.
const mensajeVerificacion = "No se pudo verificar la contraseña actual";

export async function changePassword(
  usuarioId: number,
  passwordActual: string,
  passwordNueva: string,
): Promise<void> {
  if (passwordNueva.length < 8) {
    throw badRequest("La nueva contraseña debe tener al menos 8 caracteres");
  }

  const { rows } = await pool.query<PasswordHashRow>(
    `SELECT password_hash FROM usuario WHERE id = $1`,
    [usuarioId],
  );

  const hashAlmacenado = rows[0]?.password_hash;
  if (!hashAlmacenado) throw unauthorized(mensajeVerificacion);

  const coincide = await bcrypt.compare(passwordActual, hashAlmacenado);
  if (!coincide) throw unauthorized(mensajeVerificacion);

  const nuevoHash = await bcrypt.hash(passwordNueva, 12);

  await pool.query(
    `UPDATE usuario SET password_hash = $1, actualizado_en = CURRENT_TIMESTAMP WHERE id = $2`,
    [nuevoHash, usuarioId],
  );
}
