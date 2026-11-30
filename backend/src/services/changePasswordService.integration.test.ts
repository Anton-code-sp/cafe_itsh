import { beforeEach, describe, expect, it, vi } from "vitest";
import bcrypt from "bcryptjs";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn() },
}));

// bcryptjs NO se mockea en este archivo: se ejecuta el algoritmo real.
import { pool } from "../db/pool.js";
import { changePassword } from "./changePasswordService.js";

const queryMock = vi.mocked(pool.query);

describe("changePassword con bcrypt real", () => {
  beforeEach(() => {
    queryMock.mockReset();
  });

  it("guarda un hash bcrypt real con factor 12 de la nueva contraseña", async () => {
    const passwordActual = "PasswordActual1";
    const passwordNueva = "NuevaPassword123";

    // Hash real de la contraseña actual, tal como estaría en la base de datos.
    const hashActual = await bcrypt.hash(passwordActual, 12);
    expect(hashActual).toMatch(/^\$2[aby]\$12\$/);

    queryMock
      .mockResolvedValueOnce({
        rows: [{ id: 7, correo: "ana@itsx.mx", password_hash: hashActual }],
        rowCount: 1,
      } as never)
      .mockResolvedValueOnce({ rows: [], rowCount: 1 } as never);

    await changePassword(7, passwordActual, passwordNueva);

    // El hash escrito por el servicio debe ser un bcrypt real de la nueva clave.
    const hashGuardado = queryMock.mock.calls[1][1]?.[0] as string;
    expect(queryMock).toHaveBeenCalledTimes(2);
    expect(hashGuardado).toMatch(/^\$2[aby]\$12\$/);
    expect(hashGuardado).not.toBe(passwordNueva);
    expect(await bcrypt.compare(passwordNueva, hashGuardado)).toBe(true);
    expect(await bcrypt.compare(passwordActual, hashGuardado)).toBe(false);
  });
});
