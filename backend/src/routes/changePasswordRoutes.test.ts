import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { Server } from "node:http";
import jwt from "jsonwebtoken";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn(), connect: vi.fn() },
}));

vi.mock("../services/changePasswordService.js", () => ({
  changePassword: vi.fn(),
}));

import { createApp } from "../app.js";
import { env } from "../config/env.js";
import { unauthorized } from "../errors.js";
import { changePassword } from "../services/changePasswordService.js";

const changePasswordMock = vi.mocked(changePassword);

let server: Server;
let base: string;

function token(sub: number, rol = "usuario"): string {
  return jwt.sign({ sub, rol, nombre: "Ana" }, env.JWT_SECRET, { expiresIn: "1h" });
}

function request(body: unknown, auth?: string) {
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  if (auth) headers.Authorization = `Bearer ${auth}`;
  return fetch(`${base}/api/auth/change-password`, {
    method: "POST",
    headers,
    body: JSON.stringify(body),
  });
}

const datosValidos = {
  passwordActual: "PasswordActual1",
  passwordNueva: "NuevaPassword123",
};

describe("changePasswordRoutes", () => {
  beforeAll(async () => {
    const app = createApp();
    await new Promise<void>((resolve) => {
      server = app.listen(0, () => resolve());
    });
    const address = server.address();
    if (address === null || typeof address === "string") {
      throw new Error("No se pudo obtener el puerto del servidor de prueba");
    }
    base = `http://localhost:${address.port}`;
  });

  afterAll(() => {
    server?.close();
  });

  beforeEach(() => {
    changePasswordMock.mockReset();
  });

  it("sin sesión → 401 y no llama al servicio", async () => {
    const res = await request(datosValidos);

    expect(res.status).toBe(401);
    expect(changePasswordMock).not.toHaveBeenCalled();
  });

  it("con sesión y datos válidos → 200 usando el id del token", async () => {
    changePasswordMock.mockResolvedValue(undefined);

    const res = await request(datosValidos, token(5));

    expect(res.status).toBe(200);
    expect(changePasswordMock).toHaveBeenCalledWith(5, "PasswordActual1", "NuevaPassword123");
    expect(await res.json()).toEqual({ ok: true });
  });

  it("nueva contraseña corta → 400 sin llamar al servicio", async () => {
    const res = await request(
      { passwordActual: "PasswordActual1", passwordNueva: "corta" },
      token(5),
    );

    expect(res.status).toBe(400);
    expect(changePasswordMock).not.toHaveBeenCalled();
  });

  it("cuerpo sin passwordActual → 400 sin llamar al servicio", async () => {
    const res = await request({ passwordNueva: "NuevaPassword123" }, token(5));

    expect(res.status).toBe(400);
    expect(changePasswordMock).not.toHaveBeenCalled();
  });

  it("contraseña actual incorrecta → 401 con mensaje claro", async () => {
    changePasswordMock.mockRejectedValue(unauthorized("La contraseña actual es incorrecta"));

    const res = await request(datosValidos, token(5));

    expect(res.status).toBe(401);
    const body = (await res.json()) as { error: string };
    expect(body.error).toBe("La contraseña actual es incorrecta");
  });

  it("cualquier rol autenticado puede cambiar su contraseña", async () => {
    changePasswordMock.mockResolvedValue(undefined);

    const res = await request(datosValidos, token(9, "cocinero"));

    expect(res.status).toBe(200);
    expect(changePasswordMock).toHaveBeenCalledWith(9, "PasswordActual1", "NuevaPassword123");
  });
});
