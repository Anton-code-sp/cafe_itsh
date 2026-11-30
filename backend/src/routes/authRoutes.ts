import { Router } from "express";
import {
  changePasswordHandler,
  loginHandler,
  registerHandler,
} from "../controllers/authController.js";
import { authenticate } from "../middlewares/authenticate.js";
import { validate } from "../middlewares/validate.js";
import { loginSchema, registerSchema } from "../validations/authSchemas.js";
import { changePasswordSchema } from "../validations/changePasswordSchema.js";

export const authRouter = Router();

authRouter.post("/login", validate("body", loginSchema), loginHandler);
authRouter.post("/register", validate("body", registerSchema), registerHandler);

authRouter.post(
  "/change-password",
  authenticate,
  validate("body", changePasswordSchema),
  changePasswordHandler,
);
