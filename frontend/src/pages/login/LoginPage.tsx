import { useState } from "react";
import type { FormEvent } from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { Eye, EyeOff } from "lucide-react";
import { useAuth } from "../../lib/auth-context";
import { Button } from "../../components/ui/button";
import { Input } from "../../components/ui/input";
import { Label } from "../../components/ui/label";
import { RegisterForm } from "./RegisterForm";

export function LoginPage() {
  const { login, homePath } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const [correo, setCorreo] = useState("");
  const [password, setPassword] = useState("");
  const [mostrarPassword, setMostrarPassword] = useState(false);
  // Mensaje de la sesión persistida que el núcleo Tauri rechazó al arrancar.
  const [error, setError] = useState<string | null>(
    (location.state as { error?: string } | null)?.error ?? null,
  );
  const [loading, setLoading] = useState(false);
  const [showRegister, setShowRegister] = useState(false);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const user = await login(correo.trim(), password);
      navigate(homePath(user.rol), { replace: true });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Error al iniciar sesión");
    } finally {
      setLoading(false);
    }
  }

  if (showRegister) {
    return (
      <main className="flex min-h-screen items-center justify-center bg-surface p-4">
        <div className="w-full max-w-md rounded-xl border border-outline-variant bg-white p-8 shadow-lg">
          <RegisterForm onRegistered={() => setShowRegister(false)} />
        </div>
      </main>
    );
  }

  return (
    <main className="flex min-h-screen items-center justify-center bg-surface p-4">
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-md rounded-xl border border-outline-variant bg-white p-8 shadow-lg"
      >
        <h1 className="mb-1 font-display text-headline-lg text-on-surface">
          Cafetería ITSH
        </h1>
        <p className="mb-6 text-sm text-on-surface-variant">
          Sistema de pedidos anticipados
        </p>

        {error && (
          <p
            role="alert"
            className="mb-4 rounded-md bg-error-container p-3 text-sm text-on-error-container"
          >
            {error}
          </p>
        )}

        <Label className="mb-1 block" htmlFor="correo">
          Correo
        </Label>
        <Input
          id="correo"
          type="email"
          required
          autoComplete="email"
          value={correo}
          onChange={(e) => setCorreo(e.target.value)}
          className="mb-4"
        />

        <Label className="mb-1 block" htmlFor="password">
          Contraseña
        </Label>
        <div className="relative mb-6">
          <Input
            id="password"
            type={mostrarPassword ? "text" : "password"}
            required
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="pr-12"
          />
          <button
            type="button"
            aria-label={mostrarPassword ? "Ocultar contraseña" : "Mostrar contraseña"}
            aria-pressed={mostrarPassword}
            onClick={() => setMostrarPassword((visible) => !visible)}
            className="absolute inset-y-0 right-0 flex h-11 w-11 items-center justify-center rounded-md text-on-surface-variant transition-colors hover:bg-surface-container-high"
          >
            {mostrarPassword ? (
              <EyeOff className="h-5 w-5" aria-hidden />
            ) : (
              <Eye className="h-5 w-5" aria-hidden />
            )}
          </button>
        </div>

        <Button type="submit" disabled={loading} className="w-full">
          {loading ? "Entrando…" : "Iniciar sesión"}
        </Button>

        <button
          type="button"
          onClick={() => setShowRegister(true)}
          className="mt-4 h-11 w-full text-sm text-primary underline underline-offset-4 hover:text-on-primary-container"
        >
          ¿No tienes cuenta? Regístrate
        </button>

        <Link
          to="/privacidad"
          className="flex min-h-11 items-center justify-center text-sm text-primary underline underline-offset-4 hover:text-on-primary-container"
        >
          Política de privacidad
        </Link>
      </form>
    </main>
  );
}
