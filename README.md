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

```sh
cargo build --release
cp target/release/libsimd_json.so /install/neoc-simd_json.so    # .dylib on macOS
LUA_CPATH='/install/neoc-?.so' neoc run --no-prompt --allow simd_json tests/simd_json.luau
```

## Why simd-json, and how fast

Decoding feeds simd-json's parser straight onto the Lua stack and encoding walks the table in place, with no
intermediate tree. `bench/` compares it, under neoc, with the cjson that OpenResty ships, using the neoc module
kit image from the repository root (reports go to `bench/out/`):

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit bench
```

On an Apple-silicon Docker host, pinned to one CPU, simd-json was the fastest of sonic-rs, simd-json and
serde_json behind the same code, and this module ran at 0.85–0.99× cjson's time on a 96-job queue and a
500-record page, decoding and encoding.
