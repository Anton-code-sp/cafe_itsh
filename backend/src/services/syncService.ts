import { ApiError } from "../errors.js";

/**
 * Reconciliación de la cola offline en el backend (US3, T031).
 *
 * La cola de Tauri ya reutiliza el UUID en cada intento; este servicio es la
 * última barrera en el servidor: si una respuesta se pierde después de que el
 * pedido se guardó, el reenvío vuelve a usar la MISMA clave. La idempotencia
 * real de la inserción vive en `orderService`/`idempotencyService`; aquí sólo
 * se decide el estado que se le debe mostrar al cajero y cuándo reintentar.
 */

export type EstadoEnvio = "sincronizado" | "en_cola" | "conflicto";

export interface OperacionPendiente {
  claveIdempotencia: string;
  tipo: "pedido_mostrador" | "cambio_menu" | "cambio_estado";
}

export interface ResultadoReenvio {
  estado: EstadoEnvio;
  intentos: number;
  folio: string | null;
  /** Mensaje para la interfaz: claro, en español y sin detalles internos. */
  mensaje: string;
}

export interface OpcionesReenvio {
  intentos?: number;
  esperaMs?: number;
}

type Confirmacion = { numero?: string; reutilizado?: boolean } | null | undefined;

/** Sólo se reintenta lo que puede arreglarse con otro envío. */
function esReintentable(error: unknown): boolean {
  if (error instanceof ApiError) return error.status >= 500;
  return true; // TypeError de fetch: la red es precisamente lo que se reintenta
}

function mensajeSeguro(error: unknown): string {
  if (error instanceof ApiError) return error.message;
  return "No se pudo conectar con la API; la operación sigue en la cola y se reintentará.";
}

const dormir = (ms: number): Promise<void> =>
  new Promise((resolver) => {
    setTimeout(resolver, ms);
  });

/**
 * Reenvía una operación conservando su clave de idempotencia entre intentos.
 * Un 409 se anuncia como conflicto: NUNCA se reenvía ni se sobrescribe el dato
 * que otra persona cambió desde la web.
 */
export async function reenviarOperacion(
  operacion: OperacionPendiente,
  enviar: (claveIdempotencia: string) => Promise<Confirmacion>,
  opciones: OpcionesReenvio = {},
): Promise<ResultadoReenvio> {
  const total = Math.max(1, Math.floor(opciones.intentos ?? 3));
  const espera = Math.max(0, opciones.esperaMs ?? 0);

  for (let intento = 0; intento < total; intento += 1) {
    const intentos = intento + 1;
    try {
      const confirmacion = await enviar(operacion.claveIdempotencia);
      const folio =
        confirmacion && typeof confirmacion.numero === "string" ? confirmacion.numero : null;
      return {
        estado: "sincronizado",
        intentos,
        folio,
        mensaje: "Datos sincronizados correctamente.",
      };
    } catch (error) {
      if (error instanceof ApiError && error.status === 409) {
        return {
          estado: "conflicto",
          intentos,
          folio: null,
          mensaje: `${error.message}. No se sobrescribió tu cambio local.`,
        };
      }
      if (!esReintentable(error) || intentos === total) {
        return {
          estado: "en_cola",
          intentos,
          folio: null,
          mensaje: mensajeSeguro(error),
        };
      }
      if (espera > 0) {
        // Retroceso exponencial acotado, igual que en el núcleo de Tauri.
        await dormir(espera * Math.min(2 ** intento, 1_024));
      }
    }
  }

  // `total >= 1` hace inalcanzable esta rama; se conserva para satisfacer a TS.
  return {
    estado: "en_cola",
    intentos: total,
    folio: null,
    mensaje: "La operación sigue en la cola y se reintentará.",
  };
}
