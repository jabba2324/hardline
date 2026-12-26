# The game server and the index. Neither contains any graphics code.
#
#   docker build --target server -t hexfront-server .
#   docker build --target index  -t hexfront-index .

FROM rust:1.99-slim AS build
WORKDIR /src
# Fewer jobs than cores, if the machine has other things to do.
ARG JOBS=default
COPY . .
# The graphical client is part of the workspace, so cargo wants to see a source
# file for it, but it isn't built.
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --release --locked -j $JOBS -p hexfront-server -p hexfront-index \
    && cp target/release/hexfront-server target/release/hexfront-index /

FROM gcr.io/distroless/cc-debian13:nonroot AS index
COPY --from=build /hexfront-index /
EXPOSE 7770
HEALTHCHECK --interval=30s --timeout=3s CMD ["/hexfront-index", "--check"]
ENTRYPOINT ["/hexfront-index"]

FROM gcr.io/distroless/cc-debian13:nonroot AS server
COPY --from=build /hexfront-server /
EXPOSE 7777
HEALTHCHECK --interval=30s --timeout=3s CMD ["/hexfront-server", "--check"]
ENTRYPOINT ["/hexfront-server"]
