# 多阶段构建：编译期用完整 Rust 工具链，运行期仅保留二进制 + 迁移文件。
FROM rust:1.85-slim-bookworm AS builder
WORKDIR /build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock* ./
COPY migrations ./migrations
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /build/target/release/qiqi-server /app/qiqi-server
COPY migrations /app/migrations
EXPOSE 3001
CMD ["/app/qiqi-server"]
