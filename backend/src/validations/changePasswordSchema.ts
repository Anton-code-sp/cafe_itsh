import { z } from "zod";

export const changePasswordSchema = z.object({
  passwordActual: z.string().min(1, { error: "La contraseña actual es requerida" }),
  passwordNueva: z
    .string()
    .min(8, { error: "La nueva contraseña debe tener al menos 8 caracteres" })
    .max(100, { error: "La contraseña no puede exceder 100 caracteres" }),
});
