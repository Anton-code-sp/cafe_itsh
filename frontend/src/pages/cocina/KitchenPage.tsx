import { useCallback, useEffect, useRef, useState } from "react";
import {
  esFalloDeRed,
  getKitchenQueue,
  readyOrder,
  startOrder,
  type KitchenOrder,
} from "../../lib/api";
import { OrderCard } from "../../components/kitchen/OrderCard";
import {
  anticipadosSinActualizar,
  guardarAnticipados,
  leerAnticipados,
} from "../../../../desktop/src/lib/anticipadosCache";
import {
  difundirCambioEstadoCocina,
  encolarCambioEstadoCocina,
  generarClaveIdempotencia,
  pedidosEnColaParaCocina,
  type AccionEstadoCocina,
} from "../../../../desktop/src/lib/cola";
import {
  suscribirseAEventosLocales,
  type EstadoWs,
} from "../../lib/websocketLocal";

/** Respaldos: se mantiene el sondeo de 4 s aunque el WebSocket esté activo. */
const POLL_MS = 4_000;

const EVENTOS_QUE_ACTUALIZAN = new Set([
  "pedido.creado",
  "pedido.actualizado",
  "cola.sincronizada",
  "conexion.cambiada",
]);

export function KitchenPage() {
  const [orders, setOrders] = useState<KitchenOrder[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<number | null>(null);
  const [lastUpdated, setLastUpdated] = useState<number | null>(null);
  const [failures, setFailures] = useState(0);
  const [now, setNow] = useState(() => Date.now());
  const [estadoWs, setEstadoWs] = useState<EstadoWs>("sin_configuracion");
  const failRef = useRef(0);

  const refresh = useCallback(async (clearError = true) => {
    try {
      const res = await getKitchenQueue();
      // Copia de los anticipados para poder mostrarlos sin internet (T029).
      guardarAnticipados(res.orders);
      // Pedidos cobrados en el mostrador que aún no llegaron a la API: están
      // en la cola compartida y deben verse al instante (T026).
      const locales = await pedidosEnColaParaCocina().catch(() => []);
      const visibles = new Set(res.orders.map((pedido) => pedido.numero));
      setOrders([...res.orders, ...locales.filter((p) => !visibles.has(p.numero))]);
      if (clearError) setError(null);
      setLastUpdated(Date.now());
      failRef.current = 0;
      setFailures(0);
    } catch (err) {
      const locales = await pedidosEnColaParaCocina().catch(() => []);
      const anticipados = anticipadosSinActualizar(leerAnticipados());
      const visibles = new Set(locales.map((pedido) => pedido.numero));
      const recuperados: KitchenOrder[] = [
        ...locales,
        ...anticipados.filter((p) => !visibles.has(p.numero)),
      ];
      failRef.current += 1;
      setFailures(failRef.current);
      setError(
        (prev) =>
          prev ??
          (err instanceof Error ? err.message : "No se pudo actualizar la cola"),
      );
      setOrders((prev) =>
        recuperados.length > 0
          ? recuperados
          : prev.map((pedido) => ({
              ...pedido,
              sinActualizar: pedido.tipo === "anticipado" ? true : pedido.sinActualizar,
            })),
      );
      if (recuperados.length > 0) setLastUpdated(Date.now());
    } finally {
      setLoaded(true);
    }
  }, []);

  useEffect(() => {
    void refresh();
    const poll = setInterval(() => {
      void refresh();
    }, POLL_MS);
    const ticker = setInterval(() => {
      setNow(Date.now());
    }, 1_000);
    return () => {
      clearInterval(poll);
      clearInterval(ticker);
    };
  }, [refresh]);

  useEffect(() => {
    const cancelar = suscribirseAEventosLocales({
      alEvento: (evento) => {
        // El cambio de estado viaja en el payload del evento. Aplicarlo antes
        // del refresco evita que la tarjeta vuelva a "Pendiente" durante el
        // sondeo (Important 6).
        if (evento.tipo === "pedido.actualizado") {
          const folio = String(evento.payload.folio ?? evento.pedido_id ?? "");
          const estado =
            typeof evento.payload.estado === "string" ? evento.payload.estado : null;
          if (folio && estado) {
            setOrders((previos) =>
              previos.map((pedido) =>
                pedido.numero === folio || String(pedido.id) === folio
                  ? { ...pedido, estado }
                  : pedido,
              ),
            );
          }
          void refresh();
          return;
        }
        if (EVENTOS_QUE_ACTUALIZAN.has(evento.tipo)) void refresh();
      },
      alCambiarEstado: setEstadoWs,
      // Al volver a conectar se pide el estado completo en vez de fiarse de un
      // solo evento.
      alReconectar: () => {
        void refresh();
      },
      // El anfitrión avisa cuando el canal se reanuda tras un `Lagged`; el
      // socket sigue abierto, así que esto no depende del sondeo de 4 s.
      alReanudar: () => {
        void refresh();
      },
    });
    return cancelar;
  }, [refresh]);

  const handleAction = async (order: KitchenOrder, action: AccionEstadoCocina) => {
    setBusyId(order.id);
    setError(null);
    // La clave viaja a la API. Los endpoints `/start` y `/ready` NO la
    // registran: si la llamada sale bien sólo difundimos el evento, porque
    // encolar el mismo cambio provocaría una segunda transición (409) al
    // sincronizar. Sin red sí se encola con esa misma clave.
    const claveIdempotencia = generarClaveIdempotencia();
    try {
      if (action === "start") {
        await startOrder(order.id, claveIdempotencia);
      } else {
        await readyOrder(order.id, claveIdempotencia);
      }
      await difundirCambioEstadoCocina(String(order.id), action);
      await refresh();
    } catch (err) {
      if (esFalloDeRed(err)) {
        try {
          await encolarCambioEstadoCocina(String(order.id), action, {
            claveIdempotencia,
          });
        } catch {
          // La cola ya avisó; el sondeo seguirá intentando la lectura.
        }
        setError("Cambio guardado en la cola local; se verá en las demás pantallas");
      } else {
        setError(err instanceof Error ? err.message : "No se pudo actualizar el pedido");
      }
      await refresh(false);
    } finally {
      setBusyId(null);
    }
  };

  const offline = failures >= 2;
  const ageSeconds =
    lastUpdated !== null ? Math.max(0, Math.floor((now - lastUpdated) / 1000)) : null;

  return (
    <div>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <h1 className="font-display text-headline-md text-on-surface">Cola de cocina</h1>
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <span className="text-on-surface-variant">
            {orders.length} pedido{orders.length === 1 ? "" : "s"}
          </span>
          <span
            role="status"
            className="rounded-full bg-secondary-container px-2.5 py-1 text-caption font-bold text-on-secondary-container"
          >
            {estadoWs === "conectado" ? "en vivo · WebSocket" : "sondeo de respaldo · 4 s"}
          </span>
          {offline ? (
            <span role="status" className="font-semibold text-error">
              Sin conexión — reintentando…
            </span>
          ) : (
            <span className="text-on-surface-variant" aria-live="polite">
              {ageSeconds !== null ? `act. hace ${ageSeconds} s` : "conectando…"}
            </span>
          )}
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md bg-error-container p-3 text-sm text-on-error-container"
        >
          <span>{error}</span>
          <button
            type="button"
            onClick={() => {
              setError(null);
              void refresh();
            }}
            className="min-h-11 rounded-md border border-on-error-container/40 px-3 font-semibold hover:bg-on-error-container/10"
          >
            Reintentar
          </button>
        </div>
      )}

      {!loaded ? (
        <p className="text-caption text-on-surface-variant">Cargando pedidos…</p>
      ) : orders.length === 0 ? (
        <div className="rounded-lg border border-dashed border-outline-variant bg-white/60 p-10 text-center text-on-surface-variant">
          <p className="font-medium">¡Todo está al día!</p>
          <p className="mt-1 text-sm">No hay pedidos en cocina. Los pedidos pagados aparecen aquí solos.</p>
        </div>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {orders.map((order) => (
            <OrderCard
              key={order.id}
              order={order}
              busy={busyId === order.id}
              onStart={() => void handleAction(order, "start")}
              onReady={() => void handleAction(order, "ready")}
            />
          ))}
        </div>
      )}
    </div>
  );
}
