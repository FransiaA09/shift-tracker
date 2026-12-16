# syntax=docker/dockerfile:1
# Shift tracker container image (plan: "Packaging"; ADR-0001, ADR-0002). Owner: qa-devops.
#
# Targets:
#   api          (default, last stage) the Rust API + SQLite. The ONLY image that runs in production;
#                Vercel serves the web app there (ADR-0002).
#   web-staging  Caddy serving apps/web/dist and proxying /api/* to the api container, so local
#                staging is one origin on one port (D11). Not used in production.
#
# Every base image is an official Docker Hub image pinned by index digest (rule 6); the tag is
# kept next to the digest for humans. Vetting: docs/requests/deps-qa-devops-t1.5.md.
# Secrets never enter the image (rule 8): they arrive as runtime environment values only.

ARG RUST_IMAGE=docker.io/library/rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578
ARG NODE_IMAGE=docker.io/library/node:24.20.0-trixie-slim@sha256:50c3b2f6988dfc307b86e5301d69611af31f4789bdf232863b07d3b02fe55ae0
ARG RUNTIME_IMAGE=docker.io/library/debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG CADDY_IMAGE=docker.io/library/caddy:2.11.9-alpine@sha256:003a97808e781aa9f7e75cc2f43d34d461099031faf5e20faefb9f61126836f0

# ---------------------------------------------------------------- Rust build
FROM ${RUST_IMAGE} AS rust-build
WORKDIR /src
# Toolchain from rust-toolchain.toml (same command as CI); a no-op download when the image
# already ships that version, apart from the listed components.
COPY rust-toolchain.toml ./
RUN rustup toolchain install && rustc --version && cargo --version
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
# crates/api embeds migrations/*.sql with include_str! (docs/DEPS.md note for T1.5).
COPY migrations/ migrations/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,sharing=locked \
    cargo build --release --locked -p shift-api \
 && install -D -m 0555 target/release/shift-api /out/shift-api

# ---------------------------------------------------------------- Web build
FROM ${NODE_IMAGE} AS web-build
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    PNPM_HOME=/pnpm \
    CI=true
WORKDIR /src/apps/web
# pnpm version and its sha512 come from packageManager in package.json (corepack verifies it).
COPY apps/web/package.json apps/web/pnpm-lock.yaml ./
RUN corepack enable && pnpm --version
RUN --mount=type=cache,target=/pnpm/store,sharing=locked \
    pnpm config set store-dir /pnpm/store \
 && pnpm install --frozen-lockfile --ignore-scripts
COPY apps/web/ ./
RUN pnpm build

# ---------------------------------------------------------------- Staging web server
FROM ${CADDY_IMAGE} AS web-staging
COPY --chmod=0444 infra/caddy/Caddyfile /etc/caddy/Caddyfile
COPY --from=web-build /src/apps/web/dist /srv
# Unprivileged uid/gid; Caddy writes only to /config and /data, which compose mounts as tmpfs.
USER 65532:65532
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/ || exit 1
CMD ["caddy", "run", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"]

# ---------------------------------------------------------------- API runtime (default target)
FROM ${RUNTIME_IMAGE} AS api
ARG GIT_SHA=unknown
LABEL org.opencontainers.image.title="shift-api" \
      org.opencontainers.image.revision="${GIT_SHA}"
# No packages are installed: the health check uses bash's /dev/tcp, so no curl in the image.
# ca-certificates are not needed: the API makes no outbound requests.
RUN groupadd --system --gid 10001 shift \
 && useradd --system --uid 10001 --gid shift --no-create-home --home-dir /nonexistent \
      --shell /usr/sbin/nologin shift \
 && mkdir -p /data \
 && chown shift:shift /data \
 && chmod 0700 /data
COPY --from=rust-build --chown=root:root /out/shift-api /usr/local/bin/shift-api
COPY --chmod=0555 infra/docker/healthcheck.sh /usr/local/bin/healthcheck
ENV SHIFT_API_BIND=0.0.0.0:8080 \
    SHIFT_API_DATABASE_PATH=/data/shift.db \
    SHIFT_API_LOG_LEVEL=info
USER 10001:10001
VOLUME ["/data"]
EXPOSE 8080
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/healthcheck"]
ENTRYPOINT ["/usr/local/bin/shift-api"]
