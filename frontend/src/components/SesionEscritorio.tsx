/**
 * Sesión persistida al reabrir el escritorio (fix round 1, Important 1).
 *
 * El estado `EstadoSesion` de Tauri nace vacío en cada proceso, mientras que
 * el JWT sigue en `localStorage`. Este componente registra ese mismo token en
 * el núcleo al arrancar, sin pedir un login nuevo. Si el rol no es del
 * personal, limpia la sesión y lleva a `/login` con un mensaje claro, sin
 * dejar al usuario en un bucle ni en una ruta inexistente.
 *
 * Fix round 2 (Important 3): este componente se monta fuera de `<Routes>`, así
 * que también corre en `/privacidad` y `/login`. En esas rutas públicas se omite
 * la validación: un alumno con sesión persistida debe poder leer la política sin
 * que el escritorio lo desloguee ni lo saque de la página. En rutas protegidas
 * el comportamiento no cambia.
 */
import { useEffect } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { useAuth } from "../lib/auth-context";
import { getToken, registrarSesionEnEscritorio } from "../lib/api";

const RUTAS_PUBLICAS = ["/login", "/privacidad"];

export function SesionEscritorio() {
  const { user, logout } = useAuth();
  const navigate = useNavigate();
  const { pathname } = useLocation();

  useEffect(() => {
    if (RUTAS_PUBLICAS.includes(pathname)) return;
    if (!user) return;
    const token = getToken();
    if (!token) return;
    let cancelado = false;

    registrarSesionEnEscritorio(token, user.rol).catch((error: unknown) => {
      if (cancelado) return;
      const mensaje =
        error instanceof Error
          ? error.message
          : "Acceso denegado: este rol no puede usar la app de escritorio";
      logout();
      navigate("/login", { replace: true, state: { error: mensaje } });
    });

    return () => {
      cancelado = true;
    };
  }, [user, logout, navigate, pathname]);

  return null;
}
