# chess-engine

A from-scratch chess engine in Rust, compiled to WebAssembly, with a TypeScript + Canvas frontend so it's playable in the browser. Separate from [Chess-Playable](https://github.com/dylan-o/Chess-Playable) (the original Java/Processing desktop app), which is frozen as-is.

## Layout

- `engine/` — Rust crate: board representation, move generation/validation, checkmate/stalemate detection, and an alpha-beta minimax search with a material + piece-square-table evaluation.
- `web/` — Vite + TypeScript frontend: canvas board rendering and click-to-move UI, calling into the wasm engine.

## Setup

Requires Rust (via [rustup](https://rustup.rs)), the `wasm32-unknown-unknown` target, `wasm-pack`, and Node.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

cd web
npm install
npm run build:wasm   # compiles engine/ to web/src/wasm
npm run dev           # starts the dev server
```

## Testing the engine

```sh
cd engine
cargo test
```
