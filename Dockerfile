FROM rust:1.100-slim-trixie AS app
WORKDIR /app
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
# This program must have the same version as the library.
RUN cargo install --locked --root /tools wasm-bindgen-cli \
    --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/.*"\(.*\)"/\1/p}' Cargo.lock)"
COPY src ./src
COPY bonds ./bonds
COPY readings ./readings
COPY figures ./figures
RUN cargo build --locked --release \
    && cargo build --locked --profile web --lib --target wasm32-unknown-unknown \
    && /tools/bin/wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir /engine \
        target/wasm32-unknown-unknown/web/covenantlens.wasm \
    && target/release/covenantlens library /engine/library.json

FROM node:26-trixie-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
COPY --from=app /engine ./src/engine
RUN npm run build

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=app /app/target/release/covenantlens /usr/local/bin/covenantlens
COPY --from=web /web/dist /web
ENV COVENANTLENS_WEB=/web COVENANTLENS_LISTEN=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["covenantlens"]
CMD ["serve"]
