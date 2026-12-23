# The server and the site it serves, in one image.
#
#   docker build -t lowstack .
#   docker run -p 8080:8080 -v lowstack:/data lowstack serve --local --site /site --listen 0.0.0.0:8080

FROM rust:1.97-slim-trixie AS rust
RUN rustup target add wasm32-unknown-unknown && cargo install wasm-bindgen-cli --version 0.2.130 --locked
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY engine engine
COPY engine-wasm engine-wasm
COPY course course
COPY server server
COPY scripts scripts
RUN mkdir web && scripts/build-engine.sh && cargo build --profile server -p lowstack-server

FROM node:24-slim AS site
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY scripts ../scripts
COPY web ./
COPY --from=rust /src/web/generated generated
ARG SITE_URL=http://localhost:8080
ARG CONTACT
RUN SITE_URL=$SITE_URL CONTACT=$CONTACT ../scripts/build-site.sh

FROM debian:trixie-slim
RUN useradd --system --uid 10001 lowstack && install -d -o lowstack /data
COPY --from=rust /src/target/server/lowstack-server /usr/local/bin/
COPY --from=site /src/web/out /site
USER lowstack
EXPOSE 8080
# The C library keeps some memory for every thread it has seen. With two such pools the server
# stays under 100 MB, and it is no slower.
ENV MALLOC_ARENA_MAX=2 LOWSTACK_DATA=/data/lowstack.db
ENTRYPOINT ["lowstack-server"]
CMD ["serve", "--behind-proxy", "--site", "/site", "--listen", "0.0.0.0:8080"]
