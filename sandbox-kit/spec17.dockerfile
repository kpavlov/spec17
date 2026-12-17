FROM debian:bookworm-slim AS download
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl
RUN case "$TARGETARCH" in \
      amd64) arch=x86_64; sha=345570e6b33fbf70ee8b87ebb4f130984d7a88a89b4422d6c97fd2e62a70e01d ;; \
      arm64) arch=aarch64; sha=42954d1242a94c16bcd00f3e96ff07adb8f9de8e9602eb86fd600897d06f0a28 ;; \
      *) echo "Unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac && \
    curl -fsSL "https://github.com/kpavlov/spec17/releases/download/v0.11.0/spec17-0.11.0-linux-${arch}.tar.gz" -o /tmp/spec17.tar.gz && \
    echo "$sha  /tmp/spec17.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/spec17.tar.gz -C /tmp spec17 && \
    install -Dm755 /tmp/spec17 /out/usr/local/bin/spec17

FROM scratch
COPY --from=download /out/ /
