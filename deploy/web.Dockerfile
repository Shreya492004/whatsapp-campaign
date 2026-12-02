# Zenvora web app, served by Nginx, which also proxies /api to the API.
# Build from the repository root:
#   docker build -f deploy/web.Dockerfile -t zenvora-web .

FROM node:22-bookworm-slim AS build
WORKDIR /src
COPY package.json package-lock.json ./
COPY apps/web/package.json apps/web/package.json
RUN npm ci --workspace=@zenvora/web --include-workspace-root=false
COPY shared ./shared
COPY apps/web ./apps/web
RUN npm run build --workspace=@zenvora/web

FROM nginx:1.27-alpine
COPY deploy/nginx/zenvora.conf /etc/nginx/conf.d/default.conf
COPY --from=build /src/apps/web/dist /usr/share/nginx/html
EXPOSE 80
