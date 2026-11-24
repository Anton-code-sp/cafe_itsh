import { Outlet } from "react-router-dom";
import { CalendarDays, ClipboardList, Home, Users, UtensilsCrossed } from "lucide-react";
import { RoleNavDrawer, type NavItem } from "../../components/nav/RoleNavDrawer";
import { SyncStatusBanner } from "../../components/SyncStatusBanner";

const NAV_ITEMS: NavItem[] = [
  { to: "/admin", label: "Inicio", icon: Home, end: true },
  { to: "/admin/usuarios", label: "Usuarios", icon: Users },
  { to: "/admin/platillos", label: "Platillos", icon: UtensilsCrossed },
  { to: "/admin/menu-dia", label: "Menú del día", icon: CalendarDays },
  { to: "/admin/reportes", label: "Reportes", icon: ClipboardList },
];

export function AdminLayout() {
  return (
    <RoleNavDrawer title="Cafetería ITSH · Admin" items={NAV_ITEMS} contentClassName="max-w-5xl pb-8">
      {/* Important 7: el productor de `cambio_menu` vive aquí, así que el
          aviso de conflictos y de reconexión también debe estar en /admin. */}
      <SyncStatusBanner />
      <Outlet />
    </RoleNavDrawer>
  );
}
