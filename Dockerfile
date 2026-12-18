# syntax=docker/dockerfile:1

# ---------- Stage 1: Rust server ----------
FROM rust:1.98-bookworm AS server-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY services/fenli-server ./services/fenli-server
RUN cargo build --release -p fenli-server

# ---------- Stage 2: Flutter Web client ----------
FROM ghcr.io/cirruslabs/flutter:stable AS web-builder
WORKDIR /src
COPY apps/fenli_app/pubspec.yaml apps/fenli_app/pubspec.lock ./apps/fenli_app/
WORKDIR /src/apps/fenli_app
RUN flutter pub get
COPY apps/fenli_app/ ./
RUN flutter build web --release --dart-define=FENLI_SERVER=""

# ---------- Stage 3: Runtime ----------
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=server-builder /src/target/release/fenli-server /usr/local/bin/fenli-server
COPY --from=web-builder /src/apps/fenli_app/build/web /app/web
ENV FENLI_BIND=0.0.0.0:8787
ENV FENLI_DB_URL=sqlite:///data/fenli.db?mode=rwc
ENV FENLI_WEB_DIR=/app/web
ENV FENLI_ALLOW_REGISTRATION=true
VOLUME ["/data"]
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD bash -c 'exec 3<>/dev/tcp/127.0.0.1/8787 && printf "GET /health HTTP/1.0\\r\\n\\r\\n" >&3 && head -1 <&3 | grep -q "200"' || exit 1
ENTRYPOINT ["/usr/local/bin/fenli-server"]
