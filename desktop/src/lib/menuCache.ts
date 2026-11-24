/**
 * Instantánea local del menú (US1, T020).
 *
 * Guarda platillos, precios (siempre en centavos) y disponibilidad para que el
 * cajero pueda capturar sin internet. La hora de captura permite avisar cuando
 * la copia es antigua ("sin actualizar") en vez de presentarla como vigente.
 */

export interface PlatilloEnCache {
  platilloId: number;
  nombre: string;
  precioCentavos: number;
  disponible: boolean;
  actualizadoEn: string;
}

export interface InstantaneaMenu {
  platillos: PlatilloEnCache[];
  capturadaEn: string;
}

export interface PlatilloDelMenu {
  id: number;
  nombre: string;
  precio: string | number;
  disponible: boolean;
}

const ALMACEN_MENU = "cafe_menu_cache";

/** Una copia vieja no se muestra como si estuviera al día. */
export const ANTIGUEDAD_MAXIMA_MS = 30 * 60 * 1000;

/** Convierte dinero a centavos enteros sin usar operaciones flotantes. */
export function aCentavos(valor: string | number): number {
  const texto = typeof valor === "number" ? valor.toFixed(2) : valor.trim();
  const coincide = /^(-?)(\d+)(?:\.(\d{1,2}))?$/.exec(texto);
  if (!coincide) throw new Error(`Valor monetario inválido: ${valor}`);
  const [, signo, entero, decimales] = coincide;
  const centavos = Number(entero) * 100 + Number((decimales ?? "").padEnd(2, "0"));
  return signo === "-" ? -centavos : centavos;
}

/** Toma la instantánea y la guarda en la máquina anfitriona. */
export function guardarInstantaneaMenu(
  platillos: PlatilloDelMenu[],
  ahora: Date = new Date(),
): InstantaneaMenu {
  const capturadaEn = ahora.toISOString();
  const instantanea: InstantaneaMenu = {
    capturadaEn,
    platillos: platillos.map((p) => ({
      platilloId: p.id,
      nombre: p.nombre,
      precioCentavos: aCentavos(p.precio),
      disponible: p.disponible,
      actualizadoEn: capturadaEn,
    })),
  };
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(ALMACEN_MENU, JSON.stringify(instantanea));
  }
  return instantanea;
}

/** Lee la última instantánea; devuelve null si aún no se ha guardado una. */
export function leerInstantaneaMenu(): InstantaneaMenu | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(ALMACEN_MENU);
    if (!raw) return null;
    const datos = JSON.parse(raw) as InstantaneaMenu;
    if (!Array.isArray(datos.platillos) || typeof datos.capturadaEn !== "string") return null;
    return datos;
  } catch {
    return null;
  }
}

export function obtenerPlatilloEnCache(platilloId: number): PlatilloEnCache | null {
  const instantanea = leerInstantaneaMenu();
  if (!instantanea) return null;
  return instantanea.platillos.find((p) => p.platilloId === platilloId) ?? null;
}

/** Precio en centavos de un platillo de la copia local, si existe. */
export function precioEnCache(platilloId: number): number | null {
  return obtenerPlatilloEnCache(platilloId)?.precioCentavos ?? null;
}

/** Disponibilidad según la copia local; null si el platillo no está en caché. */
export function disponibleEnCache(platilloId: number): boolean | null {
  return obtenerPlatilloEnCache(platilloId)?.disponible ?? null;
}

export function estaDesactualizada(
  instantanea: InstantaneaMenu | null,
  ahora: Date = new Date(),
): boolean {
  if (!instantanea) return true;
  const edad = ahora.getTime() - new Date(instantanea.capturadaEn).getTime();
  return !Number.isFinite(edad) || edad > ANTIGUEDAD_MAXIMA_MS;
}

/** Etiqueta que debe mostrar la interfaz cuando no hay conexión. */
export function etiquetaVigencia(
  instantanea: InstantaneaMenu | null,
  ahora: Date = new Date(),
): "actualizada" | "sin actualizar" {
  return estaDesactualizada(instantanea, ahora) ? "sin actualizar" : "actualizada";
}
