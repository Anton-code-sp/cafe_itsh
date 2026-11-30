#!/usr/bin/env node
// Limpieza puntual del catálogo: conserva el menor id de cada nombre de
// platillo, reasigna las referencias del menú y borra los duplicados.
// Se ejecuta dentro de Railway (red privada) mediante un comando temporal.

const KEEPER = `(SELECT nombre, MIN(id) AS id FROM platillo GROUP BY nombre)`;

export async function limpiarCatalogo(query) {
  await query("BEGIN");
  try {
    // Si el día ya tiene el platillo canónico, descartamos la fila duplicada.
    await query(`
      DELETE FROM menu_dia md
      USING platillo p, ${KEEPER} k
      WHERE md.platillo_id = p.id
        AND p.nombre = k.nombre
        AND p.id <> k.id
        AND EXISTS (
          SELECT 1 FROM menu_dia m2
          WHERE m2.fecha = md.fecha AND m2.platillo_id = k.id
        )
    `);

    // Las referencias restantes apuntan al id canónico.
    await query(`
      UPDATE menu_dia md SET platillo_id = k.id
      FROM platillo p, ${KEEPER} k
      WHERE md.platillo_id = p.id
        AND p.nombre = k.nombre
        AND p.id <> k.id
    `);

    const { rowCount } = await query(`
      DELETE FROM platillo p
      USING ${KEEPER} k
      WHERE p.nombre = k.nombre AND p.id <> k.id
    `);

    await query("COMMIT");
    return { eliminados: rowCount ?? 0 };
  } catch (error) {
    await query("ROLLBACK");
    throw error;
  }
}

const esPrincipal = process.argv[1]?.includes("limpiarCatalogo");
if (esPrincipal) {
  const [{ default: pg }, { env }] = await Promise.all([
    import("pg"),
    import("../dist/config/env.js"),
  ]);
  const client = new pg.Client({ connectionString: env.DATABASE_URL });
  await client.connect();
  try {
    const resultado = await limpiarCatalogo((sql, params) => client.query(sql, params));
    console.log(`[catalogo] duplicados eliminados: ${resultado.eliminados}`);
  } finally {
    await client.end();
  }
}
