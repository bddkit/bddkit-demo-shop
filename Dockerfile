# The pages.
FROM node:22.23.4-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# Both Rust stages are on the same Debian release, so the binary finds its glibc.
# Only what Rust is built from is copied: a change to a page does not rebuild it.
FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migration migration
COPY payment-provider payment-provider
# Compiled into the shop.
COPY seed seed
RUN cargo build --release --locked --workspace --bin shop --bin payment-provider

FROM debian:bookworm-slim
# curl is the compose healthcheck.
RUN apt-get update && apt-get install -y --no-install-recommends curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/shop /src/target/release/payment-provider /usr/local/bin/
COPY --from=web /web/dist /srv/web
USER nobody
ENTRYPOINT ["shop"]
CMD ["serve"]
