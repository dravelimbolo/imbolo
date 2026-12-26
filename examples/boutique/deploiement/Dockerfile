# syntax=docker/dockerfile:1
# Fichier généré par fw, ne pas modifier.

FROM rust:1-slim-trixie AS construction
ENV CARGO_PROFILE_RELEASE_STRIP=symbols
COPY --from=framework / /depot/
WORKDIR /depot/n/projet
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=boutique-target,target=/depot/n/projet/target \
    cargo build --release --locked -p boutique -p migrate \
    && install -D -t /sortie target/release/boutique target/release/migrate

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 fw \
    && useradd --uid 10001 --gid fw --no-create-home --shell /usr/sbin/nologin fw \
    && install -d -o fw -g fw -m 0700 /donnees
COPY --from=construction /sortie/ /usr/local/bin/
USER 10001:10001
WORKDIR /donnees
ENV FW_ADDRESS=0.0.0.0:3000 FW_DATA_DIR=/donnees
EXPOSE 3000
HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
    CMD ["bash", "-c", "a=${FW_HEALTH_ADDRESS:-:3000}; exec 3<>/dev/tcp/127.0.0.1/${a##*:} && printf 'GET /sante HTTP/1.0\\r\\n\\r\\n' >&3 && grep -q '200 OK' <&3"]
CMD ["boutique"]
