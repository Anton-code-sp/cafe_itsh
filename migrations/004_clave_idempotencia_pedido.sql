-- ============================================================
-- Migración 004 — Sprint 009 (escritorio offline-first)
-- Añade la clave de idempotencia al pedido: un reintento de la
-- cola offline con la misma clave devuelve el pedido ya creado
-- en lugar de duplicarlo (specs/009, contrato "Clave de
-- idempotencia" y research R "Identidad de pedidos y duplicados").
-- ============================================================

ALTER TABLE pedido
  ADD COLUMN IF NOT EXISTS clave_idempotencia TEXT;

-- Índice parcial: los pedidos anteriores a esta migración quedan
-- con NULL y PostgreSQL permite muchos NULL en un índice único.
CREATE UNIQUE INDEX IF NOT EXISTS uq_pedido_clave_idempotencia
  ON pedido (clave_idempotencia)
 WHERE clave_idempotencia IS NOT NULL;

COMMENT ON COLUMN pedido.clave_idempotencia IS
  'UUID generado en el cliente para que el reintento de una operación devuelva el mismo pedido';
