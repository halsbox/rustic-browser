FROM rust:1.91-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY server ./server
RUN cargo build --release --locked -p rustic-browser-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /src/target/release/rustic-browser /usr/local/bin/rustic-browser
COPY server/static /app/static
ENV RUSTIC_BROWSER_ADDRESS=0.0.0.0:8080
ENV HOME=/tmp
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/rustic-browser"]
CMD ["--static-dir", "/app/static"]
