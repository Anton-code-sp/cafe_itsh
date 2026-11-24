import type { Request, Response } from "express";
import { cancelOrder, createOrder, getOrder, quoteOrder } from "../services/orderService.js";
import type { OrderItemInput } from "../services/orderService.js";
import { CABECERA_IDEMPOTENCIA } from "../validations/orderSchemas.js";

export async function quoteHandler(req: Request, res: Response): Promise<void> {
  const { items } = req.query as unknown as { items: OrderItemInput[] };
  const quote = await quoteOrder(items);
  res.status(200).json(quote);
}

export async function createOrderHandler(req: Request, res: Response): Promise<void> {
  const { items } = req.body as { items: OrderItemInput[] };
  const cabecera = req.headers[CABECERA_IDEMPOTENCIA];
  const clave = typeof cabecera === "string" ? cabecera : undefined;
  // Se pasa como último argumento opcional para no romper a los clientes
  // web que todavía no envían la cabecera de idempotencia.
  const result = clave
    ? await createOrder(req.user!.id, items, clave)
    : await createOrder(req.user!.id, items);
  const { reutilizado, ...cuerpo } = result;
  res.status(reutilizado ? 200 : 201).json(cuerpo);
}

export async function getOrderHandler(req: Request, res: Response): Promise<void> {
  const { id } = req.params as { id: string };
  const order = await getOrder(Number(id), req.user!);
  res.status(200).json(order);
}

export async function cancelOrderHandler(req: Request, res: Response): Promise<void> {
  const { id } = req.params as { id: string };
  const order = await cancelOrder(Number(id), req.user!);
  res.status(200).json(order);
}
