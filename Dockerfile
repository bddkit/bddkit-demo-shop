# Both stages are on the same Debian release, so the binary finds its glibc.
FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked --workspace --bin shop --bin payment-provider

FROM debian:bookworm-slim
# curl is the compose healthcheck.
RUN apt-get update && apt-get install -y --no-install-recommends curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/shop /src/target/release/payment-provider /usr/local/bin/
USER nobody
ENTRYPOINT ["shop"]
CMD ["serve"]
