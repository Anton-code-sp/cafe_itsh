import { AlertTriangle } from "lucide-react";
import type { ConflictoMenu } from "../lib/syncLocal";
import { Button } from "./ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";

interface ConflictDialogProps {
  conflictos: ConflictoMenu[];
  open: boolean;
  onClose: () => void;
  onEntendido: (operacionId: string) => void;
  onReintentar: (operacionId: string) => void;
}

/**
 * Aviso de cambios ajenos (US3, T038). No ofrece "guardar de todos modos",
 * porque eso sobrescribiría silenciosamente lo que otra persona hizo desde la
 * web. "Reintentar envío" recupera el cambio local con su clave original; "Sólo
 * cerrar" deja el aviso pendiente para revisarlo después.
 */
export function ConflictDialog({
  conflictos,
  open,
  onClose,
  onEntendido,
  onReintentar,
}: ConflictDialogProps) {
  if (conflictos.length === 0) return null;

  return (
    <Dialog open={open} onOpenChange={(siguiente) => !siguiente && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <AlertTriangle className="h-5 w-5 shrink-0 text-error" aria-hidden />
            El menú cambió mientras estabas sin conexión
          </DialogTitle>
          <DialogDescription>
            Nadie sobrescribió tu cambio. Revisa estos datos en el administrador antes de volver a
            enviarlos.
          </DialogDescription>
        </DialogHeader>

        <ul className="max-h-72 space-y-3 overflow-y-auto" role="list">
          {conflictos.map((conflicto) => (
            <li
              key={conflicto.operacionId}
              className="rounded-lg border border-outline-variant bg-surface-container-low p-3"
            >
              <p className="text-title-md font-semibold text-on-surface">{conflicto.platillo}</p>
              <p className="mt-1 text-sm text-on-surface-variant">{conflicto.mensaje}</p>
              <p className="mt-2 text-caption text-on-surface-variant">
                {conflicto.valorRemoto
                  ? `Valor en la web: ${conflicto.valorRemoto}`
                  : "La web no envió el valor exacto en la respuesta; verifícalo en el administrador."}
              </p>
            </li>
          ))}
        </ul>

        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            onClick={() => conflictos.forEach((c) => onEntendido(c.operacionId))}
          >
            Sólo cerrar
          </Button>
          <Button
            type="button"
            onClick={() => conflictos.forEach((c) => onReintentar(c.operacionId))}
          >
            Reintentar envío
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
