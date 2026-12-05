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

- `decode(text)` returns plain Lua values. JSON `null` is `simd_json.null`.
- `encode(value)` writes compact JSON. A table whose keys are exactly 1..n is an array, an empty table is `{}`,
  any other table is an object (number keys become strings).
- A wrong argument raises. Text that is not JSON, or a value JSON cannot hold, returns `nil, message`.
- Nesting is limited to 128 levels in both directions.

Declarations for luau-lsp: [`types/simd_json.d.luau`](types/simd_json.d.luau).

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

Decoding feeds simd-json's parser straight onto the Lua stack and encoding walks the table in place, with no
intermediate tree. `bench/` compares it, under neoc, with the cjson that OpenResty ships, using the neoc module
kit image from the repository root (reports go to `bench/out/`):

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit bench
```

On an Apple-silicon Docker host, pinned to one CPU, simd-json was the fastest of sonic-rs, simd-json and
serde_json behind the same code. This module runs level with cjson on a small 96-job queue (0.93–1.02× its time
across runs, within run-to-run noise) and faster on a 500-record page (0.83–0.92×), decoding and encoding.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
