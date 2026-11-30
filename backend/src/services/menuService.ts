import { pool } from "../db/pool.js";
import { badRequest, conflict, notFound } from "../errors.js";

export interface MenuItem {
  id: number;
  nombre: string;
  categoria: string | null;
  descripcion: string | null;
  precio: string;
  disponible: boolean;
  especial: boolean;
}

export interface MenuByDate {
  fecha: string;
  items: MenuItem[];
}

export async function getMenuByDate(fecha?: string): Promise<MenuByDate> {
  const value = fecha ?? null;

  const { rows: fechaRows } = await pool.query<{ fecha: string }>(
    `SELECT TO_CHAR(COALESCE($1::date, CURRENT_DATE), 'YYYY-MM-DD') AS fecha`,
    [value],
  );

  const { rows } = await pool.query<MenuItem>(
    `SELECT md.id, p.nombre, p.categoria, p.descripcion,
            md.precio, md.disponible, md.especial
       FROM menu_dia md
       JOIN platillo p ON p.id = md.platillo_id
      WHERE md.fecha = COALESCE($1::date, CURRENT_DATE)
        AND p.activo = TRUE
      ORDER BY md.especial DESC, p.categoria, p.nombre`,
    [value],
  );

  return { fecha: fechaRows[0].fecha, items: rows };
}

export interface MenuDayRow {
  id: number;
  nombre: string;
  precio: string;
  disponible: boolean;
  especial: boolean;
  disponible_en_catalogo: boolean;
}

/** Acepta sólo fechas ISO reales (rechaza, p. ej., 2026-02-30). */
function esFechaIsoValida(valor: string): boolean {
  if (typeof valor !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(valor)) return false;
  const [anio, mes, dia] = valor.split("-").map(Number);
  const fecha = new Date(Date.UTC(anio, mes - 1, dia));
  return (
    fecha.getUTCFullYear() === anio &&
    fecha.getUTCMonth() === mes - 1 &&
    fecha.getUTCDate() === dia
  );
}

/**
 * Repite el menú de una fecha en otra sin borrar lo ya publicado en el destino:
 * `ON CONFLICT DO NOTHING` conserva los platillos existentes. Cuenta el origen
 * y los insertados en una sola sentencia atómica, así `omitidos` no puede
 * desfasarse si otra escritura toca la fecha origen entre dos consultas.
 */
export async function copiarMenuDia(
  fechaOrigen: string,
  fechaDestino: string,
): Promise<{ copiados: number; omitidos: number }> {
  if (!esFechaIsoValida(fechaOrigen) || !esFechaIsoValida(fechaDestino)) {
    throw badRequest("Las fechas deben ser válidas y tener el formato YYYY-MM-DD");
  }
  if (fechaOrigen === fechaDestino) {
    throw badRequest("La fecha origen y la fecha destino deben ser distintas");
  }

  const { rows } = await pool.query<{ total: number | string; copiados: number | string }>(
    `WITH origen AS (
       SELECT platillo_id, precio, disponible, especial
         FROM menu_dia
        WHERE fecha = $1
     ),
     insertados AS (
       INSERT INTO menu_dia (fecha, platillo_id, precio, disponible, especial)
       SELECT $2, platillo_id, precio, disponible, especial FROM origen
       ON CONFLICT (fecha, platillo_id) DO NOTHING
       RETURNING 1
     )
     SELECT (SELECT COUNT(*) FROM origen) AS total,
            (SELECT COUNT(*) FROM insertados) AS copiados`,
    [fechaOrigen, fechaDestino],
  );

  const total = Number(rows[0]?.total ?? 0);
  const copiados = Number(rows[0]?.copiados ?? 0);
  return { copiados, omitidos: Math.max(0, total - copiados) };
}

/**Elimina todas las filas publicadas en una fecha (limpieza administrativa). */
export async function eliminarMenuPorFecha(fecha: string): Promise<{ eliminadas: number }> {
  if (!fecha || !esFechaIsoValida(fecha)) {
    throw badRequest("La fecha debe ser válida y tener el formato YYYY-MM-DD");
  }
  const { rowCount } = await pool.query(`DELETE FROM menu_dia WHERE fecha = $1`, [fecha]);
  return { eliminadas: rowCount ?? 0 };
}

export async function getMenuDayAdmin(
  fecha?: string,
): Promise<{ fecha: string; items: MenuDayRow[] }> {
  const value = fecha ?? null;

  const { rows: fechaRows } = await pool.query<{ fecha: string }>(
    `SELECT TO_CHAR(COALESCE($1::date, CURRENT_DATE), 'YYYY-MM-DD') AS fecha`,
    [value],
  );

  const { rows } = await pool.query<MenuDayRow>(
    `SELECT md.id, p.nombre, md.precio, md.disponible, md.especial,
            p.activo AS disponible_en_catalogo
       FROM menu_dia md
       JOIN platillo p ON p.id = md.platillo_id
      WHERE md.fecha = COALESCE($1::date, CURRENT_DATE)
      ORDER BY md.especial DESC, p.categoria, p.nombre`,
    [value],
  );

  return { fecha: fechaRows[0].fecha, items: rows };
}

async function getMenuDayRow(id: number): Promise<MenuDayRow> {
  const { rows } = await pool.query<MenuDayRow>(
    `SELECT md.id, p.nombre, md.precio, md.disponible, md.especial,
            p.activo AS disponible_en_catalogo
       FROM menu_dia md
       JOIN platillo p ON p.id = md.platillo_id
      WHERE md.id = $1`,
    [id],
  );
  if (!rows[0]) throw notFound("Fila del menú no encontrada");
  return rows[0];
}

export async function publishMenuDay(
  fecha: string,
  platilloId: number,
  precio: number,
  especial: boolean,
): Promise<MenuDayRow> {
  if (precio < 0) throw badRequest("El precio no puede ser negativo");

  const { rows, rowCount } = await pool.query<{ id: number }>(
    `INSERT INTO menu_dia (fecha, platillo_id, precio, disponible, especial)
     VALUES ($1, $2, $3, TRUE, $4)
     ON CONFLICT (fecha, platillo_id) DO NOTHING
     RETURNING id`,
    [fecha, platilloId, precio, especial],
  );

  if (rowCount === 0 || !rows[0]) {
    throw conflict("Ese platillo ya está publicado en esa fecha");
  }

  return getMenuDayRow(rows[0].id);
}

export async function updateMenuDayRow(
  id: number,
  changes: { precio?: number; disponible?: boolean; especial?: boolean },
): Promise<MenuDayRow> {
  const sets: string[] = [];
  const values: unknown[] = [];
  let i = 1;

  if (changes.precio !== undefined) {
    if (changes.precio < 0) throw badRequest("El precio no puede ser negativo");
    sets.push(`precio = $${i++}`);
    values.push(changes.precio);
  }
  if (changes.disponible !== undefined) {
    sets.push(`disponible = $${i++}`);
    values.push(changes.disponible);
  }
  if (changes.especial !== undefined) {
    sets.push(`especial = $${i++}`);
    values.push(changes.especial);
  }

  if (sets.length === 0) throw badRequest("Debe indicar al menos un campo a actualizar");

  values.push(id);

  const { rowCount } = await pool.query(
    `UPDATE menu_dia SET ${sets.join(", ")} WHERE id = $${i}`,
    values,
  );

  if (rowCount === 0) throw notFound("Fila del menú no encontrada");
  return getMenuDayRow(id);
}
