/**
 * Cliente del WebSocket local de la cafetería (US2, T026).
 *
 * La URL y el token se piden en tiempo de ejecución al comando Tauri
 * `configuracion_websocket`: nunca se escriben en el bundle. El token viaja
 * como subprotocolo porque el navegador no permite fijar cabeceras propias en
 * `new WebSocket()`; jamás se pone en la URL.
 *
 * Si no hay configuración (app web sin Tauri) el cliente se da por no
 * disponible y el KDS sigue con su sondeo de respaldo.
 */

export interface EventoLocal {
  tipo: string;
  pedido_id?: string;
  payload: Record<string, unknown>;
  emitido_en: string;
}

export type EstadoWs = "conectado" | "desconectado" | "sin_configuracion";

interface ConfiguracionWs {
  url: string;
  token: string;
  protocolo: string;
}

interface TauriInternals {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

function tauri(): TauriInternals | null {
  if (typeof window === "undefined") return null;
  const global = window as Window & { __TAURI_INTERNALS__?: TauriInternals };
  return global.__TAURI_INTERNALS__ ?? null;
}

export async function obtenerConfiguracionWs(): Promise<ConfiguracionWs | null> {
  const internals = tauri();
  if (!internals) return null;
  try {
    const config = await internals.invoke<ConfiguracionWs>("configuracion_websocket");
    if (!config?.url || !config.token || !config.protocolo) return null;
    return config;
  } catch {
    return null;
  }
}

interface SuscripcionWs {
  alEvento: (evento: EventoLocal) => void;
  alCambiarEstado: (estado: EstadoWs) => void;
  /** Al volver a conectar se pide el estado completo de la cola. */
  alReconectar?: () => void;
}

/** Abre el socket, reintenta con retroceso exponencial y devuelve el cierre. */
export function suscribirseAEventosLocales(opciones: SuscripcionWs): () => void {
  let socket: WebSocket | null = null;
  let temporizador: ReturnType<typeof setTimeout> | null = null;
  let activo = true;
  let intento = 0;
  let configuracion: ConfiguracionWs | null = null;

  const conectar = async () => {
    configuracion = await obtenerConfiguracionWs();
    if (!configuracion || !activo) {
      opciones.alCambiarEstado("sin_configuracion");
      return;
    }

    const ws = new WebSocket(configuracion.url, [
      configuracion.protocolo,
      configuracion.token,
    ]);
    socket = ws;

    ws.onopen = () => {
      intento = 0;
      opciones.alCambiarEstado("conectado");
      opciones.alReconectar?.();
    };
    ws.onmessage = (mensaje) => {
      if (typeof mensaje.data !== "string") return;
      try {
        const evento = JSON.parse(mensaje.data) as EventoLocal;
        if (evento && typeof evento.tipo === "string") opciones.alEvento(evento);
      } catch {
        // Un mensaje corrupto no debe tumbar la suscripción.
      }
    };
    ws.onerror = () => opciones.alCambiarEstado("desconectado");
    ws.onclose = () => {
      if (!activo) return;
      opciones.alCambiarEstado("desconectado");
      const espera = Math.min(30_000, 1_000 * 2 ** intento);
      intento += 1;
      temporizador = setTimeout(() => {
        void conectar();
      }, espera);
    };
  };

  void conectar();

  return () => {
    activo = false;
    if (temporizador !== null) clearTimeout(temporizador);
    socket?.close();
  };
}
