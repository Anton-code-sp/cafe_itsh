import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn() },
}));

vi.mock("bcryptjs", () => ({
  default: { hash: vi.fn(async (valor: string) => `hash:${valor}`) },
}));

import bcrypt from "bcryptjs";
import { pool } from "../db/pool.js";
import { actualizarContrasenas } from "./updatePasswords.js";

const queryMock = vi.mocked(pool.query);
const hashMock = vi.mocked(bcrypt.hash);

describe("actualizarContrasenas", () => {
  beforeEach(() => {
    queryMock.mockReset();
    hashMock.mockReset();
    hashMock.mockImplementation(async (valor: string) => `hash:${valor}`);
    queryMock.mockResolvedValue({ rowCount: 1 } as never);
  });

  it("vuelve a hashear cada contraseña con bcrypt 12 y actualiza su correo", async () => {
    const resultado = await actualizarContrasenas({
      administrador: "clave-admin",
      cajero: "clave-cajero",
      cocinero: "clave-cocinero",
    });

    expect(hashMock).toHaveBeenCalledTimes(3);
    expect(hashMock).toHaveBeenCalledWith("clave-admin", 12);
    expect(resultado).toEqual({ actualizadas: 3, omitidas: 0 });

    const llamadas = queryMock.mock.calls.map((llamada) => llamada[0] as string);
    expect(llamadas).toHaveLength(3);
    expect(llamadas.every((sql) => sql.includes("UPDATE usuario SET password_hash"))).toBe(true);
    const correos = queryMock.mock.calls.map((llamada) => llamada[1]?.[1]);
    expect(correos).toEqual(["admin@itsx.mx", "cajero@itsx.mx", "cocinero@itsx.mx"]);
  });

  it("omite las cuentas sin contraseña nueva", async () => {
    const resultado = await actualizarContrasenas({ cajero: "solo-cajero" });

    expect(hashMock).toHaveBeenCalledTimes(1);
    expect(queryMock).toHaveBeenCalledTimes(1);
    expect(resultado).toEqual({ actualizadas: 1, omitidas: 2 });
  });
});
