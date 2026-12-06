# NeoC vendor module `simd_json`

The [simd-json](https://github.com/simd-lite/simd-json) crate as a native neoc module: `require("simd_json")`,
granted as `simd_json`. It is built as a shared library (`neoc-simd_json.so` / `.dylib`) that `neoc` loads from
`LUA_CPATH`, not linked into neoc.

```luau
local json = require("simd_json")
local doc = assert(json.decode('{"name":"ada","tags":["a","b"],"none":null}'))
assert(doc.tags[2] == "b" and doc.none == json.null)
print(json.encode({ name = "ada", tags = { "a", "b" } }))
```

- `decode(text)` returns plain Lua values. JSON `null` is `simd_json.null`. Decoded arrays are marked, so an
  empty one is written as `[]` again.
- `encode(value)` writes compact JSON. A table whose keys are exactly 1..n is an array, an empty table is `{}`
  unless it is an array `decode` returned, and any other table is an object (number keys become strings).
  `nil` is written as `null`.
- A wrong argument raises. Text that is not JSON returns `nil, err` with `err.kind == "syntax"`; a value JSON
  cannot hold returns `nil, err` with `err.kind == "unsupported"`. Every error has a `message`.
- Nesting is limited to 127 levels (`neoc_module::MAX_DEPTH`, neoc's own limit) in both directions.

The API is an [mlua-ir](https://github.com/flying-dice/mlua-ir) module, so the luau-lsp declarations,
[`types/simd_json.d.luau`](types/simd_json.d.luau), are generated from the Rust signatures and doc comments. A
unit test fails when they are out of date, and runs every doc example. Regenerate them with

```sh
NEOC_REGENERATE=1 cargo test --no-default-features --lib
```

## Build and test

The executable spec is [`features/`](features): user stories in Gherkin, run by cucumber-rs
([`tests/spec.rs`](tests/spec.rs)) against the built library as a black box. The neoc module kit image builds
the release library, benches it against OpenResty's cjson, then runs every feature with the image's `neoc`
loading that library from `LUA_CPATH`; the spec itself never builds or looks for the library:

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit spec              # all features
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit spec --no-bench   # skip performance
```

Unit benches ([`benches/units.rs`](benches/units.rs), gungraun) count the instructions of the module's own
functions, with Luau embedded, and compare with a saved baseline:

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit units -- --save-baseline=before
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit units -- --baseline=before
```

To use the module elsewhere:

```sh
cargo build --release
cp target/release/libsimd_json.so /install/neoc-simd_json.so    # .dylib on macOS
LUA_CPATH='/install/neoc-?.so' neoc run --allow simd_json script.luau
```

## Why simd-json, and how fast

Decoding walks simd-json's tape of parsed nodes straight onto the Lua stack, and encoding walks the table in place,
with no intermediate tree. `bench/` compares it, under neoc, with the cjson that OpenResty ships, using the neoc module
kit image from the repository root (reports go to `bench/out/`):

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit bench
```

On an Apple-silicon Docker host, pinned to one CPU, simd-json was the fastest of sonic-rs, simd-json and
serde_json behind the same code. This module runs level with cjson on a small 96-job queue (0.89–1.04× its time
across runs, within run-to-run noise) and faster on a 500-record page (0.82–0.89×), decoding and encoding. The
performance gate fails above 1.5× cjson's time and warns above 1.1×. On GitHub's Linux x86-64 runners it ran at
0.70–0.89×, where simd-json uses AVX2.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
