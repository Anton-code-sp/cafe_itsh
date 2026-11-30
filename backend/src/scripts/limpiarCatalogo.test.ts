import { describe, expect, it, vi } from "vitest";
import { limpiarCatalogo } from "../../scripts/limpiarCatalogo.mjs";

describe("limpiarCatalogo", () => {
  it("consolida duplicados en una transacción y devuelve cuántos borró", async () => {
    const query = vi.fn().mockResolvedValue({ rows: [], rowCount: 54 });

    const resultado = await limpiarCatalogo(query);

    expect(resultado).toEqual({ eliminados: 54 });
    expect(query).toHaveBeenCalledTimes(5);
    const sql = query.mock.calls.map((llamada) => llamada[0] as string);
    expect(sql[0]).toBe("BEGIN");
    expect(sql[1]).toContain("DELETE FROM menu_dia");
    expect(sql[2]).toContain("UPDATE menu_dia md SET platillo_id");
    expect(sql[3]).toContain("DELETE FROM platillo");
    expect(sql.every((sentencia) => sentencia.includes("MIN(id)") || sentencia === "BEGIN" || sentencia === "COMMIT")).toBe(true);
    expect(sql[4]).toBe("COMMIT");
  });

  it("rollback ante error sin dejar la base a medias", async () => {
    const query = vi
      .fn()
      .mockResolvedValueOnce({ rows: [] })
      .mockRejectedValueOnce(new Error("fallo"));

    await expect(limpiarCatalogo(query)).rejects.toThrow("fallo");
    const sql = query.mock.calls.map((llamada) => llamada[0] as string);
    expect(sql).toContain("ROLLBACK");
    expect(sql).not.toContain("COMMIT");
  });
});
