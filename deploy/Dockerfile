#Building stage
#TODO: Customize it for deployment
FROM rust:1-slim-bookworm AS builder   


WORKDIR /app

COPY Cargo.toml Cargo.lock ./

RUN mkdir src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs \
    && cargo build --release \
    && rm -rf src

# `build.rs` and `src/db/migrations` are needed here: the migrations are
# compiled into the binary, so the image needs no SQL files at runtime.
COPY build.rs ./
COPY src ./src

RUN touch src/main.rs src/lib.rs && cargo build --release

#runtime
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends git docker.io ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/tharhosting /usr/local/bin/tharhosting

# The SQLite database is created on first start at
# $THARHOSTING_DATA/tharhosting.db, next to checkouts/ and logs/. SQLite itself is
# compiled into the binary (sqlx's bundled build), so no package is needed.
# Mount a volume on /etc/data to keep the data across container restarts.
ENV THARHOSTING_HOST=0.0.0.0 \
    THARHOSTING_PORT=8900 \
    THARHOSTING_DATA=/etc/data
RUN mkdir -p /etc/data

# The server shuts down gracefully on SIGINT (Ctrl-C). Docker's default stop
# signal is SIGTERM, which the server would ignore until it is killed.
STOPSIGNAL SIGINT

EXPOSE 8900
CMD ["tharhosting"]