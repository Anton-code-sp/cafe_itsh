import { describe, expect, it, vi } from "vitest";
import { ApiError } from "../errors.js";
import { reenviarOperacion } from "./syncService.js";

/**
 * US3 / T031. El escenario que más miedo daba al cajero: la respuesta de la API
 * se pierde después de que el pedido ya se guardó. El reintento debe usar la
 * MISMA clave de idempotencia y devolver el pedido original, sin crear otro.
 */
describe("syncService — reintento interrumpido sin duplicado", () => {
  it("reanuda con la misma clave y no registra dos veces un pedido ya enviado", async () => {
    const clave = "3b241101-e2bb-4255-8caf-4136c566a962";
    const pedido = { numero: "MOS-20261123-A1B2", reutilizado: false };
    const registrados: Array<{ clave: string; numero: string }> = [];
    const clavesUsadas: string[] = [];

    const enviar = vi.fn(async (claveUsada: string) => {
      clavesUsadas.push(claveUsada);
      if (registrados.length === 0) {
        // La API guardó el pedido, pero la respuesta se perdió en el camino.
        registrados.push({ clave: claveUsada, numero: pedido.numero });
        throw new TypeError("fetch failed: conexión interrumpida");
      }
      return { ...pedido, reutilizado: true };
    });

    const resultado = await reenviarOperacion(
      { claveIdempotencia: clave, tipo: "pedido_mostrador" },
      enviar,
      { intentos: 3, esperaMs: 0 },
    );

    expect(resultado.estado).toBe("sincronizado");
    expect(resultado.folio).toBe("MOS-20261123-A1B2");
    expect(resultado.intentos).toBe(2);
    expect(clavesUsadas).toEqual([clave, clave]);
    expect(registrados).toHaveLength(1);
    expect(registrados[0].numero).toBe(pedido.numero);
  });

  it("permanece en la cola cuando el envío sigue fallando y no pierde la operación", async () => {
    const clave = "8e0f43b1-2da4-4a0e-9b7d-31c0e7a5d6f2";
    const enviar = vi.fn(async () => {
      throw new TypeError("fetch failed: sin conexión");
    });

    const resultado = await reenviarOperacion(
      { claveIdempotencia: clave, tipo: "pedido_mostrador" },
      enviar,
      { intentos: 3, esperaMs: 0 },
    );

    expect(resultado.estado).toBe("en_cola");
    expect(resultado.intentos).toBe(3);
    expect(resultado.folio).toBeNull();
    expect(enviar).toHaveBeenCalledTimes(3);
    expect(enviar.mock.calls.every(([usada]) => usada === clave)).toBe(true);
    expect(resultado.mensaje).not.toMatch(/fetch failed|TypeError|stack/i);
  });

  it("anuncia el conflicto sin volver a enviar la operación", async () => {
    const enviar = vi.fn(async () => {
      throw new ApiError(409, "Ese platillo ya está publicado en esa fecha");
    });

    const resultado = await reenviarOperacion(
      { claveIdempotencia: "clave-menu", tipo: "cambio_menu" },
      enviar,
      { intentos: 3, esperaMs: 0 },
    );

    expect(resultado.estado).toBe("conflicto");
    expect(resultado.intentos).toBe(1);
    expect(resultado.mensaje).toContain("Ese platillo ya está publicado en esa fecha");
    expect(resultado.mensaje).toContain("No se sobrescribió");
    expect(enviar).toHaveBeenCalledTimes(1);
  });
});
