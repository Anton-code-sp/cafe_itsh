import { Router } from "express";
import {
  copyMenuDayHandler,
  deleteMenuDayHandler,
  getMenuDayHandler,
  publishMenuDayHandler,
  updateMenuDayRowHandler,
} from "../controllers/menuDayController.js";
import { authenticate } from "../middlewares/authenticate.js";
import { requireRole } from "../middlewares/requireRole.js";
import { validate } from "../middlewares/validate.js";
import {
  copyMenuDaySchema,
  fechaQuerySchema,
  idParamSchema,
  publishMenuDaySchema,
  updateMenuDayRowSchema,
} from "../validations/menuSchemas.js";

export const menuDayRouter = Router();

menuDayRouter.use(authenticate, requireRole("administrador"));

menuDayRouter.get("/", validate("query", fechaQuerySchema), getMenuDayHandler);
menuDayRouter.post("/copy", validate("body", copyMenuDaySchema), copyMenuDayHandler);
menuDayRouter.delete("/", validate("query", fechaQuerySchema), deleteMenuDayHandler);
menuDayRouter.post("/", validate("body", publishMenuDaySchema), publishMenuDayHandler);
menuDayRouter.patch(
  "/:id",
  validate("params", idParamSchema),
  validate("body", updateMenuDayRowSchema),
  updateMenuDayRowHandler,
);
