import { Router } from "express";
import type { Request, Response } from "express";
import { loginHandler, registerHandler } from "../controllers/authController.js";
import { authenticate } from "../middlewares/authenticate.js";
import { validate } from "../middlewares/validate.js";
import { loginSchema, registerSchema } from "../validations/authSchemas.js";
import { changePasswordSchema } from "../validations/changePasswordSchema.js";
import { changePassword } from "../services/changePasswordService.js";

export const authRouter = Router();

authRouter.post("/login", validate("body", loginSchema), loginHandler);
authRouter.post("/register", validate("body", registerSchema), registerHandler);

async function changePasswordHandler(req: Request, res: Response): Promise<void> {
  const { passwordActual, passwordNueva } = req.body as {
    passwordActual: string;
    passwordNueva: string;
  };

  await changePassword(req.user!.id, passwordActual, passwordNueva);
  res.status(200).json({ ok: true });
}

authRouter.post(
  "/change-password",
  authenticate,
  validate("body", changePasswordSchema),
  changePasswordHandler,
);
