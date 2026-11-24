import { useCallback, useEffect, useRef, useState } from "react";
import { AlertTriangle, CheckCircle2, RefreshCw } from "lucide-react";
import {
  consultarConflictosMenu,
  descartarConflictoMenu,
  hayPendientes,
  reintentarConflictoMenu,
  sincronizarAhora,
  type ConflictoMenu,
  type ResumenSync,
} from "../lib/syncLocal";
import { suscribirseAEventosLocales } from "../lib/websocketLocal";
import { ConflictDialog } from "./ConflictDialog";
import { Button } from "./ui/button";

type Tono = "info" | "exito" | "error";
interface Aviso {
  texto: string;
  tono: Tono;
}

const REVISION_MS = 20_000;
const DURACION_AVISO_MS = 12_000;

/**
 * Aviso de reconexión (US3, T035-T036). Aparece solo: se suscribe al WebSocket
 * local, escucha `online` y revisa la cola de forma periódica. El cajero no
 * necesita recargar ni confirmar nada para ver sus pedidos sincronizados.
 */
export function SyncStatusBanner() {
  const [aviso, setAviso] = useState<Aviso | null>(null);
  const [conflictos, setConflictos] = useState<ConflictoMenu[]>([]);
  const [dialogoAbierto, setDialogoAbierto] = useState(false);
  const enCurso = useRef(false);

  const cargarConflictos = useCallback(async () => {
    const lista = await consultarConflictosMenu();
    setConflictos(lista);
    if (lista.length > 0) setDialogoAbierto(true);
  }, []);

  const aplicarResumen = useCallback((resumen: ResumenSync) => {
    if (resumen.desacuerdosPrecio > 0) {
      setAviso({
        texto: `${resumen.desacuerdosPrecio} pedido(s) no sincronizaron: el precio vigente cambió desde el cobro. Revisa el monto recibido antes de reintentar.`,
        tono: "error",
      });
      return;
    }
    if (resumen.conflictos > 0) {
      setAviso({
        texto: `${resumen.conflictos} cambio(s) del menú necesitan revisión. No se sobrescribió nada.`,
        tono: "error",
      });
      return;
    }
    if (resumen.fallidas > 0) {
      setAviso({
        texto: `${resumen.fallidas} pedido(s) siguen en la cola; se reintentarán automáticamente.`,
        tono: "info",
      });
      return;
    }
    const confirmados = resumen.enviadas + resumen.duplicados;
    setAviso({
      texto:
        confirmados > 0
          ? `Conexión restablecida · ${confirmados} pedido(s) sincronizados.`
          : "Conexión restablecida · todo está al día.",
      tono: "exito",
    });
  }, []);

  const lanzarSincronizacion = useCallback(async (silencioso = false) => {
    if (enCurso.current) return;
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      setAviso({
        texto: "Sin conexión: los cambios quedan guardados en la cola local.",
        tono: "info",
      });
      return;
    }
    enCurso.current = true;
    try {
      if (!(await hayPendientes())) {
        if (!silencioso) setAviso({ texto: "Conexión restablecida · todo está al día.", tono: "exito" });
        return;
      }
      const resultado = await sincronizarAhora();
      if (resultado.tipo === "exito") {
        aplicarResumen(resultado.resumen);
        await cargarConflictos();
      } else {
        // Antes se devolvía null y el aviso "Sincronizando…" quedaba pegado.
        setAviso({ texto: resultado.mensaje, tono: "error" });
      }
    } finally {
      enCurso.current = false;
    }
  }, [aplicarResumen, cargarConflictos]);

  useEffect(() => {
    // Diferido un tick: la comprobación inicial lee la cola y el WS, y no debe
    // provocar una cascada de renders sincronizada con el montaje.
    const inicial = window.setTimeout(() => {
      void cargarConflictos();
      void lanzarSincronizacion(true);
    }, 0);

    const alConectar = () => {
      setAviso({ texto: "Conexión restablecida. Sincronizando pedidos…", tono: "info" });
      void lanzarSincronizacion();
    };
    window.addEventListener("online", alConectar);
    const temporizador = window.setInterval(() => {
      void lanzarSincronizacion();
    }, REVISION_MS);
    return () => {
      window.removeEventListener("online", alConectar);
      window.clearInterval(temporizador);
      window.clearTimeout(inicial);
    };
  }, [cargarConflictos, lanzarSincronizacion]);

  useEffect(
    () =>
      suscribirseAEventosLocales({
        alEvento: (evento) => {
          if (evento.tipo === "conexion.cambiada" && evento.payload.en_linea === true) {
            setAviso({ texto: "Conexión restablecida. Sincronizando pedidos…", tono: "info" });
            void lanzarSincronizacion();
          } else if (evento.tipo === "cola.sincronizada") {
            const datos = evento.payload as Partial<ResumenSync>;
            aplicarResumen({
              enviadas: Number(datos.enviadas ?? 0),
              duplicados: Number(datos.duplicados ?? 0),
              conflictos: Number(datos.conflictos ?? 0),
              fallidas: Number(datos.fallidas ?? 0),
              desacuerdosPrecio: Number(datos.desacuerdosPrecio ?? 0),
            });
            void cargarConflictos();
          }
        },
        alCambiarEstado: () => undefined,
        alReconectar: () => {
          void lanzarSincronizacion();
        },
      }),
    [aplicarResumen, cargarConflictos, lanzarSincronizacion],
  );

  useEffect(() => {
    if (!aviso || aviso.tono === "error") return;
    const temporizador = window.setTimeout(() => setAviso(null), DURACION_AVISO_MS);
    return () => window.clearTimeout(temporizador);
  }, [aviso]);

  const handleEntendido = useCallback(
    (operacionId: string) => {
      void descartarConflictoMenu(operacionId);
      const restantes = conflictos.filter((c) => c.operacionId !== operacionId);
      setConflictos(restantes);
      if (restantes.length === 0) setDialogoAbierto(false);
    },
    [conflictos],
  );

  const handleReintentar = useCallback(
    (operacionId: string) => {
      void reintentarConflictoMenu(operacionId).then((resuelto) => {
        if (!resuelto) return;
        setConflictos((previos) => previos.filter((c) => c.operacionId !== operacionId));
        setDialogoAbierto(false);
        void lanzarSincronizacion();
      });
    },
    [lanzarSincronizacion],
  );

  const icono = aviso?.tono === "exito" ? (
    <CheckCircle2 className="h-5 w-5 shrink-0" aria-hidden />
  ) : aviso?.tono === "error" ? (
    <AlertTriangle className="h-5 w-5 shrink-0" aria-hidden />
  ) : (
    <RefreshCw className="h-5 w-5 shrink-0" aria-hidden />
  );

  return (
    <>
      {conflictos.length > 0 ? (
        <div
          role="alert"
          className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-lg bg-error-container p-3 text-sm text-on-error-container"
        >
          <span className="flex items-center gap-2 font-semibold">
            <AlertTriangle className="h-5 w-5 shrink-0" aria-hidden />
            Hay {conflictos.length} cambio(s) del menú en conflicto. No se sobrescribió nada.
          </span>
          <Button type="button" variant="outline" onClick={() => setDialogoAbierto(true)}>
            Revisar conflictos
          </Button>
        </div>
      ) : (
        aviso && (
          <div
            role="status"
            aria-live="polite"
            className={`mb-4 flex items-center gap-2 rounded-lg p-3 text-sm font-semibold ${
              aviso.tono === "exito"
                ? "bg-primary-container text-on-primary-container"
                : "bg-secondary-container text-on-secondary-container"
            }`}
          >
            {icono}
            <span>{aviso.texto}</span>
          </div>
        )
      )}

      <ConflictDialog
        conflictos={conflictos}
        open={dialogoAbierto}
        onClose={() => setDialogoAbierto(false)}
        onEntendido={handleEntendido}
        onReintentar={handleReintentar}
      />
    </>
  );
}
