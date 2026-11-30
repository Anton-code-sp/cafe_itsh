import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { AuthProvider } from "./lib/auth";
import { CartProvider } from "./lib/cart";
import { esEscritorio, ROLES_ESCRITORIO } from "./lib/api";
import { ProtectedRoute } from "./components/ProtectedRoute";
import { SesionEscritorio } from "./components/SesionEscritorio";
import { ConfiguracionEscritorio } from "./components/ConfiguracionEscritorio";
import { LoginPage } from "./pages/login/LoginPage";
import { PrivacidadPage } from "./pages/publicas/PrivacidadPage";
import { CambiarContrasenaPage } from "./pages/cuenta/CambiarContrasenaPage";
import { AdminLayout } from "./pages/admin/AdminLayout";
import { AdminHomePage } from "./pages/admin/AdminHomePage";
import { UsersPage } from "./pages/admin/UsersPage";
import { DishesPage } from "./pages/admin/dishes/DishesPage";
import { MenuDayPage } from "./pages/admin/menu/MenuDayPage";
import { ReportsPage } from "./pages/admin/reports/ReportsPage";
import { CajaLayout } from "./pages/caja/CajaLayout";
import { CajaHomePage } from "./pages/caja/CajaHomePage";
import { CapturePage } from "./pages/caja/CapturePage";
import { CheckoutPage } from "./pages/caja/CheckoutPage";
import { DeliveriesPage } from "./pages/caja/DeliveriesPage";
import { CocinaLayout } from "./pages/cocina/CocinaLayout";
import { KitchenPage } from "./pages/cocina/KitchenPage";
import { MenuLayout } from "./pages/clientes/MenuLayout";
import { MenuPage } from "./pages/clientes/menu/MenuPage";
import { CartPage } from "./pages/clientes/cart/CartPage";
import { PaymentPage } from "./pages/clientes/checkout/PaymentPage";
import { OrderConfirmPage } from "./pages/clientes/orders/OrderConfirmPage";
import { MyOrdersPage } from "./pages/clientes/orders/MyOrdersPage";
import { MyOrderDetailPage } from "./pages/clientes/orders/MyOrderDetailPage";

export default function App() {
  // Tauri sirve la interfaz por protocolo local (http://tauri.localhost), no
  // por file://: el History API y el respaldo SPA siguen funcionando, así que
  // se conserva BrowserRouter para no romper la web (US4, T042).
  const escritorio = esEscritorio();

  return (
    <AuthProvider>
      <CartProvider>
        <BrowserRouter>
          <SesionEscritorio />
          <ConfiguracionEscritorio />
          <Routes>
            <Route path="/login" element={<LoginPage />} />

            {/* Pública: se abre sin sesión, antes de cualquier ProtectedRoute. */}
            <Route path="/privacidad" element={<PrivacidadPage />} />

            {/* Cualquier rol con sesión puede cambiar su contraseña; en Tauri
                tampoco se filtra aquí porque `usuario` no tiene escritorio. */}
            <Route element={<ProtectedRoute />}>
              <Route path="/cambiar-contraseña" element={<CambiarContrasenaPage />} />
            </Route>

            <Route
              element={
                <ProtectedRoute roles={escritorio ? ROLES_ESCRITORIO : undefined} />
              }
            >
              {!escritorio && (
                <>
                  <Route path="/menu" element={<MenuLayout />}>
                    <Route index element={<MenuPage />} />
                  </Route>
                  <Route path="/cart" element={<MenuLayout />}>
                    <Route index element={<CartPage />} />
                  </Route>
                  <Route path="/checkout" element={<MenuLayout />}>
                    <Route index element={<PaymentPage />} />
                  </Route>
                  <Route path="/orders/:id" element={<MenuLayout />}>
                    <Route index element={<OrderConfirmPage />} />
                  </Route>
                  <Route path="/mis-pedidos" element={<MenuLayout />}>
                    <Route index element={<MyOrdersPage />} />
                  </Route>
                  <Route path="/mis-pedidos/:id" element={<MenuLayout />}>
                    <Route index element={<MyOrderDetailPage />} />
                  </Route>
                </>
              )}

              <Route element={<ProtectedRoute roles={["administrador"]} />}>
                <Route path="/admin" element={<AdminLayout />}>
                  <Route index element={<AdminHomePage />} />
                  <Route path="usuarios" element={<UsersPage />} />
                  <Route path="platillos" element={<DishesPage />} />
                  <Route path="menu-dia" element={<MenuDayPage />} />
                  <Route path="reportes" element={<ReportsPage />} />
                </Route>
              </Route>

              <Route element={<ProtectedRoute roles={["cajero"]} />}>
                <Route path="/caja" element={<CajaLayout />}>
                  <Route index element={<CajaHomePage />} />
                  <Route path="capturar" element={<CapturePage />} />
                  <Route path="cobro" element={<CheckoutPage />} />
                  <Route path="entregas" element={<DeliveriesPage />} />
                </Route>
              </Route>

              <Route element={<ProtectedRoute roles={["cocinero"]} />}>
                <Route path="/cocina" element={<CocinaLayout />}>
                  <Route index element={<KitchenPage />} />
                </Route>
              </Route>
            </Route>

            <Route
              path="*"
              element={<Navigate to={escritorio ? "/login" : "/menu"} replace />}
            />
          </Routes>
        </BrowserRouter>
      </CartProvider>
    </AuthProvider>
  );
}
