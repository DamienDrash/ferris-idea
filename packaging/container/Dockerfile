# The container image ghcr.io/damiendrash/ferris-idea (docs/PACKAGING.md, "Container image"): the
# `ferris-idea` program of a published release, for its headless commands (`mcp`, `serve`, `call`,
# `capabilities`). The program is not built here: the Container image workflow puts the binary of
# the release's checksum- and provenance-checked Linux archive into the build context as
# `ferris-idea`, with the archive's licence files in `doc/`.
#
# The base is distroless (C and C++ runtime of Debian 13, no shell, no package manager) and runs as
# its non-root user 65532. The program also links the X11 and keyboard libraries of its window
# toolkit; they are taken from Debian 13 for the target architecture without running anything of
# that architecture, and recorded in /var/lib/dpkg/status.d so scanners and the SBOM see them.
# Both base images are pinned by digest; Dependabot does not follow this file, the pins are moved
# by hand.

ARG DEBIAN_IMAGE=docker.io/library/debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG RUNTIME_IMAGE=gcr.io/distroless/cc-debian13:nonroot@sha256:29ee70762214fe8190cea04ef1c0a84a8365879e047ce8f911ae5a5ab2355fa2

FROM --platform=$BUILDPLATFORM ${DEBIAN_IMAGE} AS libs
ARG TARGETARCH
RUN set -eu; \
    dpkg --add-architecture "$TARGETARCH"; \
    apt-get update -q; \
    mkdir -p /debs /out/var/lib/dpkg/status.d /out/workspace; \
    cd /debs; \
    for p in libxcb1 libxau6 libxdmcp6 libbsd0 libmd0 libxkbcommon0 libxkbcommon-x11-0 libxcb-xkb1; do \
      apt-get download -q "$p:$TARGETARCH"; \
    done; \
    for d in ./*.deb; do \
      dpkg-deb -x "$d" /out; \
      p=$(dpkg-deb -f "$d" Package); \
      { dpkg-deb -f "$d" Package Version Architecture Source Homepage; \
        echo "Status: install ok installed"; } > "/out/var/lib/dpkg/status.d/$p"; \
    done; \
    if [ -d /out/lib ]; then mkdir -p /out/usr/lib; cp -a /out/lib/. /out/usr/lib/; rm -rf /out/lib; fi; \
    rm -rf /out/usr/share/lintian /out/usr/share/man; \
    ls -R /out/usr/lib

FROM ${RUNTIME_IMAGE}
COPY --from=libs /out/usr/ /usr/
COPY --from=libs /out/var/lib/dpkg/status.d/ /var/lib/dpkg/status.d/
COPY --from=libs --chown=65532:65532 /out/workspace /workspace
COPY ferris-idea /usr/bin/ferris-idea
COPY doc/ /usr/share/doc/ferris-idea/
USER 65532:65532
WORKDIR /workspace
ENTRYPOINT ["/usr/bin/ferris-idea"]
CMD ["mcp", "/workspace"]
