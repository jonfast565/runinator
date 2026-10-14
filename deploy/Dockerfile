# syntax=docker/dockerfile:1.7
#
# unified build for all runinator rust service images. the builder stage compiles every binary in a
# single cargo invocation so the ~1100-crate dependency graph is compiled once instead of once per
# image. each service has its own thin final stage; select it with `--target <service>`:
#
#   docker build -f deploy/Dockerfile --target ws         -t runinator-ws:dev         .
#   docker build -f deploy/Dockerfile --target engine-worker -t runinator-engine-worker:dev .
#   docker build -f deploy/Dockerfile --target waker      -t runinator-waker:dev      .
#   docker build -f deploy/Dockerfile --target worker     -t runinator-worker:dev     .
#   docker build -f deploy/Dockerfile --target archiver   -t runinator-archiver:dev   .
#   docker build -f deploy/Dockerfile --target bootstrap  -t runinator-bootstrap:dev  .
#   docker build -f deploy/Dockerfile --target broker     -t runinator-broker:dev     .
#   docker build -f deploy/Dockerfile --target blob       -t runinator-blob:dev       .
#   docker build -f deploy/Dockerfile --target adapter-host -t runinator-adapter-host:dev .
#
# with BuildKit (the default) the builder stage layer is shared across these target builds, so the
# expensive compile runs once for the whole set.
#
# builds are incremental across source edits: cargo's registry, git checkouts, and the workspace
# target/ directory are BuildKit cache mounts, so editing one crate recompiles that crate and its
# dependents rather than the whole graph. cache-mounted paths do not survive into the layer, which
# is why the build copies its artifacts to /out inside the same RUN.
#
# binaries are statically linked (+crt-static is the default for musl targets). workers prepare
# immutable source packages on first use; provider shared libraries are not staged.

ARG ALPINE_VERSION=3.24
ARG RUST_VERSION=1.98.1
ARG RUNINATOR_VERSION=0.62.1095

# ---- shared builder: compile every Kubernetes binary once ----
FROM rust:${RUST_VERSION}-alpine${ALPINE_VERSION} AS builder
# BuildKit-provided; only used to key the target/ cache so a cross-arch build does not thrash the
# cache of the other arch (cargo would rebuild the world on every alternation).
ARG TARGETARCH
ARG RUNINATOR_K8S_DATABASE_BACKEND=postgres
ARG RUNINATOR_K8S_BROKER_BACKEND=rabbitmq
WORKDIR /workspace
RUN apk add --no-cache build-base ca-certificates
# strip the symbol table from the shipped binaries: it is ~33% of a static musl binary here
# (runinator-ws 90.6MB -> 60.2MB), and that weight is paid on every registry push and pod pull.
# scoped to the image build on purpose — host `cargo build --release` and the release-builds.yml
# bundles keep their symbols, so panic backtraces stay readable where people actually debug.
ENV CARGO_PROFILE_RELEASE_STRIP=symbols
COPY . .
# the registry and git caches hold downloaded sources and are arch-independent, so they stay shared.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/workspace/target,id=runinator-target-${TARGETARCH},sharing=locked \
    case "$RUNINATOR_K8S_DATABASE_BACKEND" in \
      sqlite) database_features='runinator-ws/sqlite,runinator-engine-worker/sqlite,runinator-archiver/sqlite,runinator-bootstrap/sqlite' ;; \
      postgres) database_features='runinator-ws/postgres,runinator-engine-worker/postgres,runinator-archiver/postgres,runinator-bootstrap/postgres' ;; \
      mariadb) database_features='runinator-ws/mariadb,runinator-engine-worker/mariadb,runinator-archiver/mariadb,runinator-bootstrap/mariadb' ;; \
      *) echo "unsupported RUNINATOR_K8S_DATABASE_BACKEND: $RUNINATOR_K8S_DATABASE_BACKEND (expected sqlite, postgres, or mariadb)" >&2; exit 2 ;; \
    esac \
    && case "$RUNINATOR_K8S_BROKER_BACKEND" in \
      http) broker_features='runinator-ws/http,runinator-engine-worker/http,runinator-worker/http,runinator-waker/http' ;; \
      tcp) broker_features='runinator-ws/tcp,runinator-engine-worker/tcp,runinator-worker/tcp,runinator-waker/tcp' ;; \
      kafka) broker_features='runinator-ws/kafka,runinator-engine-worker/kafka,runinator-worker/kafka,runinator-waker/kafka' ;; \
      rabbitmq) broker_features='runinator-ws/rabbitmq,runinator-engine-worker/rabbitmq,runinator-worker/rabbitmq,runinator-waker/rabbitmq' ;; \
      *) echo "unsupported RUNINATOR_K8S_BROKER_BACKEND: $RUNINATOR_K8S_BROKER_BACKEND (expected http, tcp, kafka, or rabbitmq)" >&2; exit 2 ;; \
    esac \
    && cargo build --release --locked --no-default-features \
        -p runinator-ws \
        -p runinator-engine-worker \
        -p runinator-worker \
        -p runinator-archiver \
        -p runinator-waker \
        -p runinator-bootstrap \
        -p runinator-broker \
        -p runinator-blob \
        -p runinator-adapter-host \
        -p runinator-ctl \
        -p runinator-package-runtime \
        --features "$database_features,$broker_features,runinator-ws/kubernetes,runinator-worker/kubernetes,runinator-broker/tcp,runinator-blob/server" \
    && mkdir -p /out \
    && cp target/release/runinator-ws \
          target/release/runinator-engine-worker \
          target/release/runinator-worker \
          target/release/runinator-archiver \
          target/release/runinator-waker \
          target/release/runinator-bootstrap \
          target/release/runinator-broker \
          target/release/runinator-blob \
          target/release/runinator-adapter-host \
          target/release/runinatorctl \
          target/release/runinator-package-runner \
          /out/

# ---- shared runtime base ----
FROM alpine:${ALPINE_VERSION} AS runtime-base
# only the constant labels belong here. a version label would put `ARG RUNINATOR_VERSION` above
# every layer in every derived stage, and a metadata instruction still forms part of the cache key
# its children inherit, so each build number would rebuild this apk layer and, far more expensively,
# the worker's tooling layers. each leaf stage stamps the version just above its binary COPY, which
# already changes whenever the binary does.
LABEL org.opencontainers.image.title="Runinator" \
      org.opencontainers.image.vendor="Runinator"
RUN apk add --no-cache ca-certificates \
    && addgroup -S runinator \
    && adduser -S -D -G runinator -h /home/runinator runinator
WORKDIR /home/runinator
ENV RUNINATOR_LOG=info \
    RUST_BACKTRACE=1

# ---- checksum-pinned Python for source inspection and execution ----
FROM runtime-base AS managed-python
COPY scripts/managed-python.json /tmp/managed-python.json
ARG TARGETARCH
RUN apk add --no-cache curl jq \
    && case "$TARGETARCH" in amd64) python_target=x86_64-unknown-linux-musl ;; arm64) python_target=aarch64-unknown-linux-musl ;; *) echo "unsupported managed Python architecture: $TARGETARCH" >&2; exit 2 ;; esac \
    && python_url="$(jq -r --arg target "$python_target" '.targets[$target].url' /tmp/managed-python.json)" \
    && python_sha="$(jq -r --arg target "$python_target" '.targets[$target].sha256' /tmp/managed-python.json)" \
    && curl -fSL "$python_url" -o /tmp/python.tar.gz \
    && echo "$python_sha  /tmp/python.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/python.tar.gz -C /usr/local/bin \
    && /usr/local/bin/python/bin/python3 -m ensurepip --default-pip \
    && rm /tmp/managed-python.json /tmp/python.tar.gz

# ---- ws ----
FROM runtime-base AS ws
COPY --from=managed-python /usr/local/bin/python /usr/local/bin/python
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-ws /usr/local/bin/runinator-ws
EXPOSE 8080
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-ws"]

# ---- engine-worker: standalone durable orchestration engine (ws with RUNINATOR_WS_RUN_ENGINE=false
#      offloads its engine here so HTTP replicas and engine replicas scale independently) ----
FROM runtime-base AS engine-worker
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-engine-worker /usr/local/bin/runinator-engine-worker
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-engine-worker"]

# ---- waker ----
FROM runtime-base AS waker
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-waker /usr/local/bin/runinator-waker
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-waker"]

# ---- worker: source packages, managed Python, and first-use pinned Rust compilation ----
FROM runtime-base AS execution-tools
COPY --from=managed-python /usr/local/bin/python /usr/local/bin/python
RUN apk add --no-cache build-base
ARG CLAUDE_CODE_VERSION=2.1.236-r1
ARG CODEX_CLI_VERSION=0.154.0
ARG COPILOT_CLI_VERSION=1.0.87
ARG TARGETARCH
RUN wget -O /etc/apk/keys/claude-code.rsa.pub https://downloads.claude.ai/keys/claude-code.rsa.pub \
    && echo "https://downloads.claude.ai/claude-code/apk/stable" >> /etc/apk/repositories \
    && apk add --no-cache bash git github-cli ripgrep "claude-code=${CLAUDE_CODE_VERSION}" \
    && case "$TARGETARCH" in amd64) codex_target=x86_64-unknown-linux-musl ;; arm64) codex_target=aarch64-unknown-linux-musl ;; *) echo "unsupported Codex architecture: $TARGETARCH" >&2; exit 2 ;; esac \
    && wget -O /tmp/codex.tar.gz "https://github.com/openai/codex/releases/download/rust-v${CODEX_CLI_VERSION}/codex-${codex_target}.tar.gz" \
    && tar -xzf /tmp/codex.tar.gz -C /usr/local/bin \
    && mv "/usr/local/bin/codex-${codex_target}" /usr/local/bin/codex \
    && rm /tmp/codex.tar.gz \
    && case "$TARGETARCH" in amd64) copilot_target=x64; copilot_sha=1dd7de3486a4f1646e94bc827603422259aa8cef57d056ac96dc1496fb33e180 ;; arm64) copilot_target=arm64; copilot_sha=c678c89c82cd4170ce077d2759d72325d729f9b01f91190adbe83434eb350f8e ;; *) echo "unsupported Copilot architecture: $TARGETARCH" >&2; exit 2 ;; esac \
    && wget -O /tmp/copilot.tar.gz "https://github.com/github/copilot-cli/releases/download/v${COPILOT_CLI_VERSION}/copilot-linuxmusl-${copilot_target}.tar.gz" \
    && echo "${copilot_sha}  /tmp/copilot.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/copilot.tar.gz -C /usr/local/bin copilot \
    && rm /tmp/copilot.tar.gz \
    && claude --version \
    && codex --version \
    && copilot --version \
    && gh --version
# .NET SDKs and PowerShell for workflows that build or test .NET repositories and run pwsh
# acceptance scripts. Kept in its own layer so a toolchain bump does not invalidate the
# claude-code/codex/copilot layer above, and vice versa.
#
# Alpine carries no dotnet6-sdk because net6.0 is end of life, but repositories still pin projects
# to it, so the SDK comes from Microsoft's installer into the same root the apk SDKs use
# (/usr/lib/dotnet). Sharing one root is what lets a single `dotnet` resolve every installed SDK;
# installing elsewhere would hide the apk SDKs from `dotnet --list-sdks`. The version is pinned
# because the 6.0 channel is frozen and a floating install would be an unreviewed toolchain change.
ARG DOTNET_SDK_PACKAGES="dotnet8-sdk dotnet9-sdk dotnet10-sdk"
ARG DOTNET6_SDK_VERSION=6.0.428
ARG POWERSHELL_VERSION=7.6.1-r0
RUN apk add --no-cache curl ${DOTNET_SDK_PACKAGES} "powershell=${POWERSHELL_VERSION}" \
    && curl -fsSL https://dot.net/v1/dotnet-install.sh -o /tmp/dotnet-install.sh \
    && bash /tmp/dotnet-install.sh --version "${DOTNET6_SDK_VERSION}" \
        --install-dir /usr/lib/dotnet --no-path \
    && rm /tmp/dotnet-install.sh \
    && dotnet --list-sdks \
    && dotnet --list-sdks | grep -q "^${DOTNET6_SDK_VERSION} " \
    && pwsh --version
COPY --from=builder /usr/local/cargo/bin /usr/local/cargo/bin
COPY --from=builder /usr/local/rustup /usr/local/rustup
ENV RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:$PATH
ENV USE_BUILTIN_RIPGREP=0 \
    DISABLE_AUTOUPDATER=1 \
    DOTNET_CLI_TELEMETRY_OPTOUT=1 \
    DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1 \
    DOTNET_NOLOGO=1
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-package-runner /usr/local/bin/runinator-package-runner
USER runinator

# ---- small control worker; package toolchains execute in prepared images ----
FROM managed-python AS worker
ARG BUILDKIT_VERSION=0.28.0
ARG TARGETARCH
RUN apk add --no-cache curl \
    && curl -fsSL "https://github.com/moby/buildkit/releases/download/v${BUILDKIT_VERSION}/buildkit-v${BUILDKIT_VERSION}.linux-${TARGETARCH}.tar.gz" -o /tmp/buildkit.tar.gz \
    && tar -xzf /tmp/buildkit.tar.gz -C /usr/local bin/buildctl \
    && rm /tmp/buildkit.tar.gz
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-worker /usr/local/bin/runinator-worker
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-adapter-host /usr/local/bin/runinator-adapter-host
COPY --from=builder --chown=root:root --chmod=755 /out/runinatorctl /usr/local/bin/runinatorctl
VOLUME ["/data"]
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-worker"]

# ---- archiver ----
FROM runtime-base AS archiver
RUN mkdir -p /var/lib/runinator/archive && chown -R runinator:runinator /var/lib/runinator
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-archiver /usr/local/bin/runinator-archiver
VOLUME ["/var/lib/runinator/archive"]
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-archiver"]

# ---- broker: standalone tcp broker for single-host deployments that skip rabbitmq ----
FROM runtime-base AS broker
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-broker /usr/local/bin/runinator-broker
ENV RUNINATOR_BROKER_TRANSPORT=tcp \
    RUNINATOR_BROKER_ADDR=0.0.0.0:7070
EXPOSE 7070
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-broker"]

# ---- blob: s3-compatible object store over the container filesystem ----
FROM runtime-base AS blob
RUN mkdir -p /var/lib/runinator/blobs && chown -R runinator:runinator /var/lib/runinator
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-blob /usr/local/bin/runinator-blob
ENV RUNINATOR_BLOB_ADDR=0.0.0.0:9000 \
    RUNINATOR_BLOB_DATA_DIR=/var/lib/runinator/blobs
EXPOSE 9000
VOLUME ["/var/lib/runinator/blobs"]
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-blob"]

# ---- adapter-host: orchestration adapter verification and polling ----
# this runs as a sidecar rather than its own service: it binds loopback only, deliberately, because
# it is the process that loads adapter code. the static musl link means it has no dynamic loader
# either, so in a container it serves the compiled-in kinds and ignores RUNINATOR_ADAPTER_PLUGIN_PATHS.
FROM runtime-base AS adapter-host
RUN apk add --no-cache github-cli \
    && gh --version
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-adapter-host /usr/local/bin/runinator-adapter-host
ENV RUNINATOR_ADAPTER_HOST_PORT=8790
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-adapter-host"]

# ---- bootstrap ----
FROM runtime-base AS bootstrap
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-bootstrap /usr/local/bin/runinator-bootstrap
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-bootstrap"]

FROM runtime-base AS package-runner
ARG RUNINATOR_VERSION
LABEL org.opencontainers.image.version="${RUNINATOR_VERSION}"
COPY --from=builder --chown=root:root --chmod=755 /out/runinator-package-runner /usr/local/bin/runinator-package-runner
USER runinator
ENTRYPOINT ["/usr/local/bin/runinator-package-runner"]
