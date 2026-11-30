import { NavLink } from "react-router-dom";
import { KeyRound, type LucideIcon } from "lucide-react";
import { debeMostrarCambioContrasena } from "../../lib/api";
import { useAuth } from "../../lib/auth-context";

export interface BottomBarTab {
  to: string;
  label: string;
  icon: LucideIcon;
  badge?: number;
  end?: boolean;
  /** Nombre accesible cuando la etiqueta visible es abreviada. */
  ariaLabel?: string;
}

interface BottomBarProps {
  tabs: BottomBarTab[];
}

/** Barra inferior (≥56 px) para caja y cliente en móvil. */
export function BottomBar({ tabs }: BottomBarProps) {
  const { user } = useAuth();
  const visibles: BottomBarTab[] = debeMostrarCambioContrasena(user?.rol)
    ? [
        ...tabs,
        {
          to: "/cambiar-contraseña",
          label: "Contraseña",
          icon: KeyRound,
          ariaLabel: "Cambiar contraseña",
        },
      ]
    : tabs;

  return (
    <nav
      aria-label="Navegación principal"
      className="fixed inset-x-0 bottom-0 z-30 grid h-14 border-t border-outline-variant bg-surface-container-low shadow-[0_-2px_8px_rgba(28,25,23,0.08)] md:hidden"
      style={{ gridTemplateColumns: `repeat(${visibles.length}, minmax(0, 1fr))` }}
    >
      {visibles.map(({ to, label, icon: Icon, badge, end, ariaLabel }) => (
        <NavLink
          key={to}
          to={to}
          end={end}
          aria-label={ariaLabel}
          className={({ isActive }) =>
            `relative flex h-14 min-w-11 flex-col items-center justify-center gap-0.5 transition-colors ${
              isActive ? "font-semibold text-primary" : "text-on-surface-variant"
            }`
          }
        >
          <span className="relative">
            <Icon className="h-5 w-5" aria-hidden />
            {typeof badge === "number" && badge > 0 && (
              <span
                aria-label={`${badge} pendientes`}
                className="absolute -right-2 -top-1.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[10px] font-bold leading-none text-on-primary"
              >
                {badge > 9 ? "9+" : badge}
              </span>
            )}
          </span>
          <span className="text-caption">{label}</span>
        </NavLink>
      ))}
    </nav>
  );
}
