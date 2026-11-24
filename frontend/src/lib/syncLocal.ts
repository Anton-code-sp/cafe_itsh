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
}

export interface ConflictoMenu {
  operacionId: string;
  platillo: string;
  mensaje: string;
  valorRemoto: string | null;
  detectadoEn: string;
}

/** Sincroniza la cola. Devuelve null si no hay Tauri o la sesión no autoriza. */
export async function sincronizarAhora(): Promise<ResumenSync | null> {
  const internals = tauri();
  if (!internals) return null;
  try {
    return await internals.invoke<ResumenSync>("sincronizar");
  } catch {
    // Sin sesión vigente o sin API_URL: no se muestra un error interno.
    return null;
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
