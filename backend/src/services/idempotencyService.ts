import { pool } from "../db/pool.js";

/**
 * Idempotencia de creación de pedidos (specs/009, research R5 y contrato
 * "Clave de idempotencia"). La clave UUID la genera la cola local del
 * escritorio; si ya está registrada, el servicio de pedidos devuelve el pedido
 * existente en vez de insertar otro.
 *
 * Las consultas aceptan tanto el pool como el cliente de una transacción para
 * que la búsqueda y el registro queden dentro del mismo BEGIN/COMMIT.
 */

export interface Consultador {
  query(
    sql: string,
    params?: unknown[],
  ): Promise<{ rows: unknown[]; rowCount?: number | null }>;
}

export interface PedidoPorClave {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  total: string;
  fechaRecoleccion: string | null;
  referenciaPago: string | null;
}

interface FilaPedidoPorClave {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  total: string;
  fecha_recoleccion?: string | null;
  fechaRecoleccion?: string | null;
  referencia_pago?: string | null;
  referenciaPago?: string | null;
}

/** Código de PostgreSQL para violación de UNIQUE (colisión de claves). */
export function esConflictoDeClave(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    (error as { code?: unknown }).code === "23505"
  );
}

/** Devuelve el pedido ya creado con esa clave, o null si aún no existe. */
export async function buscarPedidoPorClave(
  clave: string,
  consultador: Consultador = pool,
): Promise<PedidoPorClave | null> {
  const { rows } = await consultador.query(
    `SELECT p.id, p.numero, p.tipo, ep.nombre AS estado, p.total,
            TO_CHAR(p.fecha_recoleccion, 'YYYY-MM-DD"T"HH24:MI:SS') AS fecha_recoleccion,
            pg.referencia AS referencia_pago
       FROM pedido p
       JOIN estado_pedido ep ON ep.id = p.estado_id
       LEFT JOIN pago pg ON pg.pedido_id = p.id
      WHERE p.clave_idempotencia = $1`,
    [clave],
  );

  const fila = (rows[0] ?? null) as FilaPedidoPorClave | null;
  if (!fila) return null;

  return {
    id: Number(fila.id),
    numero: String(fila.numero),
    tipo: String(fila.tipo),
    estado: String(fila.estado),
    total: String(fila.total),
    fechaRecoleccion: fila.fecha_recoleccion ?? fila.fechaRecoleccion ?? null,
    referenciaPago: fila.referencia_pago ?? fila.referenciaPago ?? null,
  };
}

/**
 * Asocia la clave al pedido recién insertado. Se llama dentro de la misma
 * transacción: el índice UNIQUE de la migración 004 es la última barrera
 * contra dos inserciones concurrentes con la misma clave.
 */
export async function registrarClave(
  clave: string,
  pedidoId: number,
  consultador: Consultador = pool,
): Promise<void> {
  await consultador.query(
    `UPDATE pedido SET clave_idempotencia = $1
      WHERE id = $2 AND clave_idempotencia IS NULL`,
    [clave, pedidoId],
  );
}
