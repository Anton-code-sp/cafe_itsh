import { describe, expect, it } from "vitest";
import type { NextFunction, Request, Response } from "express";
import { requireRole } from "./requireRole.js";
import { ApiError } from "../errors.js";

function run(rol?: string, ...roles: string[]) {
  const req = { user: rol ? { id: 1, rol, nombre: "Test" } : undefined } as Request;
  const res = {} as Response;
  let error: unknown;
  requireRole(...roles)(req, res, ((err?: unknown) => {
    error = err;
  }) as NextFunction);
  return { error };
}

describe("requireRole", () => {
  it("rol correcto → next sin error", () => {
    expect(run("administrador", "administrador").error).toBeUndefined();
  });

  it("rol incorrecto → 403", () => {
    const { error } = run("cocinero", "administrador");
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).status).toBe(403);
  });

  it("sin usuario en request → 401", () => {
    const { error } = run(undefined, "administrador");
    expect((error as ApiError).status).toBe(401);
  });

  it("acepta cualquiera de los roles listados", () => {
    expect(run("cajero", "administrador", "cajero").error).toBeUndefined();
  });

  // US4, T040: el cliente de escritorio usa el mismo JWT y los mismos roles
  // que la web. Un `usuario` (alumno/docente) está autenticado pero no entra
  // a ninguna de las tres áreas del personal.
  it("un usuario autenticado recibe 403 en cada rol del escritorio", () => {
    for (const rol of ["administrador", "cajero", "cocinero"]) {
      const { error } = run("usuario", rol);
      expect(error).toBeInstanceOf(ApiError);
      expect((error as ApiError).status).toBe(403);
      expect((error as ApiError).message).toBe(
        "Tu rol usuario no tiene permiso para esta operación",
      );
    }
  });

  it("cada rol del personal entra sólo a su área, tanto en web como en escritorio", () => {
    const personal = ["administrador", "cajero", "cocinero"];
    for (const rol of personal) {
      expect(run(rol, rol).error).toBeUndefined();
      for (const ajeno of personal.filter((otro) => otro !== rol)) {
        expect((run(rol, ajeno).error as ApiError).status).toBe(403);
      }
    }
  });

  it("la denegación no expone errores internos", () => {
    const mensaje = (run("usuario", "administrador").error as ApiError).message;
    expect(mensaje).not.toMatch(/stack|select |token|jwt|error:/i);
  });
});
