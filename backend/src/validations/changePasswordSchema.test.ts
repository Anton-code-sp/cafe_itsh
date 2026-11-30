import { describe, expect, it } from "vitest";
import { changePasswordSchema } from "./changePasswordSchema.js";

function datos(passwordActual: string, passwordNueva: string) {
  return { passwordActual, passwordNueva };
}

describe("changePasswordSchema", () => {
  it("acepta una contraseña nueva de 72 caracteres", () => {
    const resultado = changePasswordSchema.safeParse(datos("PasswordActual1", "n".repeat(72)));
    expect(resultado.success).toBe(true);
  });

  it("rechaza una contraseña nueva de 73 caracteres", () => {
    const resultado = changePasswordSchema.safeParse(datos("PasswordActual1", "n".repeat(73)));
    expect(resultado.success).toBe(false);
  });

  it("rechaza una contraseña nueva que exceda 72 bytes aunque tenga menos caracteres", () => {
    const resultado = changePasswordSchema.safeParse(
      datos("PasswordActual1", "é".repeat(40) + "a".repeat(32)),
    );
    expect(resultado.success).toBe(false);
  });

  it("acepta una contraseña actual de 200 caracteres", () => {
    const resultado = changePasswordSchema.safeParse(datos("a".repeat(200), "NuevaPassword123"));
    expect(resultado.success).toBe(true);
  });

  it("rechaza una contraseña actual de 201 caracteres", () => {
    const resultado = changePasswordSchema.safeParse(datos("a".repeat(201), "NuevaPassword123"));
    expect(resultado.success).toBe(false);
  });
});
