FROM rust:1-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src

RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m focus \
    && mkdir -p /data \
    && chown -R focus:focus /data

COPY --from=builder /app/target/release/focus-sync-server /usr/local/bin/focus-sync-server

USER focus
ENV PORT=8080
ENV DB_PATH=/data/focus.db
EXPOSE 8080

CMD ["focus-sync-server"]
