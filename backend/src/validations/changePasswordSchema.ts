import { z } from "zod";

export const changePasswordSchema = z.object({
  passwordActual: z
    .string()
    .min(1, { error: "La contraseña actual es requerida" })
    .max(200, { error: "La contraseña actual no puede exceder 200 caracteres" }),
  passwordNueva: z
    .string()
    .min(8, { error: "La nueva contraseña debe tener al menos 8 caracteres" })
    .max(72, { error: "La contraseña no puede exceder 72 caracteres" })
    // bcrypt trunca a 72 bytes, no a 72 caracteres (UTF-8 puede ocupar más).
    .refine((valor) => Buffer.byteLength(valor, "utf8") <= 72, {
      error: "La contraseña no puede exceder 72 bytes",
    }),
});
