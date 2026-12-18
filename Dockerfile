# syntax=docker/dockerfile:1

# ---------- Stage 1: Rust server ----------
FROM rust:1.98-bookworm AS server-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY services/fenli-server ./services/fenli-server
RUN cargo build --release -p fenli-server

# ---------- Stage 2: Flutter Web client ----------
FROM debian:bookworm-slim AS web-builder
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils zip libglu1-mesa \
    && rm -rf /var/lib/apt/lists/*
# 固定 Flutter 版本（与本地验证的 3.50.3 对齐），避免第三方镜像标签漂移
RUN curl --http1.1 -fL -C - --retry 10 --retry-delay 3 --retry-all-errors --connect-timeout 30 \
      -o /tmp/flutter.tar.xz https://storage.googleapis.com/flutter_infra_release/releases/stable/linux/flutter_linux_3.50.3-stable.tar.xz \
    && tar -xJf /tmp/flutter.tar.xz -C /opt \
    && rm -f /tmp/flutter.tar.xz
ENV PATH="/opt/flutter/bin:${PATH}"
RUN git config --global --add safe.directory /opt/flutter \
    && flutter config --no-analytics >/dev/null \
    && flutter --version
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
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD bash -c 'exec 3<>/dev/tcp/127.0.0.1/8787 && printf "GET /health HTTP/1.0\r\n\r\n" >&3 && head -1 <&3 | grep -q "200"' || exit 1
ENTRYPOINT ["/usr/local/bin/fenli-server"]
