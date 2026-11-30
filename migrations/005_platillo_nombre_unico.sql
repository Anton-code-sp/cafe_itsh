-- ============================================================
-- Migración 005 — Evita que el seed du platillo duplicados.
-- `002_seed_inicial.sql` usa ON CONFLICT DO NOTHING, pero sin una
-- restricción única sobre `platillo.nombre` no hay conflicto posible
-- y cada despliegue volvía a insertar los 8 platillos de ejemplo.
-- ============================================================

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'uq_platillo_nombre'
  ) THEN
    ALTER TABLE platillo
      ADD CONSTRAINT uq_platillo_nombre UNIQUE (nombre);
  END IF;
END $$;
