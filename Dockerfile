# Both stages are on the same Debian release, so the binary finds its glibc.
FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked --bin shop

FROM debian:bookworm-slim
# curl is the compose healthcheck.
RUN apt-get update && apt-get install -y --no-install-recommends curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/shop /usr/local/bin/shop
USER nobody
ENTRYPOINT ["shop"]
CMD ["serve"]
