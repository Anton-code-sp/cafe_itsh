import type { NextFunction, Request, Response } from "express";
import { forbidden, unauthorized } from "../errors.js";

export function requireRole(...roles: string[]) {
  return (req: Request, _res: Response, next: NextFunction): void => {
    if (!req.user) {
      next(unauthorized("Se requiere iniciar sesión"));
      return;
    }
    if (!roles.includes(req.user.rol)) {
      // Mensaje claro y sin detalles internos: el cliente web (`usuario`) está
      // autenticado pero no pertenece al personal del escritorio (US4, T044).
      next(forbidden(`Tu rol ${req.user.rol} no tiene permiso para esta operación`));
      return;
    }
    next();
  };
}
