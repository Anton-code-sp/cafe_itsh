import { useRef, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ArrowLeft, CheckCircle2 } from "lucide-react";
import { createCounterOrder, ApiError } from "../../lib/api";
import { useCajaCart } from "../../lib/caja-cart-context";
import { formatCents, toCents } from "../../lib/money";
import { CounterCart } from "../../components/counter/CounterCart";
import {
  encolarPedidoMostrador,
  generarClaveIdempotencia,
  generarFolioLocal,
} from "../../../../desktop/src/lib/cola";

interface ChargeSuccess {
  numero: string;
  total: string;
  cambioCents: number;
  /** true cuando no hubo conexión y el cobro quedó en la cola local. */
  enCola: boolean;
}

interface IdentificadorCobro {
  claveIdempotencia: string;
  folioLocal: string;
}

/** Sólo un fallo real de red autoriza a crear un cobro en la cola local. */
function esFalloDeRed(err: unknown): boolean {
  if (typeof navigator !== "undefined" && navigator.onLine === false) return true;
  // fetch() rechaza con TypeError cuando no hay conexión; otros errores son
  // fallos de la operación y deben mostrarse, no convertirse en cobros locales.
  if (err instanceof TypeError) return true;
  return err instanceof Error && /fetch|network/i.test(err.message);
}

export function CheckoutPage() {
  const navigate = useNavigate();
  const {
    lines,
    clienteNombre,
    montoRecibido,
    totalCents,
    setQuantity,
    setMontoRecibido,
    clear,
  } = useCajaCart();
  const [success, setSuccess] = useState<ChargeSuccess | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  // La clave y el folio se generan una sola vez por pedido. El botón
  // "Reintentar cobro" debe reutilizarlos: si el backend creó el pedido pero se
  // perdió la respuesta, una clave nueva duplicaría el cobro.
  const identificadorCobro = useRef<IdentificadorCobro | null>(null);

  const handleCharge = async () => {
    setSuccess(null);
    setError(null);

    if (lines.length === 0) {
      setError("Agrega al menos un platillo al pedido");
      return;
    }

    let recibidoCents: number;
    try {
      recibidoCents = toCents(montoRecibido);
    } catch {
      setError("Ingresa el monto recibido");
      return;
    }
    if (recibidoCents < totalCents) {
      setError("El monto recibido es menor que el total del pedido");
      return;
    }

    if (!identificadorCobro.current) {
      const claveIdempotencia = generarClaveIdempotencia();
      identificadorCobro.current = {
        claveIdempotencia,
        folioLocal: generarFolioLocal(claveIdempotencia),
      };
    }
    const { claveIdempotencia, folioLocal } = identificadorCobro.current;
    const items = lines.map((l) => ({ menuDiaId: l.menuDiaId, cantidad: l.cantidad }));

    setLoading(true);
    try {
      const created = await createCounterOrder(
        { clienteNombre: clienteNombre || undefined, items, montoRecibido },
        claveIdempotencia,
      );
      setSuccess({
        numero: created.order.numero,
        total: created.order.total,
        cambioCents: recibidoCents - toCents(created.order.total),
        enCola: false,
      });
      clear();
    } catch (err) {
      if (err instanceof ApiError || !esFalloDeRed(err)) {
        setError(err instanceof Error ? err.message : "No se pudo crear el pedido");
      } else {
        // Sin conexión: el cobro queda guardado localmente con el mismo folio.
        try {
          await encolarPedidoMostrador(
            {
              items: lines.map((l) => ({
                menuDiaId: l.menuDiaId,
                cantidad: l.cantidad,
                nombre: l.nombre,
                precioCentavos: toCents(l.precio),
              })),
              totalCentavos: totalCents,
              montoRecibidoCentavos: recibidoCents,
              clienteNombre: clienteNombre || undefined,
            },
            { claveIdempotencia, folioLocal },
          );
          setSuccess({
            numero: folioLocal,
            total: formatCents(totalCents),
            cambioCents: recibidoCents - totalCents,
            enCola: true,
          });
          clear();
        } catch {
          setError("No se pudo guardar el pedido en la cola local");
        }
      }
    } finally {
      setLoading(false);
    }
  };

  const handleNewOrder = () => {
    clear();
    setSuccess(null);
    setError(null);
    // Sólo un pedido nuevo estrena clave y folio.
    identificadorCobro.current = null;
    navigate("/caja/capturar");
  };

  if (success) {
    return (
      <section>
        <header className="mb-4 flex items-center gap-3">
          <h1 className="font-display text-headline-md text-on-surface">Cobro</h1>
        </header>
        <div
          role="status"
          className="rounded-lg border border-outline-variant bg-white p-6 text-center shadow-sm"
        >
          <CheckCircle2
            className="mx-auto mb-3 h-12 w-12 text-status-paid"
            aria-hidden
          />
          <p className="font-mono text-[22px] font-bold text-on-surface">{success.numero}</p>
          <p className="mt-1 text-body-base text-on-surface-variant">
            {success.enCola ? "Cobro registrado sin conexión" : "Cobro confirmado"}:{" "}
            <strong>${success.total}</strong> · Cambio:{" "}
            <strong>${formatCents(success.cambioCents)}</strong>
          </p>
          <div className="mt-3 flex flex-wrap justify-center gap-2">
            {success.enCola && (
              <span className="rounded-full bg-secondary-container px-3 py-1 text-label-md font-semibold text-on-secondary-container">
                En cola · pendiente de sincronización
              </span>
            )}
            <span className="rounded-full bg-status-paid px-3 py-1 text-label-md font-semibold text-white">
              Pagado
            </span>
          </div>
          {success.enCola && (
            <p className="mt-3 text-label-md text-on-surface-variant">
              Guardamos el folio local y el UUID del cobro. Se enviará automáticamente al volver la
              conexión, sin duplicarlo.
            </p>
          )}
          <div className="mt-6">
            <button
              type="button"
              onClick={handleNewOrder}
              className="min-h-12 rounded-md bg-primary px-6 font-display text-title-md font-bold text-on-primary hover:bg-primary/90"
            >
              Nuevo pedido
            </button>
          </div>
        </div>
      </section>
    );
  }

  return (
    <section>
      <header className="mb-4 flex items-center gap-3">
        <button
          type="button"
          aria-label="Regresar al catálogo"
          onClick={() => navigate("/caja/capturar")}
          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-md border border-outline-variant bg-white text-on-surface hover:border-primary hover:text-primary"
        >
          <ArrowLeft className="h-5 w-5" aria-hidden />
        </button>
        <h1 className="font-display text-headline-md text-on-surface">Cobro</h1>
      </header>

      {error && (
        <div role="alert" className="mb-4 rounded-lg bg-error-container p-4 text-sm text-on-error-container">
          <p className="font-semibold">El cobro no se completó.</p>
          <p>{error}</p>
          <button
            type="button"
            onClick={handleCharge}
            className="mt-3 min-h-11 rounded-md bg-error px-4 font-semibold text-on-error"
          >
            Reintentar cobro
          </button>
        </div>
      )}

      {lines.length === 0 && !success ? (
        <div className="rounded-lg border border-dashed border-outline-variant bg-white/60 p-6 text-center">
          <p className="text-body-base text-on-surface-variant">
            No hay platillos en el pedido.
          </p>
          <Link
            to="/caja/capturar"
            className="mt-4 inline-flex min-h-12 items-center rounded-md bg-primary px-6 font-display text-title-md font-bold text-on-primary hover:bg-primary/90"
          >
            Capturar pedido
          </Link>
        </div>
      ) : (
        <>
          <CounterCart
            items={lines}
            montoRecibido={montoRecibido}
            onRecibidoChange={setMontoRecibido}
            onQtyChange={setQuantity}
          />

          <div className="mt-4 flex items-center justify-between rounded-lg border border-outline-variant bg-white px-4 py-4">
            <span className="text-body-base text-on-surface-variant">Total</span>
            <span className="font-display text-stat-lg font-extrabold text-primary">
              ${formatCents(totalCents)}
            </span>
          </div>

          <p className="mt-3 text-label-md text-on-surface-variant">
            El pedido se registra y cobra en un solo paso.
          </p>

          <button
            type="button"
            onClick={handleCharge}
            disabled={loading}
            className="mt-4 min-h-12 w-full rounded-md bg-primary font-display text-title-md font-bold text-on-primary hover:bg-primary/90 disabled:opacity-50"
          >
            {loading ? "Procesando…" : "Registrar y cobrar"}
          </button>
        </>
      )}
    </section>
  );
}
