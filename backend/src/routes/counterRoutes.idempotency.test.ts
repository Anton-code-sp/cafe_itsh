import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { Server } from "node:http";
import jwt from "jsonwebtoken";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn(), connect: vi.fn() },
}));

vi.mock("../services/orderService.js", () => ({
  createCounterOrder: vi.fn(),
  listRecentCounterOrders: vi.fn(),
  undoCounterOrder: vi.fn(),
  listReadyForPickup: vi.fn(),
  deliverOrder: vi.fn(),
  cancelReadyOrder: vi.fn(),
}));

import { CABECERA_IDEMPOTENCIA } from "../validations/orderSchemas.js";
import { createApp } from "../app.js";
import { env } from "../config/env.js";
import { createCounterOrder } from "../services/orderService.js";

const createCounterOrderMock = vi.mocked(createCounterOrder);
const CLAVE = "7f9a1c2e-3b4d-4f5a-8e6b-1c2d3e4f5a6b";
const FOLIO = "MOS-20261123-0042";
const body = JSON.stringify({
  items: [{ menuDiaId: 42, cantidad: 2 }],
  montoRecibido: "100.00",
});

let server: Server;
let base: string;

function token(sub: number, rol = "cajero"): string {
  return jwt.sign({ sub, rol, nombre: "Ana" }, env.JWT_SECRET, { expiresIn: "1h" });
}

function pedido(folio: string) {
  return {
    order: { id: 15, numero: folio, tipo: "mostrador", estado: "Pagado", total: "70.00" },
    pago: { metodo: "efectivo", monto: "70.00" },
  };
}

describe("counterRoutes idempotencia (US1, T017)", () => {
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
    createCounterOrderMock.mockReset();
  });

  it("rechaza una X-Idempotency-Key inválida con 400 sin crear el pedido", async () => {
    const res = await fetch(`${base}/api/counter/orders`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token(4)}`,
        [CABECERA_IDEMPOTENCIA]: "clave-que-no-es-uuid",
      },
      body,
    });

    expect(res.status).toBe(400);
    const json = (await res.json()) as { error: string };
    expect(json.error).toContain("X-Idempotency-Key");
    expect(createCounterOrderMock).not.toHaveBeenCalled();
  });

  it("devuelve 200 y el mismo folio al repetir una clave ya registrada", async () => {
    createCounterOrderMock
      .mockResolvedValueOnce({ ...pedido(FOLIO), reutilizado: false })
      .mockResolvedValueOnce({ ...pedido(FOLIO), reutilizado: true });

    const headers = {
      "Content-Type": "application/json",
      Authorization: `Bearer ${token(4)}`,
      [CABECERA_IDEMPOTENCIA]: CLAVE,
    };

    const primera = await fetch(`${base}/api/counter/orders`, {
      method: "POST",
      headers,
      body,
    });
    expect(primera.status).toBe(201);
    const primeraJson = (await primera.json()) as { order: { numero: string }; reutilizado?: boolean };
    expect(primeraJson.order.numero).toBe(FOLIO);
    expect(primeraJson.reutilizado).toBeUndefined();

    const segunda = await fetch(`${base}/api/counter/orders`, {
      method: "POST",
      headers,
      body,
    });
    expect(segunda.status).toBe(200);
    const segundaJson = (await segunda.json()) as { order: { numero: string }; reutilizado?: boolean };
    expect(segundaJson.order.numero).toBe(FOLIO);
    expect(segundaJson.reutilizado).toBeUndefined();

    expect(createCounterOrderMock).toHaveBeenCalledTimes(2);
    expect(createCounterOrderMock.mock.calls[0][4]).toBe(CLAVE);
    expect(createCounterOrderMock.mock.calls[1][4]).toBe(CLAVE);
  });
});
