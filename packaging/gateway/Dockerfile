# The image of a workspace's egress gateway (docs/SELF_HOSTING.md, "The gateway's image"): the
# program `ferris-idea-serve` and the C and C++ runtime of Debian 13, no shell, no package manager,
# its non-root user 65532. The server starts it as `gateway …` with a read-only root file system and
# without capabilities, mounts and published ports (SPEC-0387 behaviour 34).
#
# The build context is a folder that holds the program for the engine's processor as
# `ferris-idea-serve` and nothing else. No step runs a program, so an image for another processor
# needs no emulation. The base is the one of packaging/container/Dockerfile; both pins are moved by hand.

ARG RUNTIME_IMAGE=gcr.io/distroless/cc-debian13:nonroot@sha256:29ee70762214fe8190cea04ef1c0a84a8365879e047ce8f911ae5a5ab2355fa2

FROM ${RUNTIME_IMAGE}
COPY --chmod=0555 ferris-idea-serve /usr/bin/ferris-idea-serve
USER 65532:65532
WORKDIR /
ENTRYPOINT ["/usr/bin/ferris-idea-serve"]
