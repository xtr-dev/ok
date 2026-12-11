# The ok container image: the released Linux binary and nothing else.
#
# This file does not compile ok. .github/workflows/docker.yml downloads the
# binaries of a published release, checks them against the release's
# SHA256SUMS and builds this image from them, so the image holds exactly the
# file that the install scripts install. The build context is a folder with
# ok-amd64, ok-arm64, LICENSE-MIT, LICENSE-APACHE and THIRD_PARTY.md.
#
# The binaries are statically linked, so the image needs no base system. It
# therefore has no shell, no other programs and no CA certificates: see the
# "Container image" section of the README for what that means in use.
FROM scratch

# Set by docker buildx to the architecture being built: amd64 or arm64.
ARG TARGETARCH

COPY --chmod=755 ok-${TARGETARCH} /ok

# The licences and the notices of the crates built into the binary travel
# with it, as they do in a release.
COPY LICENSE-MIT LICENSE-APACHE THIRD_PARTY.md /licenses/

# A project is mounted here: docker run --rm -v "$PWD:/work" IMAGE task
WORKDIR /work

# The trust store (SPEC.md 16) lives in this folder. Nothing is stored in
# it unless a volume is mounted there, so a run in a container passes
# --trust or sets OK_TRUST=1, as in CI.
ENV OK_CONFIG_DIR=/config

ENTRYPOINT ["/ok"]
