/**
 * Política de privacidad (T001).
 *
 * Página pública y estática: no consume la API ni muestra datos reales de
 * usuarios. Se registra fuera de `ProtectedRoute` para que pueda abrirse sin
 * sesión, tanto en la web como en el escritorio (mismo bundle de `App`).
 */
import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { Card, CardContent, CardHeader, CardTitle } from "../../components/ui/card";

function Seccion({ titulo, children }: { titulo: string; children: ReactNode }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>{titulo}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3 text-sm leading-relaxed text-on-surface-variant">
        {children}
      </CardContent>
    </Card>
  );
}

function Codigo({ children }: { children: ReactNode }) {
  return (
    <code className="rounded bg-surface-container px-1 py-0.5 font-mono text-[0.85em]">
      {children}
    </code>
  );
}

export function PrivacidadPage() {
  return (
    <main className="min-h-screen bg-surface px-4 py-8">
      <div className="mx-auto w-full max-w-2xl space-y-6">
        <header>
          <h1 className="font-display text-headline-lg text-on-surface">
            Política de privacidad
          </h1>
          <p className="mt-2 text-sm text-on-surface-variant">
            Cafetería ITSH — Sistema de pedidos anticipados. Esta información
            explica qué datos maneja la aplicación y por qué, en lenguaje sencillo.
          </p>
        </header>

        <Seccion titulo="Datos que recopilamos">
          <p>
            Al crear una cuenta guardamos tu <strong>nombre</strong>,{" "}
            <strong>correo electrónico</strong>, <strong>rol</strong> y{" "}
            <strong>contraseña</strong>. La contraseña se almacena únicamente como
            hash bcrypt, nunca en texto plano.
          </p>
          <p>
            Durante el uso del servicio se registran pedidos anticipados y de
            mostrador, platillos seleccionados, totales, estados del pedido, pagos
            registrados por el sandbox y notificaciones de pedido listo.
          </p>
        </Seccion>

        <Seccion titulo="Para qué usamos tus datos">
          <p>
            Los datos sirven para gestionar pedidos y pagos, mostrar el menú,
            notificar cuando un pedido esté listo y controlar el acceso según el
            rol de cada persona.
          </p>
        </Seccion>

        <Seccion titulo="Dónde se almacenan">
          <p>
            La información se guarda en una base de datos PostgreSQL administrada
            en Railway, y la API se ejecuta en Railway. No se almacenan
            datos de tarjetas bancarias: los pagos se registran en un sandbox de
            prueba.
          </p>
        </Seccion>

        <Seccion titulo="Sesión y almacenamiento local">
          <p>
            Al iniciar sesión, la aplicación guarda un token JWT y los datos
            básicos del usuario en el almacenamiento local del navegador, en las
            claves <Codigo>cafe_token</Codigo> y <Codigo>cafe_user</Codigo>.
          </p>
          <p>
            En la aplicación de escritorio, el archivo local{" "}
            <Codigo>config.json</Codigo> guarda la URL de la API y el token del
            WebSocket de la red local; no contiene contraseñas. El escritorio
            mantiene además una cola SQLite con pedidos pendientes de sincronizar
            y cachés locales del menú, los pedidos anticipados y el carrito. Esos
            datos se sincronizan con la API y permanecen en el equipo: cerrar
            sesión sólo elimina el token JWT y los datos básicos del usuario
            (<Codigo>cafe_token</Codigo> y <Codigo>cafe_user</Codigo>), no borra
            las cachés ni la cola. Para eliminarlos, el usuario puede hacerlo
            desde la configuración del navegador (datos del sitio) o desde los
            archivos locales de la aplicación.
          </p>
        </Seccion>

        <Seccion titulo="Conservación">
          <p>
            Los datos se conservan mientras la cuenta esté activa y durante el
            tiempo que requiera el servicio académico. No hay un borrado automático
            configurado.
          </p>
        </Seccion>

        <Seccion titulo="Tus derechos">
          <p>
            Puedes solicitar acceso, corrección o eliminación de tus datos
            escribiendo al responsable indicado abajo.
          </p>
        </Seccion>

        <Seccion titulo="Terceros">
          <p>
            Solo se utiliza la infraestructura de Railway para la API y la base de
            datos. No se usan servicios de analítica ni de publicidad.
          </p>
        </Seccion>

        <Seccion titulo="Responsable y contacto">
          <p>
            Responsable del tratamiento: <strong>Luis Antonio de la Cruz Hernández</strong>.
          </p>
          <p>
            Correo:{" "}
            <a
              href="mailto:d23390170@huauchinango.tecnm.mx"
              className="inline-flex min-h-11 items-center text-primary underline underline-offset-4 hover:text-on-primary-container"
            >
              d23390170@huauchinango.tecnm.mx
            </a>
          </p>
        </Seccion>

        <Link
          to="/login"
          className="flex min-h-11 w-full items-center justify-center rounded-md border border-outline-variant bg-white text-sm font-semibold text-primary transition-colors hover:bg-surface-container"
        >
          Volver al inicio de sesión
        </Link>
      </div>
    </main>
  );
}
