FROM rust:1-slim AS builder

WORKDIR /build
COPY . .
ENV CARGO_TARGET_DIR=/build/target
RUN cargo build --release

FROM debian:bookworm-slim

COPY --from=builder /build/target/release/openscheduleapi /app/openscheduleapi
WORKDIR /app

ENTRYPOINT ["/app/openscheduleapi"]
