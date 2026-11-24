import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/pool.js", () => ({
  pool: { query: vi.fn(), connect: vi.fn() },
}));

vi.mock("./paymentService.js", () => ({
  createPayment: vi.fn(),
}));

vi.mock("../config/env.js", () => ({
  env: {
    CUTOFF_TIME: "23:59",
    TZ: "America/Mexico_City",
  },
}));

import { pool } from "../db/pool.js";
import { createPayment } from "./paymentService.js";
import { createCounterOrder, createOrder } from "./orderService.js";

const CLAVE = "3b241101-e2bb-4255-8caf-4136c566a962";

const queryMock = vi.mocked(pool.query);
const connectMock = vi.mocked(pool.connect);
const createPaymentMock = vi.mocked(createPayment);

interface RespuestaFalsa {
  rows?: unknown[];
  rowCount?: number;
}

/** Cliente de transacción falso: devuelve las respuestas en orden de llamada. */
function mockClient(queries: RespuestaFalsa[]) {
  const client = { query: vi.fn(), release: vi.fn() };
  let call = 0;
  client.query.mockImplementation(async () => {
    const result = queries[Math.min(call, queries.length - 1)];
    call += 1;
    return { rows: result?.rows ?? [], rowCount: result?.rowCount ?? 0 };
  });
  return client;
}

function claveNoRegistrada() {
  queryMock.mockResolvedValueOnce({ rows: [], rowCount: 0 } as never);
}

function menuDisponible() {
  queryMock.mockResolvedValueOnce({
    rows: [{ id: 42, nombre: "Gordita de chicharrón", precio: "35.00", disponible: true }],
    rowCount: 1,
  } as never);
}

function claveRegistrada(pedido: object) {
  queryMock.mockResolvedValueOnce({ rows: [pedido], rowCount: 1 } as never);
}

/** Secuencia de un pedido de mostrador creado por primera vez con clave. */
function clientePrimeraCreacion() {
  return mockClient([
    { rows: [], rowCount: 0 }, // BEGIN
    { rows: [{ id: 2 }] }, // estado Pagado
    { rows: [{ seq: 1 }] }, // COUNT(*) + 1
    { rows: [], rowCount: 1 }, // INSERT pedido
    { rows: [{ id: 15 }] }, // SELECT id por numero
    { rows: [], rowCount: 1 }, // registrarClave (UPDATE)
    { rows: [], rowCount: 1 }, // INSERT detalle
    { rows: [], rowCount: 1 }, // INSERT pago
    { rows: [], rowCount: 1 }, // INSERT historial
    { rows: [], rowCount: 1 }, // COMMIT
  ]);
}

const pedidoMostrador = {
  id: 15,
  numero: "MOS-20261123-0001",
  tipo: "mostrador",
  estado: "Pagado",
  total: "70.00",
  fechaRecoleccion: null,
  referenciaPago: null,
};

const pedidoAnticipado = {
  id: 9,
  numero: "PED-20261123-0001",
  tipo: "anticipado",
  estado: "Pendiente",
  total: "70.00",
  fechaRecoleccion: "2026-11-24T11:30:00",
  referenciaPago: "pay_sandbox_abc123",
};

describe("orderService idempotencia", () => {
  beforeEach(() => {
    queryMock.mockReset();
    connectMock.mockReset();
    createPaymentMock.mockReset();
    createPaymentMock.mockResolvedValue({ reference: "pay_sandbox_nuevo", status: "pending" });
  });

  it("createCounterOrder con clave ya registrada devuelve el mismo folio sin insertar", async () => {
    claveRegistrada(pedidoMostrador);

    const resultado = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      "Cliente",
      CLAVE,
    );

    expect(resultado.order.numero).toBe("MOS-20261123-0001");
    expect(resultado.order.estado).toBe("Pagado");
    expect(resultado.order.total).toBe("70.00");
    expect(resultado.reutilizado).toBe(true);
    expect(connectMock).not.toHaveBeenCalled();
    expect(queryMock).toHaveBeenCalledTimes(1);
  });

  it("createOrder con clave ya registrada devuelve el folio existente y no crea otro pago", async () => {
    claveRegistrada(pedidoAnticipado);

    const resultado = await createOrder(7, [{ menuDiaId: 42, cantidad: 2 }], CLAVE);

    expect(resultado.order.numero).toBe("PED-20261123-0001");
    expect(resultado.order.estado).toBe("Pendiente");
    expect(resultado.order.fechaRecoleccion).toBe("2026-11-24T11:30:00");
    expect(resultado.payment.reference).toBe("pay_sandbox_abc123");
    expect(resultado.payment.status).toBe("pending");
    expect(resultado.reutilizado).toBe(true);
    expect(createPaymentMock).not.toHaveBeenCalled();
    expect(connectMock).not.toHaveBeenCalled();
  });

  it("reintento sin pago no fabrica una referencia", async () => {
    claveRegistrada({
      ...pedidoAnticipado,
      id: 17,
      numero: "PED-20261123-0002",
      referenciaPago: null,
    });

    const resultado = await createOrder(7, [{ menuDiaId: 42, cantidad: 2 }], CLAVE);

    expect(resultado.payment).toEqual({ reference: "", status: "sin_pago" });
    expect(JSON.stringify(resultado)).not.toContain("reutilizado-");
    expect(createPaymentMock).not.toHaveBeenCalled();
  });

  it("reintento con el menú cambiado devuelve el pedido con su estado actual", async () => {
    claveRegistrada({ ...pedidoMostrador, estado: "En preparación" });

    const resultado = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    expect(resultado.order.numero).toBe("MOS-20261123-0001");
    expect(resultado.order.estado).toBe("En preparación");
    expect(resultado.reutilizado).toBe(true);
    // No se consultó el menú: la clave se resuelve antes de validar los items.
    expect(queryMock).toHaveBeenCalledTimes(1);
  });

  it("primera creación con clave registra la clave y devuelve un folio nuevo", async () => {
    claveNoRegistrada();
    menuDisponible();
    const client = clientePrimeraCreacion();
    connectMock.mockResolvedValue(client as never);

    const resultado = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    expect(resultado.reutilizado).toBe(false);
    expect(resultado.order.numero).toMatch(/^MOS-\d{8}-0001$/);
    const sqls = client.query.mock.calls.map((llamada) => llamada[0] as string);
    expect(sqls.some((sql) => sql.includes("UPDATE pedido SET clave_idempotencia"))).toBe(true);
    expect(sqls).toContain("COMMIT");
  });

  it("dos llamadas con la misma clave devuelven el mismo folio (reintento)", async () => {
    claveNoRegistrada();
    menuDisponible();
    const primera = clientePrimeraCreacion();
    connectMock.mockResolvedValueOnce(primera as never);

    const primero = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    // El folio depende de la fecha de servicio; se registra el folio real
    // generado en la primera llamada para que la prueba no dependa del día.
    claveRegistrada({ ...pedidoMostrador, numero: primero.order.numero });

    const segundo = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    expect(segundo.order.numero).toBe(primero.order.numero);
    expect(segundo.reutilizado).toBe(true);
    expect(connectMock).toHaveBeenCalledTimes(1);
    expect(createPaymentMock).not.toHaveBeenCalled();
  });

  it("colisión concurrente de clave devuelve el pedido ganador sin duplicar", async () => {
    claveNoRegistrada();
    menuDisponible();
    const respuestas = [
      { rows: [], rowCount: 0 }, // 1. BEGIN
      { rows: [{ id: 2 }] }, // 2. estado Pagado
      { rows: [{ seq: 1 }] }, // 3. COUNT
      { rows: [], rowCount: 1 }, // 4. INSERT pedido
      { rows: [{ id: 99 }] }, // 5. SELECT id por numero
    ];
    const client = { query: vi.fn(), release: vi.fn() };
    let llamada = 0;
    client.query.mockImplementation(async () => {
      llamada += 1;
      if (llamada === 6) {
        throw Object.assign(new Error("clave duplicada"), { code: "23505" });
      }
      if (llamada === 7) return { rows: [], rowCount: 1 }; // ROLLBACK
      const respuesta = respuestas[llamada - 1];
      return { rows: respuesta.rows, rowCount: respuesta.rowCount ?? 0 };
    });
    connectMock.mockResolvedValue(client as never);

    // Después del ROLLBACK, la búsqueda de reconciliación usa pool.query.
    claveRegistrada(pedidoMostrador);

    const resultado = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    expect(resultado.order.numero).toBe("MOS-20261123-0001");
    expect(resultado.reutilizado).toBe(true);
    const sqls = client.query.mock.calls.map((llamada) => llamada[0] as string);
    expect(sqls).toContain("ROLLBACK");
    expect(sqls.some((sql) => sql.includes("INSERT INTO pedido_detalle"))).toBe(false);
  });

  it("reintento interrumpido tras guardar devuelve el mismo folio sin duplicar", async () => {
    claveNoRegistrada();
    menuDisponible();
    const primeraCreacion = clientePrimeraCreacion();
    const client = { query: vi.fn(), release: vi.fn() };
    let llamada = 0;
    client.query.mockImplementation(async (...args: unknown[]) => {
      llamada += 1;
      const resultado = await primeraCreacion.query(args[0]);
      if (llamada === 10) {
        // El COMMIT ya ocurrió en la API, pero la respuesta se pierde en la red.
        throw new TypeError("fetch failed: respuesta perdida");
      }
      return resultado;
    });
    connectMock.mockResolvedValueOnce(client as never);

    await expect(
      createCounterOrder(
        4,
        [{ menuDiaId: 42, cantidad: 2 }],
        "100.00",
        undefined,
        CLAVE,
      ),
    ).rejects.toBeInstanceOf(TypeError);

    // El reintento usa la MISMA clave: el backend resuelve por idempotencia.
    claveRegistrada(pedidoMostrador);
    const reintentado = await createCounterOrder(
      4,
      [{ menuDiaId: 42, cantidad: 2 }],
      "100.00",
      undefined,
      CLAVE,
    );

    expect(reintentado.order.numero).toBe("MOS-20261123-0001");
    expect(reintentado.reutilizado).toBe(true);
    expect(connectMock).toHaveBeenCalledTimes(1, "el reintento no abre otra transacción");
    const sqls = client.query.mock.calls.map(([sql]) => String(sql));
    expect(sqls.filter((sql) => /INSERT INTO pedido\b/.test(sql))).toHaveLength(1);
  });
});
