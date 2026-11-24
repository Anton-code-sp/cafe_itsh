/**
 * Cola local del escritorio (US1, T018).
 *
 * El cliente genera el UUID de idempotencia y el folio `MOS-…` **antes** de
 * intentar cobrar. Ese mismo UUID viaja en la cabecera `X-Idempotency-Key` y se
 * reutiliza en cada reintento, de modo que el cobro quede registrado una sola
 * vez tanto en la cola como en la API. El dinero siempre se maneja en centavos.
 *
 * En Tauri se invocan los comandos Rust `encolar` y `consultar_cola`. Fuera de
 * Tauri (desarrollo en navegador) se usa un respaldo en `localStorage` con el
 * mismo contrato, para que la interfaz de caja se pueda probar sin escritorio.
 */

export type EstadoColaLocal = "en_cola" | "enviando" | "sincronizado" | "conflicto";

export type TipoOperacionCola = "pedido_mostrador" | "cambio_estado" | "cambio_menu";

export interface OperacionEnCola {
  id: string;
  claveIdempotencia: string;
  tipo: TipoOperacionCola;
  payload: string;
  estado: EstadoColaLocal;
  intentos: number;
  creadoEn: string;
  sincronizadoEn: string | null;
}

export interface ItemPedidoParaCola {
  menuDiaId: number;
  cantidad: number;
  nombre?: string;
  precioCentavos?: number;
}

export interface PedidoMostradorParaCola {
  items: ItemPedidoParaCola[];
  totalCentavos: number;
  montoRecibidoCentavos: number;
  clienteNombre?: string;
}

export interface ResultadoEncole {
  id: string;
  claveIdempotencia: string;
  folioLocal: string;
  estado: "en_cola";
  creadoEn: string;
}

const ALMACEN_COLA = "cafe_cola_offline";

/** Genera un UUID v4 sin depender de paquetes externos. */
export function generarClaveIdempotencia(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

/** Folio local derivado de la clave: al reutilizar la clave se reutiliza el folio. */
export function generarFolioLocal(clave: string, fecha: Date = new Date()): string {
  const ymd = `${fecha.getFullYear()}${String(fecha.getMonth() + 1).padStart(2, "0")}${String(fecha.getDate()).padStart(2, "0")}`;
  const sufijo = clave.replaceAll("-", "").slice(0, 4).toUpperCase();
  return `MOS-${ymd}-${sufijo}`;
}

interface TauriInternals {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

function tauri(): TauriInternals | null {
  if (typeof window === "undefined") return null;
  const global = window as Window & { __TAURI_INTERNALS__?: TauriInternals };
  return global.__TAURI_INTERNALS__ ?? null;
}

function leerRespaldo(): OperacionEnCola[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(ALMACEN_COLA);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as OperacionEnCola[]) : [];
  } catch {
    return [];
  }
}

function escribirRespaldo(operaciones: OperacionEnCola[]): void {
  if (typeof localStorage === "undefined") return;
  localStorage.setItem(ALMACEN_COLA, JSON.stringify(operaciones));
}

/** Encola un pedido de mostrador ya cobrado en efectivo. */
export async function encolarPedidoMostrador(
  pedido: PedidoMostradorParaCola,
  opciones: { claveIdempotencia?: string; folioLocal?: string } = {},
): Promise<ResultadoEncole> {
  if (pedido.items.length === 0) {
    throw new Error("El pedido debe incluir al menos un platillo");
  }
  if (!Number.isInteger(pedido.totalCentavos) || pedido.totalCentavos < 0) {
    throw new Error("El total del pedido debe ser un entero en centavos");
  }
  if (!Number.isInteger(pedido.montoRecibidoCentavos) || pedido.montoRecibidoCentavos < 0) {
    throw new Error("El monto recibido debe ser un entero en centavos");
  }

  const claveIdempotencia = opciones.claveIdempotencia ?? generarClaveIdempotencia();
  const folioLocal = opciones.folioLocal ?? generarFolioLocal(claveIdempotencia);
  const creadoEn = new Date().toISOString();
  const payload = JSON.stringify({
    folioLocal,
    origen: "mostrador",
    estado: "en_cola",
    items: pedido.items,
    totalCentavos: pedido.totalCentavos,
    montoRecibidoCentavos: pedido.montoRecibidoCentavos,
    clienteNombre: pedido.clienteNombre ?? null,
    registradoEn: creadoEn,
  });

  const idCliente = generarClaveIdempotencia();
  const internals = tauri();
  if (internals) {
    const id = await internals.invoke<string>("encolar", {
      claveIdempotencia,
      tipo: "pedido_mostrador",
      payload,
    });
    return { id: id || idCliente, claveIdempotencia, folioLocal, estado: "en_cola", creadoEn };
  }

  // Respaldo del navegador: la clave única evita duplicar un reintento.
  const guardadas = leerRespaldo();
  const existente = guardadas.find((op) => op.claveIdempotencia === claveIdempotencia);
  if (existente) {
    const payloadPrevio = JSON.parse(existente.payload) as { folioLocal?: string };
    return {
      id: existente.id,
      claveIdempotencia,
      folioLocal: payloadPrevio.folioLocal ?? folioLocal,
      estado: "en_cola",
      creadoEn: existente.creadoEn,
    };
  }
  const operacion: OperacionEnCola = {
    id: idCliente,
    claveIdempotencia,
    tipo: "pedido_mostrador",
    payload,
    estado: "en_cola",
    intentos: 0,
    creadoEn,
    sincronizadoEn: null,
  };
  escribirRespaldo([...guardadas, operacion]);
  return { id: operacion.id, claveIdempotencia, folioLocal, estado: "en_cola", creadoEn };
}

/** Devuelve todas las operaciones de la cola compartida. */
export async function consultarCola(): Promise<OperacionEnCola[]> {
  const internals = tauri();
  if (internals) {
    return internals.invoke<OperacionEnCola[]>("consultar_cola");
  }
  return leerRespaldo();
}

/** Sólo los pedidos de mostrador todavía pendientes de sincronización. */
export async function pedidosEnCola(): Promise<OperacionEnCola[]> {
  const operaciones = await consultarCola();
  return operaciones.filter(
    (op) => op.tipo === "pedido_mostrador" && op.estado === "en_cola",
  );
}

/** Folio local de una operación encolada, para mostrarlo en la interfaz. */
export function folioDeOperacion(operacion: OperacionEnCola): string | null {
  try {
    const datos = JSON.parse(operacion.payload) as { folioLocal?: string };
    return datos.folioLocal ?? null;
  } catch {
    return null;
  }
}

/* ------------------------------------------------------------------------- *
 * US2 — cambios de estado hechos en cocina
 * ------------------------------------------------------------------------- */

export type AccionEstadoCocina = "start" | "ready";

export interface ResultadoCambioEstadoCocina {
  id: string;
  claveIdempotencia: string;
  pedidoId: string;
  accion: AccionEstadoCocina;
  estado: string;
}

/**
 * Replica en la cola compartida un cambio de estado de la cocina (T027).
 *
 * Se reutiliza la misma clave de idempotencia que se envió a la API: si el
 * cambio ya se aplicó en línea, el reintento de la cola recibe un `200` y no
 * vuelve a transicionar el pedido. Si no había internet, la operación queda
 * pendiente y `websocket.rs` ya difundió `pedido.actualizado` al guardarla.
 */
export async function encolarCambioEstadoCocina(
  pedidoId: string,
  accion: AccionEstadoCocina,
  opciones: { claveIdempotencia?: string } = {},
): Promise<ResultadoCambioEstadoCocina> {
  if (accion !== "start" && accion !== "ready") {
    throw new Error("Acción de cocina no válida");
  }
  const claveIdempotencia = opciones.claveIdempotencia ?? generarClaveIdempotencia();
  const estado = accion === "start" ? "En preparación" : "Listo";
  const creadoEn = new Date().toISOString();
  const payload = JSON.stringify({ pedidoId, accion, estado, registradoEn: creadoEn });
  const idCliente = generarClaveIdempotencia();

  const internals = tauri();
  if (internals) {
    const id = await internals.invoke<string>("encolar", {
      claveIdempotencia,
      tipo: "cambio_estado",
      payload,
    });
    return {
      id: id || idCliente,
      claveIdempotencia,
      pedidoId,
      accion,
      estado,
    };
  }

  const guardadas = leerRespaldo();
  if (!guardadas.some((op) => op.claveIdempotencia === claveIdempotencia)) {
    escribirRespaldo([
      ...guardadas,
      {
        id: idCliente,
        claveIdempotencia,
        tipo: "cambio_estado",
        payload,
        estado: "en_cola",
        intentos: 0,
        creadoEn,
        sincronizadoEn: null,
      },
    ]);
  }
  return { id: idCliente, claveIdempotencia, pedidoId, accion, estado };
}

/* ------------------------------------------------------------------------- *
 * US3 — ediciones del menú hechas sin conexión (Important 7)
 * ------------------------------------------------------------------------- */

export type CambiosMenuParaCola = {
  precio?: number;
  disponible?: boolean;
  especial?: boolean;
  activo?: boolean;
};

/** Recurso real del backend que debe recibir el PATCH al sincronizar. */
export type RecursoMenuCola = "menu-day" | "dish";

/**
 * Encola una edición de `/admin` que la API no pudo recibir. El payload guarda
 * el id de la fila del menú del día, el nombre para el aviso de conflicto y el
 * objeto `cambios` que `sync.rs` envía como cuerpo del PATCH real
 * `/api/admin/menu-day/:id`.
 */
export async function encolarCambioMenu(
  platilloId: number,
  nombre: string,
  cambios: CambiosMenuParaCola,
  recurso: RecursoMenuCola = "menu-day",
): Promise<string> {
  if (!Number.isInteger(platilloId) || platilloId <= 0) {
    throw new Error("La fila del menú no es válida");
  }
  if (Object.keys(cambios).length === 0) {
    throw new Error("No hay cambios de menú que guardar");
  }
  const claveIdempotencia = generarClaveIdempotencia();
  const payload = JSON.stringify({ platilloId, nombre, recurso, cambios });
  const internals = tauri();
  if (internals) {
    const id = await internals.invoke<string>("encolar", {
      claveIdempotencia,
      tipo: "cambio_menu",
      payload,
    });
    return id;
  }
  const guardadas = leerRespaldo();
  const id = generarClaveIdempotencia();
  escribirRespaldo([
    ...guardadas,
    {
      id,
      claveIdempotencia,
      tipo: "cambio_menu",
      payload,
      estado: "en_cola",
      intentos: 0,
      creadoEn: new Date().toISOString(),
      sincronizadoEn: null,
    },
  ]);
  return id;
}

/* ------------------------------------------------------------------------- *
 * US2 — lo que la cocina pinta cuando la API no responde
 * ------------------------------------------------------------------------- */

export interface PedidoLocalParaCocina {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  clienteNombre: string | null;
  creadoEn: string;
  horaRecoleccion: string | null;
  minutosEspera: number;
  items: Array<{ nombre: string; cantidad: number }>;
  sinActualizar?: boolean;
  soloLectura?: boolean;
}

/** Id local negativo y estable para un pedido aún sin id en la API. */
function idNegativo(texto: string): number {
  let hash = 0;
  for (let i = 0; i < texto.length; i += 1) {
    hash = (hash * 31 + texto.charCodeAt(i)) | 0;
  }
  return -(Math.abs(hash) % 1_000_000) - 1;
}

interface PayloadPedidoLocal {
  folioLocal?: string;
  clienteNombre?: string | null;
  registradoEn?: string;
  items?: Array<{ nombre?: string; cantidad?: number }>;
}

export interface CambioEstadoEnCola {
  pedidoId: string;
  accion: AccionEstadoCocina | null;
  estado: string;
}

/** Cambios de estado pendientes de enviar, para aplicarlos a las tarjetas locales. */
export function cambiosEstadoEnCola(operaciones: OperacionEnCola[]): CambioEstadoEnCola[] {
  return operaciones
    .filter(
      (op) =>
        op.tipo === "cambio_estado" &&
        (op.estado === "en_cola" || op.estado === "enviando"),
    )
    .map((op) => {
      try {
        const datos = JSON.parse(op.payload) as {
          pedidoId?: string;
          accion?: string;
          estado?: string;
        };
        if (!datos.pedidoId || !datos.estado) return null;
        return {
          pedidoId: datos.pedidoId,
          accion: datos.accion === "start" || datos.accion === "ready" ? datos.accion : null,
          estado: datos.estado,
        };
      } catch {
        return null;
      }
    })
    .filter((cambio): cambio is CambioEstadoEnCola => cambio !== null);
}

/**
 * Aplica los cambios de estado pendientes a las tarjetas existentes por
 * `pedidoId` (el id local negativo) o por folio (Important 6). Sin esto, un
 * `start`/`ready` hecho sin conexión cambiaba la cola pero el KDS seguía
 * pintando "Pendiente" hasta que se sincronizaba.
 */
export function aplicarCambiosEstadoLocales(
  pedidos: PedidoLocalParaCocina[],
  cambios: CambioEstadoEnCola[],
): PedidoLocalParaCocina[] {
  if (cambios.length === 0) return pedidos;
  return pedidos.map((pedido) => {
    const cambio = cambios.find(
      (item) => item.pedidoId === String(pedido.id) || item.pedidoId === pedido.numero,
    );
    if (!cambio) return pedido;
    return {
      ...pedido,
      estado: cambio.estado,
      // "Listo" saca la tarjeta de la cola en la API; aquí se mantiene
      // visible, marcada como local, porque el cambio aún no se envió.
      soloLectura: true,
      sinActualizar: true,
    };
  });
}

/** Pedidos del mostrador todavía en la cola, listos para pintar en el KDS. */
export async function pedidosEnColaParaCocina(): Promise<PedidoLocalParaCocina[]> {
  const operaciones = await consultarCola();
  const pendientes = operaciones.filter(
    (op) => op.tipo === "pedido_mostrador" && op.estado === "en_cola",
  );
  const visibles: PedidoLocalParaCocina[] = [];
  for (const operacion of pendientes) {
    // Doble barrera: los cambios de estado comparten cola con los pedidos
    // (T027). Ni uno ni una operación sin folio `MOS-…` pueden convertirse
    // en una tarjeta fantasma del KDS usando el UUID como folio.
    if (operacion.tipo !== "pedido_mostrador" || operacion.estado !== "en_cola") continue;
    const folio = folioDeOperacion(operacion);
    if (!folio?.startsWith("MOS-")) continue;

    let datos: PayloadPedidoLocal = {};
    try {
      datos = JSON.parse(operacion.payload) as PayloadPedidoLocal;
    } catch {
      datos = {};
    }
    const creadoEn = datos.registradoEn ?? operacion.creadoEn;
    const edad = Date.now() - new Date(creadoEn).getTime();
    visibles.push({
      id: idNegativo(operacion.id),
      numero: folio,
      tipo: "mostrador",
      estado: "Pendiente",
      clienteNombre: datos.clienteNombre ?? null,
      creadoEn,
      horaRecoleccion: null,
      minutosEspera: Number.isFinite(edad) ? Math.max(0, Math.floor(edad / 60_000)) : 0,
      items: (datos.items ?? []).map((item) => ({
        nombre: item.nombre ?? "Platillo",
        cantidad: item.cantidad ?? 1,
      })),
      soloLectura: true,
    });
  }
  return aplicarCambiosEstadoLocales(visibles, cambiosEstadoEnCola(operaciones));
}

/**
 * Difunde un cambio de estado ya aplicado por la API sin meterlo en la cola.
 *
 * Los endpoints `/start` y `/ready` del backend NO aceptan `X-Idempotency-Key`
 * (sólo la creación de pedidos la registra). Encolar un cambio que la API ya
 * aplicó provocaría una segunda transición —rechazada con 409— al sincronizar.
 * Por eso en línea sólo se avisa a las demás pantallas; la cola se usa cuando
 * no había internet y el cambio todavía debe enviarse.
 */
export async function difundirCambioEstadoCocina(
  pedidoId: string,
  accion: AccionEstadoCocina,
): Promise<void> {
  const internals = tauri();
  if (!internals) return;
  try {
    await internals.invoke("difundir_cambio_estado", { pedidoId, accion });
  } catch (error) {
    console.warn("No se pudo difundir el cambio de estado", error);
  }
}
