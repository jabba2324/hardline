# The game server and the index. Neither contains any graphics code.
#
#   docker build --target server -t hardline-server .
#   docker build --target index  -t hardline-index .

FROM rust:1.99-slim AS build
WORKDIR /src
# Fewer jobs than cores, if the machine has other things to do.
ARG JOBS=default
COPY . .
# The graphical client is part of the workspace, so cargo wants to see a source
# file for it, but it isn't built.
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --release --locked -j $JOBS -p hardline-server -p hardline-index \
    && cp target/release/hardline-server target/release/hardline-index /

FROM gcr.io/distroless/cc-debian13:nonroot AS index
COPY --from=build /hardline-index /
EXPOSE 7770
HEALTHCHECK --interval=30s --timeout=3s CMD ["/hardline-index", "--check"]
ENTRYPOINT ["/hardline-index"]

FROM gcr.io/distroless/cc-debian13:nonroot AS server
COPY --from=build /hardline-server /
EXPOSE 7777
HEALTHCHECK --interval=30s --timeout=3s CMD ["/hardline-server", "--check"]
ENTRYPOINT ["/hardline-server"]
