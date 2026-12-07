# syntax=docker/dockerfile:1

# --- Stage 1: Build Svelte 5 Frontend ---
FROM node:22-alpine AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# --- Stage 2: Prepare cargo-chef recipe (precompiled cargo-chef + latest Rust) ---
FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app/backend

FROM chef AS planner
COPY backend/ ./
RUN cargo chef prepare --recipe-path recipe.json

# --- Stage 3: Build Rust Backend (with BoringSSL deps for rquest) ---
FROM chef AS builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake \
    perl \
    clang \
    pkg-config \
    && rm -rf /var/lib/apt/lists/*

ENV CARGO_BUILD_JOBS=2
COPY --from=planner /app/backend/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

COPY backend/ ./
RUN cargo build --release --bin at-sim-backend

# --- Stage 4: Minimal Runtime Image ---
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 appuser \
    && useradd --system --gid appuser --uid 10001 --no-create-home --shell /usr/sbin/nologin appuser

WORKDIR /app
COPY --from=builder /app/backend/target/release/at-sim-backend /app/at-sim-backend
COPY --from=frontend-builder /app/frontend/dist /app/dist

ENV PORT=3000
ENV FRONTEND_DIST=/app/dist
EXPOSE 3000

USER appuser

CMD ["/app/at-sim-backend"]
