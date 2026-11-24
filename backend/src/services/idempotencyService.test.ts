import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn(), connect: vi.fn() },
}));

import { pool } from "../db/pool.js";
import { buscarPedidoPorClave, registrarClave } from "./idempotencyService.js";

const CLAVE = "3b241101-e2bb-4255-8caf-4136c566a962";

const queryMock = vi.mocked(pool.query);

interface RespuestaFalsa {
  rows?: unknown[];
  rowCount?: number | null;
}

/** Cliente de transacción falso: devuelve las respuestas en orden de llamada. */
function clienteFalso(respuestas: RespuestaFalsa[]) {
  const client = { query: vi.fn() };
  let llamada = 0;
  client.query.mockImplementation(async () => {
    const respuesta = respuestas[Math.min(llamada, respuestas.length - 1)] ?? {};
    llamada += 1;
    return { rows: respuesta.rows ?? [], rowCount: respuesta.rowCount ?? 0 };
  });
  return client;
}

const pedidoYaCreado = {
  id: 15,
  numero: "MOS-20261123-0001",
  tipo: "mostrador",
  estado: "Pagado",
  total: "70.00",
  fechaRecoleccion: null,
  referenciaPago: null,
};

describe("idempotencyService", () => {
  beforeEach(() => {
    queryMock.mockReset();
  });

  it("busca por clave y devuelve el pedido existente con su folio", async () => {
    const client = clienteFalso([{ rows: [pedidoYaCreado] }]);

    const encontrado = await buscarPedidoPorClave(CLAVE, client);

    expect(encontrado).toMatchObject({
      id: 15,
      numero: "MOS-20261123-0001",
      estado: "Pagado",
      total: "70.00",
    });
    expect(client.query).toHaveBeenCalledTimes(1);
    expect(client.query.mock.calls[0][0]).toContain("clave_idempotencia");
    expect(client.query.mock.calls[0][1]).toEqual([CLAVE]);
  });

  it("clave aún no registrada → null sin lanzar error", async () => {
    const client = clienteFalso([{ rows: [] }]);

    await expect(buscarPedidoPorClave(CLAVE, client)).resolves.toBeNull();
  });

  it("registrarClave asocia la clave al pedido recién creado", async () => {
    const client = clienteFalso([{ rows: [], rowCount: 1 }]);

    await registrarClave(CLAVE, 15, client);

    expect(client.query.mock.calls[0][0]).toContain("UPDATE pedido SET clave_idempotencia");
    expect(client.query.mock.calls[0][1]).toEqual([CLAVE, 15]);
  });

  it("reintento con la misma clave devuelve el mismo pedido sin insertar otro", async () => {
    const client = clienteFalso([
      { rows: [] }, // primera búsqueda: la clave aún no existe
      { rows: [], rowCount: 1 }, // registro de la clave
      { rows: [pedidoYaCreado] }, // búsqueda del reintento
    ]);

    const primero = await buscarPedidoPorClave(CLAVE, client);
    expect(primero).toBeNull();

    await registrarClave(CLAVE, 15, client);
    const reintento = await buscarPedidoPorClave(CLAVE, client);

    expect(reintento).toMatchObject({ id: 15, numero: "MOS-20261123-0001" });
    const sqls = client.query.mock.calls.map((llamada) => llamada[0] as string);
    expect(sqls.some((sql) => sql.includes("INSERT INTO pedido"))).toBe(false);
  });
});
