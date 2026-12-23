# syntax=docker/dockerfile:1

# ---- Build stage: full Rust toolchain ----
FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY . .
# Cache the registry and target directory between builds (BuildKit).
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
 && cp target/release/notes-api /usr/local/bin/notes-api

# ---- Runtime stage: no shell, no package manager, non-root ----
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /usr/local/bin/notes-api /usr/local/bin/notes-api
ENV NOTES_ADDR=0.0.0.0:3000 \
    RUST_LOG=info
EXPOSE 3000
USER nonroot
ENTRYPOINT ["/usr/local/bin/notes-api"]
