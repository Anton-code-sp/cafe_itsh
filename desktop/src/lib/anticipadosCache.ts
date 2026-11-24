/**
 * Copia local de los pedidos anticipados creados en la web (US2, T029).
 *
 * Cuando la cocina no alcanza la API, estos pedidos siguen viéndose, pero se
 * marcan como "sin actualizar" para que nadie los confunda con datos en vivo.
 * La estructura es compatible con `KitchenOrder` del frontend.
 */

import { ANTIGUEDAD_MAXIMA_MS } from "./menuCache";

export interface AnticipadoEnCache {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  clienteNombre: string | null;
  creadoEn: string;
  horaRecoleccion: string | null;
  minutosEspera: number;
  items: Array<{ nombre: string; cantidad: number }>;
  /** Etiqueta que la interfaz debe mostrar cuando la copia es antigua. */
  sinActualizar?: boolean;
  /** Pedido de la cola local: todavía no tiene id en la API. */
  soloLectura?: boolean;
}

export interface InstantaneaAnticipados {
  capturadaEn: string;
  anticipados: AnticipadoEnCache[];
}

const ALMACEN_ANTICIPADOS = "cafe_anticipados_cache";

/** Guarda la última copia vista con conexión. */
export function guardarAnticipados(
  anticipados: AnticipadoEnCache[],
  ahora: Date = new Date(),
): InstantaneaAnticipados {
  const instantanea: InstantaneaAnticipados = {
    capturadaEn: ahora.toISOString(),
    anticipados: anticipados.filter((pedido) => pedido.tipo === "anticipado"),
  };
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(ALMACEN_ANTICIPADOS, JSON.stringify(instantanea));
  }
  return instantanea;
}

/** Devuelve la copia local; null si nunca se guardó o está corrupta. */
export function leerAnticipados(): InstantaneaAnticipados | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(ALMACEN_ANTICIPADOS);
    if (!raw) return null;
    const datos = JSON.parse(raw) as InstantaneaAnticipados;
    if (!Array.isArray(datos.anticipados) || typeof datos.capturadaEn !== "string") return null;
    return datos;
  } catch {
    return null;
  }
}

export function anticipadosDesactualizados(
  instantanea: InstantaneaAnticipados | null,
  ahora: Date = new Date(),
): boolean {
  if (!instantanea) return true;
  const edad = ahora.getTime() - new Date(instantanea.capturadaEn).getTime();
  return !Number.isFinite(edad) || edad > ANTIGUEDAD_MAXIMA_MS;
}

/** Pedidos de la copia local, marcados para que la interfaz los etiquete. */
export function anticipadosSinActualizar(
  instantanea: InstantaneaAnticipados | null,
): AnticipadoEnCache[] {
  // La API no responde: aunque la copia sea reciente no sabemos si hubo
  // cambios después de capturarla, así que siempre se etiqueta.
  return instantanea?.anticipados.map((pedido) => ({ ...pedido, sinActualizar: true })) ?? [];
}
