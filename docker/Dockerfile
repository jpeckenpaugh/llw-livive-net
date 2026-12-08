FROM rust:1.83-slim AS builder
WORKDIR /app
COPY lodalite-web-rs ./lodalite-web-rs
RUN cargo test --manifest-path lodalite-web-rs/Cargo.toml --release
RUN cargo build --manifest-path lodalite-web-rs/Cargo.toml --release --bin play

FROM debian:bookworm-slim
COPY --from=builder /app/lodalite-web-rs/target/release/play /usr/local/bin/llw-play
ENTRYPOINT ["llw-play"]
