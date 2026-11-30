const TOKEN_KEY = "cafe_token";
const USER_KEY = "cafe_user";

export interface SessionUser {
  id: number;
  nombre: string;
  correo: string;
  rol: string;
}

/**
 * `motivo` distingue dos errores con status 0 que antes eran indistinguibles:
 * - `configuracion`: falta API_URL en el equipo (nunca debe generar un cobro local).
 * - `red`: fetch() falló de verdad (único caso que autoriza encolar el cobro).
 */
export type MotivoApiError = "configuracion" | "red";

export class ApiError extends Error {
  readonly status: number;
  readonly motivo: MotivoApiError | null;

  constructor(status: number, message: string, motivo: MotivoApiError | null = null) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.motivo = motivo;
  }
}

/**
 * Única fuente de verdad para decidir si una operación falló por falta de red.
 * Se comprueba primero el `motivo`: un `ApiError(0)` de configuración NO debe
 * enmascararse como caída de red aunque `navigator.onLine` sea false.
 */
export function esFalloDeRed(err: unknown): boolean {
  if (err instanceof ApiError) return err.status === 0 && err.motivo === "red";
  if (typeof navigator !== "undefined" && navigator.onLine === false) return true;
  if (err instanceof TypeError) return true;
  return err instanceof Error && /fetch|network/i.test(err.message);
}

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function getStoredUser(): SessionUser | null {
  const raw = localStorage.getItem(USER_KEY);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as SessionUser;
  } catch {
    return null;
  }
}

export function setSession(token: string, user: SessionUser): void {
  localStorage.setItem(TOKEN_KEY, token);
  localStorage.setItem(USER_KEY, JSON.stringify(user));
}

export function clearSession(): void {
  localStorage.removeItem(TOKEN_KEY);
  localStorage.removeItem(USER_KEY);
  const puente = tauri();
  if (puente) void puente.invoke("cerrar_sesion").catch(() => undefined);
}

/**
 * Pasa el mismo JWT del login al núcleo Tauri: así la cola sincroniza con la
 * sesión del turno tanto en la web como en el escritorio (US4, T041).
 * Si el núcleo rechaza el rol, se traduce a un mensaje claro: nunca se muestra
 * el error interno del comando (fix round 1, Important 3).
 */
export async function registrarSesionEnEscritorio(token: string, rol: string): Promise<void> {
  const puente = tauri();
  if (!puente) return;
  try {
    await puente.invoke("iniciar_sesion", { token, rol });
  } catch (error) {
    const detalle = error instanceof Error ? error.message : String(error);
    if (/rol/i.test(detalle)) {
      throw new ApiError(403, "Acceso denegado: este rol no puede usar la app de escritorio");
    }
    throw new ApiError(0, "No se pudo iniciar la sesión en el escritorio. Inténtalo de nuevo.");
  }
}

/** Cambia la propia contraseña; el JWT vigente sigue siendo válido. */
export function cambiarContrasena(
  passwordActual: string,
  passwordNueva: string,
): Promise<void> {
  return api<void>("/auth/change-password", {
    method: "POST",
    body: { passwordActual, passwordNueva },
    // Un 401 aquí significa "contraseña actual incorrecta", no sesión caducada.
    mantenerSesionEn401: true,
  });
}

interface ApiOptions {
  method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
  body?: unknown;
  /** UUID generado en el cliente; se reutiliza en los reintentos de la cola. */
  idempotencyKey?: string;
  /** Un 401 propio del endpoint (credenciales incorrectas) no cierra la sesión. */
  mantenerSesionEn401?: boolean;
}

interface TauriInternals {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

function tauri(): TauriInternals | null {
  if (typeof window === "undefined") return null;
  const global = window as Window & { __TAURI_INTERNALS__?: TauriInternals };
  return global.__TAURI_INTERNALS__ ?? null;
}

/** true cuando la interfaz corre en Tauri; allí no hay clientes (US4, T042). */
export function esEscritorio(): boolean {
  return tauri() !== null;
}

/** Personal que puede entrar al escritorio; los clientes sólo usan la web. */
export const ROLES_ESCRITORIO = ["administrador", "cajero", "cocinero"];

/**
 * El enlace de cambio de contraseña aparece en los cuatro roles en la web y
 * sólo en el personal operativo en Tauri, donde `usuario` no tiene escritorio.
 */
export function debeMostrarCambioContrasena(rol: string | null | undefined): boolean {
  if (!rol) return false;
  return !esEscritorio() || ROLES_ESCRITORIO.includes(rol);
}

export interface EstadoConfiguracion {
  listo: boolean;
  faltan: string[];
  apiUrl: string | null;
  ruta: string;
  mensaje: string;
}

/** Estado del archivo `app_data_dir/config.json`; nunca contiene el wsToken. */
export async function estadoConfiguracion(): Promise<EstadoConfiguracion | null> {
  const puente = tauri();
  if (!puente) return null;
  try {
    return await puente.invoke<EstadoConfiguracion>("estado_configuracion");
  } catch {
    return null;
  }
}

let baseApi: Promise<string> | null = null;

/**
 * La web llama al mismo origen (`/api`). Tauri sirve la interfaz por su
 * protocolo local, así que la URL se obtiene del núcleo: es la misma `API_URL`
 * que usa la cola al sincronizar. Se guarda en caché para no repetir el IPC.
 */
function urlBase(): Promise<string> {
  const puente = tauri();
  if (!puente) return Promise.resolve("");
  if (!baseApi) {
    baseApi = puente
      .invoke<{ url: string }>("configuracion_api")
      .then((config) => config.url.replace(/\/+$/, ""))
      .catch(() => {
        baseApi = null;
        return "";
      });
  }
  return baseApi;
}

export async function api<T>(path: string, options: ApiOptions = {}): Promise<T> {
  const base = await urlBase();
  if (tauri() && !base) {
    throw new ApiError(
      0,
      "La conexión con la cafetería no está configurada en este equipo. Pide al administrador que la revise.",
      "configuracion",
    );
  }

  const headers: Record<string, string> = { "Content-Type": "application/json" };
  // El JWT es el mismo en web y escritorio: se guarda en el almacenamiento de
  // la WebView con las mismas claves y viaja en cada petición (US4, T041).
  const token = getToken();
  if (token) headers.Authorization = `Bearer ${token}`;
  if (options.idempotencyKey !== undefined) {
    headers["X-Idempotency-Key"] = options.idempotencyKey;
  }

  let res: Response;
  try {
    res = await fetch(`${base}/api${path}`, {
      method: options.method ?? "GET",
      headers,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
    });
  } catch {
    // Nunca se muestra el error de red original: puede contener rutas o
    // detalles internos (US4, T043 / FR-011).
    throw new ApiError(
      0,
      "Sin conexión con la cafetería. Revisa tu red e inténtalo de nuevo.",
      "red",
    );
  }

  if (res.status === 401 && !options.mantenerSesionEn401) {
    clearSession();
    if (!window.location.pathname.startsWith("/login")) {
      window.location.href = "/login";
    }
  }

  const data = (await res.json().catch(() => ({}))) as { error?: string };

  if (!res.ok) {
    throw new ApiError(
      res.status,
      res.status >= 500
        ? "El servidor no está disponible ahora. Inténtalo de nuevo más tarde."
        : data.error ?? "No se pudo completar la acción. Inténtalo de nuevo.",
    );
  }

  return data as T;
}

export interface MenuItem {
  id: number;
  nombre: string;
  categoria: string | null;
  descripcion: string | null;
  precio: string;
  disponible: boolean;
  especial: boolean;
}

export interface MenuResponse {
  fecha: string;
  items: MenuItem[];
}

export interface Dish {
  id: number;
  nombre: string;
  categoria: string | null;
  descripcion: string | null;
  activo: boolean;
}

export interface DishInput {
  nombre: string;
  categoria?: string;
  descripcion?: string;
}

export interface DishChanges {
  nombre?: string;
  categoria?: string;
  descripcion?: string;
  activo?: boolean;
}

export interface MenuDayRow {
  id: number;
  nombre: string;
  precio: string;
  disponible: boolean;
  especial: boolean;
  disponible_en_catalogo: boolean;
}

export interface MenuDayResponse {
  fecha: string;
  items: MenuDayRow[];
}

export interface PublishMenuDayInput {
  fecha: string;
  platilloId: number;
  precio: number | string;
  especial?: boolean;
}

export interface MenuDayChanges {
  precio?: number | string;
  disponible?: boolean;
  especial?: boolean;
}

export function getMenu(fecha?: string): Promise<MenuResponse> {
  return api<MenuResponse>(fecha ? `/menu?fecha=${encodeURIComponent(fecha)}` : "/menu");
}

export function getDishes(): Promise<{ dishes: Dish[] }> {
  return api<{ dishes: Dish[] }>("/dishes");
}

export function createDish(body: DishInput): Promise<Dish> {
  return api<Dish>("/dishes", { method: "POST", body });
}

export function updateDish(id: number, body: DishChanges): Promise<Dish> {
  return api<Dish>(`/dishes/${id}`, { method: "PATCH", body });
}

export function getMenuDay(fecha?: string): Promise<MenuDayResponse> {
  return api<MenuDayResponse>(
    fecha ? `/admin/menu-day?fecha=${encodeURIComponent(fecha)}` : "/admin/menu-day",
  );
}

export function publishMenuDay(body: PublishMenuDayInput): Promise<MenuDayRow> {
  return api<MenuDayRow>("/admin/menu-day", { method: "POST", body });
}

export function updateMenuDayRow(id: number, body: MenuDayChanges): Promise<MenuDayRow> {
  return api<MenuDayRow>(`/admin/menu-day/${id}`, { method: "PATCH", body });
}

export interface CopiarMenuDiaResultado {
  copiados: number;
  omitidos: number;
}

/** Repite el menú de una fecha en otra; los platillos ya publicados se conservan. */
export function copiarMenuDia(
  fechaOrigen: string,
  fechaDestino: string,
): Promise<CopiarMenuDiaResultado> {
  return api<CopiarMenuDiaResultado>("/admin/menu-day/copy", {
    method: "POST",
    body: { fechaOrigen, fechaDestino },
  });
}

export interface OrderItemInput {
  menuDiaId: number;
  cantidad: number;
}

export interface QuoteItem {
  menuDiaId: number;
  nombre: string;
  cantidad: number;
  precio: string;
  subtotal: string;
}

export interface Quote {
  items: QuoteItem[];
  total: string;
  canOrder: boolean;
  reason: string | null;
}

export interface CreatedOrder {
  order: {
    id: number;
    numero: string;
    estado: string;
    total: string;
    fechaRecoleccion: string | null;
  };
  payment: { reference: string; status: string };
}

export interface OrderDetail {
  id: number;
  numero: string;
  estado: string;
  total: string;
  items: Array<{ nombre: string; cantidad: number; precioUnitario: string; subtotal: string }>;
  pago: { referencia: string; monto: string; metodo: string; fecha: string } | null;
}

export function quoteOrder(items: OrderItemInput[]): Promise<Quote> {
  const qs = items.map((i) => `${i.menuDiaId}:${i.cantidad}`).join(",");
  return api<Quote>(`/orders/quote?items=${encodeURIComponent(qs)}`);
}

export function createOrder(
  items: OrderItemInput[],
  idempotencyKey?: string,
): Promise<CreatedOrder> {
  return api<CreatedOrder>("/orders", { method: "POST", body: { items }, idempotencyKey });
}

export function getOrder(id: number): Promise<OrderDetail> {
  return api<OrderDetail>(`/orders/${id}`);
}

export function cancelOrder(id: number): Promise<OrderDetail> {
  return api<OrderDetail>(`/orders/${id}/cancel`, { method: "POST" });
}

export function confirmPayment(orderId: number): Promise<{
  order: { id: number; numero: string; estado: string; total: string };
  pago: { referencia: string; monto: string };
}> {
  return api(`/payments/${orderId}/confirm`, { method: "POST" });
}

export interface CreatedCounterOrder {
  order: {
    id: number;
    numero: string;
    tipo: string;
    estado: string;
    total: string;
  };
  pago: { metodo: string; monto: string };
}

export interface RecentCounterOrder {
  id: number;
  numero: string;
  estado: string;
  total: string;
  creadoEn: string;
}

export function createCounterOrder(
  body: {
    clienteNombre?: string;
    items: OrderItemInput[];
    montoRecibido: string | number;
  },
  idempotencyKey?: string,
): Promise<CreatedCounterOrder> {
  return api<CreatedCounterOrder>("/counter/orders", {
    method: "POST",
    body,
    idempotencyKey,
  });
}

export function listRecentCounterOrders(): Promise<{ orders: RecentCounterOrder[] }> {
  return api<{ orders: RecentCounterOrder[] }>("/counter/orders/recent");
}

export function undoCounterOrder(id: number): Promise<{ order: { id: number; estado: string } }> {
  return api<{ order: { id: number; estado: string } }>(`/counter/orders/${id}/undo`, {
    method: "POST",
  });
}

export interface ReadyPickupOrder {
  id: number;
  numero: string;
  tipo: string;
  total: string;
  clienteNombre: string | null;
  creadoEn: string;
  fechaRecoleccion: string | null;
  items: Array<{ nombre: string; cantidad: number }>;
}

export function listReadyOrders(): Promise<{ orders: ReadyPickupOrder[] }> {
  return api<{ orders: ReadyPickupOrder[] }>("/counter/orders/ready");
}

export function deliverOrder(id: number): Promise<{ order: { id: number; estado: string } }> {
  return api<{ order: { id: number; estado: string } }>(`/counter/orders/${id}/deliver`, {
    method: "POST",
  });
}

export function cancelReadyOrder(id: number): Promise<{ order: { id: number; estado: string } }> {
  return api<{ order: { id: number; estado: string } }>(`/counter/orders/${id}/cancel`, {
    method: "POST",
  });
}

export interface KitchenOrder {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  clienteNombre: string | null;
  creadoEn: string;
  /** Solo anticipados: hora comprometida de recolección (HH:MM). */
  horaRecoleccion: string | null;
  minutosEspera: number;
  items: Array<{ nombre: string; cantidad: number }>;
  /** Copia local mostrada sin conexión (US2, T029). */
  sinActualizar?: boolean;
  /** Pedido de la cola local: aún no tiene id en la API (US2). */
  soloLectura?: boolean;
}

export function getKitchenQueue(): Promise<{ orders: KitchenOrder[] }> {
  return api<{ orders: KitchenOrder[] }>("/kitchen/orders");
}

export function startOrder(
  id: number,
  idempotencyKey?: string,
): Promise<{ order: { id: number; estado: string } }> {
  return api<{ order: { id: number; estado: string } }>(`/kitchen/orders/${id}/start`, {
    method: "POST",
    idempotencyKey,
  });
}

export function readyOrder(
  id: number,
  idempotencyKey?: string,
): Promise<{ order: { id: number; estado: string } }> {
  return api<{ order: { id: number; estado: string } }>(`/kitchen/orders/${id}/ready`, {
    method: "POST",
    idempotencyKey,
  });
}

export interface MyOrderSummary {
  id: number;
  numero: string;
  tipo: string;
  estado: string;
  total: string;
  creadoEn: string;
  fechaRecoleccion: string | null;
}

export function getMyOrders(): Promise<{ orders: MyOrderSummary[] }> {
  return api<{ orders: MyOrderSummary[] }>("/my-orders");
}

export interface MyOrderDetail {
  order: {
    id: number;
    numero: string;
    tipo: string;
    estado: string;
    total: string;
  };
  items: Array<{ nombre: string; cantidad: number; subtotal: string }>;
  historial: Array<{ estado: string; en: string }>;
}

export function getMyOrder(id: number): Promise<MyOrderDetail> {
  return api<MyOrderDetail>(`/my-orders/${id}`);
}

export interface OrderNotification {
  canal: string;
  asunto: string | null;
  estadoEnvio: string;
  creadoEn: string;
}

export function getOrderNotifications(
  id: number,
): Promise<{ notifications: OrderNotification[] }> {
  return api<{ notifications: OrderNotification[] }>(`/my-orders/${id}/notifications`);
}

export interface SalesReport {
  rango: { desde: string; hasta: string };
  resumen: { pedidos: number; monto: string };
  porEstado: Array<{ estado: string; pedidos: number; monto: string }>;
  porTipo: Array<{ tipo: string; pedidos: number; monto: string }>;
}

export function getSalesReport(desde: string, hasta: string): Promise<SalesReport> {
  return api<SalesReport>(
    `/admin/reports/sales?desde=${encodeURIComponent(desde)}&hasta=${encodeURIComponent(hasta)}`,
  );
}
