import { describe, expect, it } from "vitest";
import { createCounterOrderSchema } from "./orderSchemas.js";

/**
 * Contrato entre la cola offline y la API (Critical 2). Estos literales son el
 * JSON exacto que produce `desktop/src-tauri/src/sync.rs::cuerpo_counter_order`
 * a partir del payload guardado por `cola.ts`. Si el mapping Rust cambia, este
 * test debe actualizarse con él.
 */
describe("cuerpo que la cola offline envía a POST /api/counter/orders", () => {
  const mapeado = {
    items: [
      { menuDiaId: 12, cantidad: 2 },
      { menuDiaId: 7, cantidad: 1 },
    ],
    montoRecibido: "100.00",
  };

  it("acepta el JSON mapeado con montoRecibido decimal y sin clienteNombre", () => {
    const resultado = createCounterOrderSchema.safeParse(mapeado);
    expect(resultado.success).toBe(true);
    if (resultado.success) {
      expect(resultado.data.montoRecibido).toBe(100);
      expect(resultado.data.clienteNombre).toBeUndefined();
      expect(resultado.data.items).toEqual(mapeado.items);
    }
  });

  it("acepta un nombre de cliente recortado y montos con centavos", () => {
    const resultado = createCounterOrderSchema.safeParse({
      items: [{ menuDiaId: 3, cantidad: 1 }],
      montoRecibido: "50.50",
      clienteNombre: "Ana",
    });
    expect(resultado.success).toBe(true);
    if (resultado.success) expect(resultado.data.montoRecibido).toBe(50.5);
  });

  it("rechaza el payload crudo de la cola con montoRecibidoCentavos y clienteNombre null", () => {
    const crudo = {
      folioLocal: "MOS-20261123-AB12",
      items: [
        { menuDiaId: 12, cantidad: 2, nombre: "Café", precioCentavos: 3500 },
      ],
      totalCentavos: 7000,
      montoRecibidoCentavos: 10000,
      clienteNombre: null,
      registradoEn: "2026-11-23T10:00:00Z",
    };
    const resultado = createCounterOrderSchema.safeParse(crudo);
    expect(resultado.success).toBe(false);
    if (!resultado.success) {
      const mensaje = resultado.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`).join("; ");
      expect(mensaje).toMatch(/montoRecibido/);
    }
  });

  it("sigue rechazando un monto recibido cero o negativo", () => {
    for (const montoRecibido of ["0.00", "-1.00", 0]) {
      expect(
        createCounterOrderSchema.safeParse({ items: mapeado.items, montoRecibido }).success,
      ).toBe(false);
    }
  });
});
