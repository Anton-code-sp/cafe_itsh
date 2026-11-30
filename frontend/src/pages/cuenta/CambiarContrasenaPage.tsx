import { useState } from "react";
import type { FormEvent } from "react";
import { useNavigate } from "react-router-dom";
import { Eye, EyeOff } from "lucide-react";
import { cambiarContrasena } from "../../lib/api";
import { useAuth } from "../../lib/auth-context";
import { Button } from "../../components/ui/button";
import { Input } from "../../components/ui/input";
import { Label } from "../../components/ui/label";

interface CampoPasswordProps {
  id: string;
  etiqueta: string;
  /** Nombre usado en la etiqueta accesible del botón de visibilidad. */
  nombre: string;
  autoComplete: string;
  valor: string;
  visible: boolean;
  onChange: (valor: string) => void;
  onAlternar: () => void;
}

function CampoPassword({
  id,
  etiqueta,
  nombre,
  autoComplete,
  valor,
  visible,
  onChange,
  onAlternar,
}: CampoPasswordProps) {
  return (
    <div className="mb-4">
      <Label className="mb-1 block" htmlFor={id}>
        {etiqueta}
      </Label>
      <div className="relative">
        <Input
          id={id}
          type={visible ? "text" : "password"}
          required
          autoComplete={autoComplete}
          value={valor}
          onChange={(e) => onChange(e.target.value)}
          className="pr-12"
        />
        <button
          type="button"
          aria-label={`${visible ? "Ocultar" : "Mostrar"} ${nombre}`}
          aria-pressed={visible}
          onClick={onAlternar}
          className="absolute inset-y-0 right-0 flex h-11 w-11 items-center justify-center rounded-md text-on-surface-variant transition-colors hover:bg-surface-container-high"
        >
          {visible ? (
            <EyeOff className="h-5 w-5" aria-hidden />
          ) : (
            <Eye className="h-5 w-5" aria-hidden />
          )}
        </button>
      </div>
    </div>
  );
}

export function CambiarContrasenaPage() {
  const { user, homePath } = useAuth();
  const navigate = useNavigate();
  const [passwordActual, setPasswordActual] = useState("");
  const [passwordNueva, setPasswordNueva] = useState("");
  const [confirmacion, setConfirmacion] = useState("");
  const [visibles, setVisibles] = useState({
    actual: false,
    nueva: false,
    confirmacion: false,
  });
  const [error, setError] = useState<string | null>(null);
  const [exito, setExito] = useState<string | null>(null);
  const [guardando, setGuardando] = useState(false);

  function alternar(campo: keyof typeof visibles) {
    setVisibles((estado) => ({ ...estado, [campo]: !estado[campo] }));
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setExito(null);

    if (!passwordActual) {
      setError("Escribe tu contraseña actual.");
      return;
    }
    if (passwordNueva.length < 8) {
      setError("La nueva contraseña debe tener al menos 8 caracteres.");
      return;
    }
    if (passwordNueva !== confirmacion) {
      setError("La confirmación no coincide con la nueva contraseña.");
      return;
    }

    setGuardando(true);
    try {
      await cambiarContrasena(passwordActual, passwordNueva);
      setPasswordActual("");
      setPasswordNueva("");
      setConfirmacion("");
      setVisibles({ actual: false, nueva: false, confirmacion: false });
      setExito("Contraseña actualizada. Tu sesión actual sigue siendo válida.");
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "No se pudo cambiar la contraseña. Inténtalo de nuevo.",
      );
    } finally {
      setGuardando(false);
    }
  }

  return (
    <main className="flex min-h-screen items-center justify-center bg-surface p-4">
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-md rounded-xl border border-outline-variant bg-white p-8 shadow-lg"
      >
        <h1 className="mb-1 font-display text-headline-lg text-on-surface">
          Cambiar contraseña
        </h1>
        <p className="mb-6 text-sm text-on-surface-variant">
          Actualiza la contraseña de tu cuenta.
        </p>
        {user && (
          <p className="mb-4 truncate text-caption text-on-surface-variant">
            Sesión de {user.correo}
          </p>
        )}

        {error && (
          <p
            role="alert"
            className="mb-4 rounded-md bg-error-container p-3 text-sm text-on-error-container"
          >
            {error}
          </p>
        )}
        {exito && (
          <p
            role="status"
            className="mb-4 rounded-md bg-primary-container p-3 text-sm text-on-primary-container"
          >
            {exito}
          </p>
        )}

        <CampoPassword
          id="password-actual"
          etiqueta="Contraseña actual"
          nombre="contraseña actual"
          autoComplete="current-password"
          valor={passwordActual}
          visible={visibles.actual}
          onChange={setPasswordActual}
          onAlternar={() => alternar("actual")}
        />
        <CampoPassword
          id="password-nueva"
          etiqueta="Nueva contraseña"
          nombre="nueva contraseña"
          autoComplete="new-password"
          valor={passwordNueva}
          visible={visibles.nueva}
          onChange={setPasswordNueva}
          onAlternar={() => alternar("nueva")}
        />
        <CampoPassword
          id="password-confirmacion"
          etiqueta="Confirmar contraseña"
          nombre="confirmación"
          autoComplete="new-password"
          valor={confirmacion}
          visible={visibles.confirmacion}
          onChange={setConfirmacion}
          onAlternar={() => alternar("confirmacion")}
        />

        <Button type="submit" disabled={guardando} className="w-full">
          {guardando ? "Guardando…" : "Guardar contraseña"}
        </Button>

        <button
          type="button"
          onClick={() => navigate(user ? homePath(user.rol) : "/login")}
          className="mt-4 flex min-h-11 w-full items-center justify-center rounded-md text-sm text-primary underline underline-offset-4 hover:text-on-primary-container"
        >
          Volver
        </button>
      </form>
    </main>
  );
}
