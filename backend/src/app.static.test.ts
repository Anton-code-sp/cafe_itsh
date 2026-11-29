import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import type { Server } from "node:http";
import { createApp } from "./app.js";

let server: Server;
let puerto: number;
let temporal: string;

describe("app sirve la web compilada", () => {
  beforeAll(async () => {
    temporal = await mkdtemp(path.join(tmpdir(), "cafe-web-"));
    await mkdir(path.join(temporal, "assets"), { recursive: true });
    await writeFile(
      path.join(temporal, "index.html"),
      '<!doctype html><html><body><div id="root">web</div></body></html>',
    );
    await writeFile(path.join(temporal, "assets", "app.js"), "console.log('web');");

    const app = createApp({ frontendDistDir: temporal });
    await new Promise<void>((resolve) => {
      server = app.listen(0, () => resolve());
    });
    const address = server.address();
    if (address === null || typeof address === "string") {
      throw new Error("No se pudo obtener el puerto del servidor de prueba");
    }
    puerto = address.port;
  });

  afterAll(async () => {
    await new Promise<void>((resolve) => server?.close(() => resolve()));
    await rm(temporal, { recursive: true, force: true });
  });

  it("sirve el índice en la raíz", async () => {
    const res = await fetch(`http://localhost:${puerto}/`);
    expect(res.status).toBe(200);
    expect(await res.text()).toContain('<div id="root">web</div>');
  });

  it("sirve el índice en una ruta profunda (fallback de SPA)", async () => {
    const res = await fetch(`http://localhost:${puerto}/menu`);
    expect(res.status).toBe(200);
    expect(await res.text()).toContain('<div id="root">web</div>');
  });

  it("sirve los archivos compilados", async () => {
    const res = await fetch(`http://localhost:${puerto}/assets/app.js`);
    expect(res.status).toBe(200);
    expect(await res.text()).toContain("console.log('web');");
  });

  it("no intercepta las rutas de la API", async () => {
    const res = await fetch(`http://localhost:${puerto}/api/health`);
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ status: "ok" });
  });
});
