import bcrypt from "bcryptjs";
import { pool } from "../db/pool.js";
import { badRequest, notFound, unauthorized } from "../errors.js";

interface PasswordHashRow {
  password_hash: string;
}

// Mensaje único para no revelar si el usuario existe o si la contraseña es incorrecta.
export const MENSAJE_VERIFICACION = "No se pudo verificar la contraseña actual";
export const MENSAJE_USUARIO_NO_ENCONTRADO =
  "No se encontró el usuario para actualizar la contraseña";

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
  if (!hashAlmacenado) throw unauthorized(MENSAJE_VERIFICACION);

  const coincide = await bcrypt.compare(passwordActual, hashAlmacenado);
  if (!coincide) throw unauthorized(MENSAJE_VERIFICACION);

  const nuevoHash = await bcrypt.hash(passwordNueva, 12);

  const { rowCount } = await pool.query(
    `UPDATE usuario SET password_hash = $1, actualizado_en = CURRENT_TIMESTAMP WHERE id = $2`,
    [nuevoHash, usuarioId],
  );

  if (rowCount === 0) throw notFound(MENSAJE_USUARIO_NO_ENCONTRADO);
}
