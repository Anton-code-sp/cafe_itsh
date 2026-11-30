import { useCallback, useEffect, useState } from "react";
import {
  copiarMenuDia,
  esFalloDeRed,
  getDishes,
  getMenuDay,
  updateMenuDayRow,
} from "../../../lib/api";
import { encolarCambioMenu } from "../../../../../desktop/src/lib/cola";
import type { Dish, MenuDayRow } from "../../../lib/api";
import { Button } from "../../../components/ui/button";
import { PublishDishDialog } from "../../../components/menu/PublishDishDialog";

function localDate(dias = 0): string {
  const d = new Date();
  d.setDate(d.getDate() + dias);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function MenuDayPage() {
  const [fecha, setFecha] = useState(localDate());
  const [rows, setRows] = useState<MenuDayRow[]>([]);
  const [dishes, setDishes] = useState<Dish[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [publishOpen, setPublishOpen] = useState(false);
  const [fechaOrigen, setFechaOrigen] = useState(localDate());
  const [fechaDestino, setFechaDestino] = useState(localDate(1));
  const [copiando, setCopiando] = useState(false);
  const [avisoCopia, setAvisoCopia] = useState<string | null>(null);

  const load = useCallback(() => {
    getMenuDay(fecha)
      .then((data) => {
        setRows(data.items);
        setError(null);
      })
      .catch((err: unknown) => {
        setError(err instanceof Error ? err.message : "Error al cargar el menú");
      })
      .finally(() => setLoading(false));
  }, [fecha]);

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    getDishes()
      .then((data) => setDishes(data.dishes))
      .catch(() => setDishes([]));
  }, []);

  async function patchRow(id: number, changes: { precio?: number; disponible?: boolean; especial?: boolean }) {
    try {
      await updateMenuDayRow(id, changes);
      setError(null);
      load();
    } catch (err) {
      if (esFalloDeRed(err)) {
        // Important 7: antes no había productor de `cambio_menu` y el
        // sincronizador apuntaba a un endpoint inexistente.
        try {
          const nombre = rows.find((r) => r.id === id)?.nombre ?? `fila #${id}`;
          await encolarCambioMenu(id, nombre, changes);
          setError("Cambio guardado sin conexión; se enviará al reconectar.");
        } catch {
          setError("No se pudo guardar el cambio en la cola local");
        }
        return;
      }
      setError(err instanceof Error ? err.message : "Error al actualizar la fila");
      load();
    }
  }

  async function repetirMenu() {
    setAvisoCopia(null);
    setCopiando(true);
    try {
      const { copiados, omitidos } = await copiarMenuDia(fechaOrigen, fechaDestino);
      setError(null);
      setAvisoCopia(`${copiados} copiados, ${omitidos} ya existentes.`);
      if (fechaDestino === fecha) load();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo repetir el menú");
    } finally {
      setCopiando(false);
    }
  }

  function savePrecio(id: number, valor: string) {
    const num = Number(valor);
    if (valor === "" || Number.isNaN(num) || num < 0) {
      setError("El precio debe ser un número mayor o igual a 0");
      load();
      return;
    }
    const actual = rows.find((r) => r.id === id);
    if (actual && Number(actual.precio) !== num) {
      void patchRow(id, { precio: num });
    }
  }

  return (
    <section>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <h1 className="font-display text-headline-md text-on-surface">Menú del día</h1>
        <div className="flex items-center gap-3">
          <label className="text-sm font-medium" htmlFor="md-fecha">
            Fecha
          </label>
          <input
            id="md-fecha"
            type="date"
            value={fecha}
            onChange={(e) => setFecha(e.target.value || localDate())}
            className="h-10 rounded-md border border-outline bg-white px-3 text-sm focus:border-primary focus:ring-2 focus:ring-primary/25 focus:outline-none"
          />
          <Button onClick={() => setPublishOpen(true)}>Publicar platillo</Button>
        </div>
      </div>

      <div className="mb-4 flex flex-wrap items-end gap-3 rounded-lg border border-outline-variant bg-surface-container-low p-3">
        <div className="flex flex-col gap-1">
          <label className="text-sm font-medium" htmlFor="md-origen">
            Repetir desde
          </label>
          <input
            id="md-origen"
            type="date"
            value={fechaOrigen}
            onChange={(e) => setFechaOrigen(e.target.value)}
            className="h-11 rounded-md border border-outline bg-white px-3 text-sm focus:border-primary focus:ring-2 focus:ring-primary/25 focus:outline-none"
          />
        </div>
        <div className="flex flex-col gap-1">
          <label className="text-sm font-medium" htmlFor="md-destino">
            Copiar a
          </label>
          <input
            id="md-destino"
            type="date"
            value={fechaDestino}
            onChange={(e) => setFechaDestino(e.target.value)}
            className="h-11 rounded-md border border-outline bg-white px-3 text-sm focus:border-primary focus:ring-2 focus:ring-primary/25 focus:outline-none"
          />
        </div>
        <Button
          variant="secondary"
          onClick={() => void repetirMenu()}
          disabled={copiando}
          className="min-h-11"
        >
          {copiando ? "Copiando…" : "Repetir menú"}
        </Button>
      </div>

      {error && (
        <p
          role="alert"
          className="mb-4 rounded-md bg-error-container p-3 text-sm text-on-error-container"
        >
          {error}
        </p>
      )}

      {avisoCopia && (
        <p
          role="status"
          className="mb-4 rounded-md bg-primary-container p-3 text-sm text-on-primary-container"
        >
          {avisoCopia}
        </p>
      )}

      {loading ? (
        <p className="text-sm text-on-surface-variant">Cargando menú…</p>
      ) : (
        <div className="overflow-hidden rounded-lg border border-outline-variant bg-white">
          <table className="w-full text-left text-sm">
            <thead className="bg-surface-container text-on-surface-variant">
              <tr>
                <th className="px-4 py-3">Platillo</th>
                <th className="px-4 py-3">Precio</th>
                <th className="px-4 py-3">Disponible</th>
                <th className="px-4 py-3">Especial</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id} className="border-t border-surface-container">
                  <td className="px-4 py-3">
                    <span className="font-medium">{r.nombre}</span>
                    {!r.disponible_en_catalogo && (
                      <span className="ml-2 rounded-full bg-error-container px-2 py-0.5 text-xs font-semibold text-on-error-container">
                        fuera de catálogo
                      </span>
                    )}
                  </td>
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-2">
                      <span className="text-outline">$</span>
                      <input
                        type="number"
                        min={0}
                        step="0.5"
                        defaultValue={r.precio}
                        onBlur={(e) => savePrecio(r.id, e.target.value)}
                        aria-label={`Precio de ${r.nombre}`}
                        className="h-9 w-24 rounded-md border border-outline bg-white px-2 text-sm focus:border-primary focus:ring-2 focus:ring-primary/25 focus:outline-none"
                      />
                    </div>
                  </td>
                  <td className="px-4 py-3">
                    <button
                      role="switch"
                      aria-checked={r.disponible}
                      onClick={() => patchRow(r.id, { disponible: !r.disponible })}
                      aria-label={`Disponible: ${r.nombre}`}
                      className={`relative h-6 w-11 rounded-full transition-colors ${
                        r.disponible ? "bg-primary" : "bg-surface-dim"
                      }`}
                    >
                      <span
                        className={`absolute top-0.5 h-5 w-5 rounded-full bg-white transition-all ${
                          r.disponible ? "left-5" : "left-0.5"
                        }`}
                      />
                    </button>
                  </td>
                  <td className="px-4 py-3">
                    <button
                      role="switch"
                      aria-checked={r.especial}
                      onClick={() => patchRow(r.id, { especial: !r.especial })}
                      aria-label={`Especial: ${r.nombre}`}
                      className={`relative h-6 w-11 rounded-full transition-colors ${
                        r.especial ? "bg-tertiary" : "bg-surface-dim"
                      }`}
                    >
                      <span
                        className={`absolute top-0.5 h-5 w-5 rounded-full bg-white transition-all ${
                          r.especial ? "left-5" : "left-0.5"
                        }`}
                      />
                    </button>
                  </td>
                </tr>
              ))}
              {rows.length === 0 && (
                <tr>
                  <td colSpan={4} className="px-4 py-8 text-center text-on-surface-variant">
                    No hay platillos publicados para esta fecha.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {publishOpen && (
        <PublishDishDialog
          dishes={dishes}
          fecha={fecha}
          onClose={() => setPublishOpen(false)}
          onSaved={() => {
            setPublishOpen(false);
            load();
          }}
        />
      )}
    </section>
  );
}
