/**
 * Aviso de setup del escritorio instalado (Critical 4).
 *
 * El MSI no hereda API_URL/WS_TOKEN. El núcleo las lee de `config.json` en
 * app_data_dir; si faltan, este aviso dice qué editar y dónde, sin mostrar
 * secretos ni detener el arranque de la interfaz.
 */
import { useEffect, useState } from "react";
import { AlertTriangle } from "lucide-react";
import { esEscritorio, estadoConfiguracion, type EstadoConfiguracion } from "../lib/api";

export function ConfiguracionEscritorio() {
  const [estado, setEstado] = useState<EstadoConfiguracion | null>(null);

  useEffect(() => {
    if (!esEscritorio()) return;
    let cancelado = false;
    void estadoConfiguracion().then((valor) => {
      if (!cancelado) setEstado(valor);
    });
    return () => {
      cancelado = true;
    };
  }, []);

  if (!estado || estado.listo) return null;

  return (
    <div
      role="alert"
      className="m-2 flex flex-wrap items-center gap-2 rounded-lg bg-error-container p-3 text-sm text-on-error-container"
    >
      <AlertTriangle className="h-5 w-5 shrink-0" aria-hidden />
      <span className="font-semibold">Configuración incompleta del escritorio.</span>
      <span>{estado.mensaje}</span>
      {estado.faltan.length > 0 && (
        <span className="font-mono text-xs">Faltan: {estado.faltan.join(", ")}</span>
      )}
    </div>
  );
}
