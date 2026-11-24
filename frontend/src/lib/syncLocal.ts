/**
 * Puente de sincronización con el núcleo Tauri (US3, T035-T038).
 *
 * El banner dispara la sincronización en cuanto vuelve la conexión, sin que
 * el cajero tenga que recargar ni confirmar. Si la app corre en el navegador
 * (sin Tauri), estas funciones no hacen nada y la interfaz sigue funcionando.
 */

import { consultarCola } from "../../../desktop/src/lib/cola";

interface TauriInternals {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

function tauri(): TauriInternals | null {
  if (typeof window === "undefined") return null;
  const global = window as Window & { __TAURI_INTERNALS__?: TauriInternals };
  return global.__TAURI_INTERNALS__ ?? null;
}

export interface ResumenSync {
  enviadas: number;
  duplicados: number;
  conflictos: number;
  fallidas: number;
  /** Pedidos rechazados porque el precio vigente cambió desde el cobro offline. */
  desacuerdosPrecio: number;
}

export interface ConflictoMenu {
  operacionId: string;
  platillo: string;
  mensaje: string;
  valorRemoto: string | null;
  detectadoEn: string;
}

/** Resultado discriminado: el banner siempre puede explicar qué pasó. */
export type ResultadoSync =
  | { tipo: "exito"; resumen: ResumenSync }
  | { tipo: "sin_tauri" | "sin_sesion" | "sin_configuracion" | "en_curso" | "error_red"; mensaje: string };

/**
 * Traduce el mensaje del núcleo a una causa accionable. Nunca se devuelve el
 * error crudo: puede contener rutas o detalles internos (FR-011).
 */
export function interpretarErrorSync(detalle: string): ResultadoSync {
  const texto = detalle.toLowerCase();
  if (/sesion|sesión|inicia sesión/.test(texto)) {
    return { tipo: "sin_sesion", mensaje: "Inicia sesión para sincronizar la cola." };
  }
  if (/configuracion|configuración|api_url|falta la url/.test(texto)) {
    return {
      tipo: "sin_configuracion",
      mensaje:
        "Falta la configuración de la API en este equipo. Pide al administrador que revise config.json.",
    };
  }
  if (/en curso/.test(texto)) {
    return { tipo: "en_curso", mensaje: "Ya hay una sincronización en curso; se reintentará." };
  }
  return {
    tipo: "error_red",
    mensaje: "No se pudo sincronizar ahora. La cola se conserva y se reintentará sola.",
  };
}

/** Sincroniza la cola explicando siempre el motivo del resultado (Important 8). */
export async function sincronizarAhora(): Promise<ResultadoSync> {
  const internals = tauri();
  if (!internals) {
    return {
      tipo: "sin_tauri",
      mensaje: "La sincronización automática requiere la app de escritorio.",
    };
  }
  try {
    return { tipo: "exito", resumen: await internals.invoke<ResumenSync>("sincronizar") };
  } catch (error) {
    const detalle = error instanceof Error ? error.message : String(error);
    return interpretarErrorSync(detalle);
  }
}

/** Sólo se sincroniza automáticamente si hay algo pendiente de enviar. */
export async function hayPendientes(): Promise<boolean> {
  try {
    const operaciones = await consultarCola();
    return operaciones.some(
      (operacion) => operacion.estado === "en_cola" || operacion.estado === "enviando",
    );
  } catch {
    return false;
  }
}

export async function consultarConflictosMenu(): Promise<ConflictoMenu[]> {
  const internals = tauri();
  if (!internals) return [];
  try {
    return await internals.invoke<ConflictoMenu[]>("consultar_conflictos_menu");
  } catch {
    return [];
  }
}

/**
 * Resuelve el aviso devolviendo la operación a la cola con su payload y su
 * clave originales: reenvía el cambio local sin sobrescribir el ajeno.
 */
export async function reintentarConflictoMenu(operacionId: string): Promise<boolean> {
  const internals = tauri();
  if (!internals) return false;
  try {
    await internals.invoke("reintentar_conflicto_menu", { operacionId });
    return true;
  } catch {
    return false;
  }
}

export async function descartarConflictoMenu(operacionId: string): Promise<void> {
  const internals = tauri();
  if (!internals) return;
  try {
    await internals.invoke("descartar_conflicto_menu", { operacionId });
  } catch {
    // Si no se puede quitar el aviso, seguirá visible; nunca se pierde el dato.
  }
}
