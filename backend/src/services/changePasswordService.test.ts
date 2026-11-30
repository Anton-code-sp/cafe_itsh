import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn() },
}));

vi.mock("bcryptjs", () => ({
  default: {
    compare: vi.fn(async () => true),
    hash: vi.fn(async (valor: string) => `hash:${valor}`),
  },
}));

import bcrypt from "bcryptjs";
import { pool } from "../db/pool.js";
import { changePassword } from "./changePasswordService.js";

const queryMock = vi.mocked(pool.query);
const compareMock = vi.mocked(bcrypt.compare);
const hashMock = vi.mocked(bcrypt.hash);

const HASH_ACTUAL = "hash:PasswordActual1";

function filaUsuario(overrides: Record<string, unknown> = {}) {
  return {
    id: 7,
    correo: "ana@itsx.mx",
    password_hash: HASH_ACTUAL,
    ...overrides,
  };
}

describe("changePassword", () => {
  beforeEach(() => {
    queryMock.mockReset();
    compareMock.mockReset();
    hashMock.mockReset();
    compareMock.mockResolvedValue(true);
    hashMock.mockImplementation(async (valor: string) => `hash:${valor}`);
  });

  it("contraseña actual incorrecta → 401 y sin UPDATE", async () => {
    queryMock.mockResolvedValue({ rows: [filaUsuario()], rowCount: 1 } as never);
    compareMock.mockResolvedValue(false);

    await expect(changePassword(7, "Incorrecta123", "NuevaPassword123")).rejects.toMatchObject({
      status: 401,
    });

    expect(compareMock).toHaveBeenCalledWith("Incorrecta123", HASH_ACTUAL);
    expect(hashMock).not.toHaveBeenCalled();
    expect(queryMock).toHaveBeenCalledTimes(1);
    expect(queryMock.mock.calls[0][0]).toContain("SELECT password_hash");
  });

  it("nueva contraseña menor a 8 caracteres → 400 y sin consultar ni actualizar", async () => {
    await expect(changePassword(7, "PasswordActual1", "corta")).rejects.toMatchObject({
      status: 400,
    });

    expect(queryMock).not.toHaveBeenCalled();
    expect(compareMock).not.toHaveBeenCalled();
    expect(hashMock).not.toHaveBeenCalled();
  });

  it("correcta → guarda hash bcrypt 12 del usuario autenticado por id", async () => {
    queryMock.mockResolvedValue({ rows: [filaUsuario()], rowCount: 1 } as never);

    await changePassword(7, "PasswordActual1", "NuevaPassword123");

    expect(compareMock).toHaveBeenCalledWith("PasswordActual1", HASH_ACTUAL);
    expect(hashMock).toHaveBeenCalledWith("NuevaPassword123", 12);

    const select = queryMock.mock.calls[0];
    expect(select[0]).toContain("SELECT password_hash");
    expect(select[0]).toContain("WHERE id = $1");
    expect(select[1]).toEqual([7]);

    const update = queryMock.mock.calls[1];
    expect(update[0]).toContain("UPDATE usuario SET password_hash");
    expect(update[0]).toContain("actualizado_en = CURRENT_TIMESTAMP");
    expect(update[0]).toContain("WHERE id = $2");
    expect(update[1]).toEqual(["hash:NuevaPassword123", 7]);
  });

  it("usuario inexistente → 401 sin UPDATE", async () => {
    queryMock.mockResolvedValue({ rows: [], rowCount: 0 } as never);

    await expect(changePassword(99, "PasswordActual1", "NuevaPassword123")).rejects.toMatchObject({
      status: 401,
    });

    expect(hashMock).not.toHaveBeenCalled();
    expect(queryMock).toHaveBeenCalledTimes(1);
  });

  it("UPDATE sin filas afectadas → 404 en vez de responder éxito", async () => {
    queryMock
      .mockResolvedValueOnce({ rows: [filaUsuario()], rowCount: 1 } as never)
      .mockResolvedValueOnce({ rows: [], rowCount: 0 } as never);

    await expect(changePassword(7, "PasswordActual1", "NuevaPassword123")).rejects.toMatchObject({
      status: 404,
    });

    expect(queryMock).toHaveBeenCalledTimes(2);
  });

  it("los errores de contraseña actual y usuario inexistente usan el mismo mensaje", async () => {
    queryMock.mockResolvedValueOnce({ rows: [], rowCount: 0 } as never);
    const e1 = await changePassword(99, "PasswordActual1", "NuevaPassword123").catch((e) => e);

    queryMock.mockResolvedValueOnce({ rows: [filaUsuario()], rowCount: 1 } as never);
    compareMock.mockResolvedValue(false);
    const e2 = await changePassword(7, "Incorrecta123", "NuevaPassword123").catch((e) => e);

    expect(e1.message).toBe(e2.message);
  });
});
