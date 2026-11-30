# Imagen única para Railway: construye la web y el backend y sirve ambos
# desde Express. El escritorio Tauri no se construye aquí.

FROM node:22-alpine AS construccion
WORKDIR /app

COPY backend/package.json backend/package-lock.json ./backend/
RUN npm ci --prefix backend

COPY backend ./backend
RUN npm run build --prefix backend

COPY frontend/package.json frontend/package-lock.json ./frontend/
RUN npm ci --prefix frontend

COPY frontend ./frontend
# La web comparte los helpers de cola y menú con el escritorio.
COPY desktop/src/lib ./desktop/src/lib
RUN npm run build --prefix frontend

FROM node:22-alpine
WORKDIR /app
ENV NODE_ENV=production

COPY --from=construccion /app/backend ./backend
COPY --from=construccion /app/frontend/dist ./frontend/dist
COPY migrations ./migrations

EXPOSE 3001
CMD ["npm", "start", "--prefix", "backend"]
