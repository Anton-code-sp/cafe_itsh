import express from "express";
import cors from "cors";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { healthRouter } from "./routes/health.js";
import { authRouter } from "./routes/authRoutes.js";
import { userRouter } from "./routes/userRoutes.js";
import { menuRouter } from "./routes/menuRoutes.js";
import { dishRouter } from "./routes/dishRoutes.js";
import { menuDayRouter } from "./routes/menuDayRoutes.js";
import { orderRouter } from "./routes/orderRoutes.js";
import { paymentRouter } from "./routes/paymentRoutes.js";
import { counterRouter } from "./routes/counterRoutes.js";
import { kitchenRouter } from "./routes/kitchenRoutes.js";
import { myOrdersRouter } from "./routes/myOrdersRoutes.js";
import { reportRouter } from "./routes/reportRoutes.js";
import { errorHandler } from "./middlewares/errorHandler.js";

const raizBackend = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const distPorDefecto = path.resolve(raizBackend, "../frontend/dist");

export interface AppOptions {
  frontendDistDir?: string;
}

export function createApp(opciones: AppOptions = {}) {
  const app = express();

  app.use(cors());
  app.use(express.json());

  app.use("/api/health", healthRouter);
  app.use("/api/auth", authRouter);
  app.use("/api/users", userRouter);
  app.use("/api/menu", menuRouter);
  app.use("/api/dishes", dishRouter);
  app.use("/api/admin/menu-day", menuDayRouter);
  app.use("/api/admin/reports", reportRouter);
  app.use("/api/orders", orderRouter);
  app.use("/api/my-orders", myOrdersRouter);
  app.use("/api/payments", paymentRouter);
  app.use("/api/counter", counterRouter);
  app.use("/api/kitchen", kitchenRouter);

  // En producción el mismo servicio sirve la web compilada. En desarrollo no
  // existe `frontend/dist` y Vite se encarga de la interfaz.
  const distWeb = opciones.frontendDistDir ?? distPorDefecto;
  if (existsSync(distWeb)) {
    app.use(express.static(distWeb));
    app.use((req, res, next) => {
      if (req.method === "GET" && !req.path.startsWith("/api/")) {
        return res.sendFile(path.join(distWeb, "index.html"));
      }
      next();
    });
  }

  app.use(errorHandler);

  return app;
}
