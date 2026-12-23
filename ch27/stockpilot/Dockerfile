# syntax=docker/dockerfile:1
FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
 && cp target/release/stockpilot /usr/local/bin/stockpilot \
 && mkdir -p /data

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /usr/local/bin/stockpilot /usr/local/bin/stockpilot
# An empty /data owned by the non-root user, for the database volume.
COPY --from=build --chown=nonroot:nonroot /data /data
ENV STOCKPILOT_ADDR=0.0.0.0:8080 \
    STOCKPILOT_DB=/data/stockpilot.db \
    LOG_FORMAT=json \
    RUST_LOG=info
EXPOSE 8080
VOLUME ["/data"]
USER nonroot
ENTRYPOINT ["/usr/local/bin/stockpilot"]
