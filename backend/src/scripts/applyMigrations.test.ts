import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

describe("applyMigrations", () => {
  const codigo = readFileSync(
    path.resolve(__dirname, "../../scripts/applyMigrations.mjs"),
    "utf8",
  );

  it("incluye la migración que hace único el nombre del platillo", () => {
    expect(codigo).toContain('"005_platillo_nombre_unico.sql"');
  });

  it("aplica el UNIQUE antes del seed en bases ya pobladas", () => {
    expect(codigo).toContain('nombre.startsWith("002_") && esquemaPresente');
    expect(codigo).toContain("uq_platillo_nombre");
  });

  it("la migración crea el constraint de forma idempotente", () => {
    const sql = readFileSync(
      path.resolve(__dirname, "../../../migrations/005_platillo_nombre_unico.sql"),
      "utf8",
    );
    expect(sql).toContain("ADD CONSTRAINT uq_platillo_nombre UNIQUE (nombre)");
    expect(sql).toContain("DO $$");
  });
});
