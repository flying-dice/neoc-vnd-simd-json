# simd_json for neoc

The [simd-json](https://github.com/simd-lite/simd-json) crate as a native neoc module: `require("simd_json")`, granted
as `simd_json`. It ships as a shared library, `neoc-simd_json.so` (`.dylib` on macOS), that `neoc` loads from
`LUA_CPATH`; nothing is linked into neoc. This repository is also the template every native neoc module starts from:
[make a new module from it](#make-a-new-module-from-this-repository).

```luau
local json = require("simd_json")
local doc = assert(json.decode('{"name":"ada","tags":["a","b"],"none":null}'))
assert(doc.tags[2] == "b" and doc.none == json.null)
print(json.encode({ name = "ada", tags = { "a", "b" } }))
```

- `decode(text)` returns plain Luau values. JSON `null` is `simd_json.null`. Decoded arrays are marked, so an empty one
  is written as `[]` again.
- `encode(value)` writes compact JSON. A table whose keys are exactly 1 to n is an array, an empty table is `{}` unless
  it is an array `decode` returned, and any other table is an object whose number keys are written as text. `nil` is
  written as `null`.
- A wrong argument raises. Text that is not JSON returns `nil, err` with `err.kind == "syntax"`; a value JSON cannot
  hold returns `nil, err` with `err.kind == "unsupported"`. Every error has a `message`.
- Nesting is limited to 127 levels in both directions, neoc's own limit; a table that contains itself is refused.

The luau-lsp declarations, [`types/simd_json.d.luau`](types/simd_json.d.luau), are generated from the API's Rust
signatures and doc comments and ship in the release archive.

## How fast

Decoding walks simd-json's tape of parsed nodes straight onto the Lua stack, and encoding walks the table where it lies
into simd-json's serializer: no intermediate tree, no reference per value. The kit's bench times both under neoc against
the cjson OpenResty ships, on a 4 KB and a 512 KB document holding every kind of JSON value
([`bench/workloads.lua`](bench/workloads.lua)); neoc's time over cjson's:

| operation | GitHub Linux x86-64 | GitHub Linux arm64 | Apple silicon, Docker |
|---|--:|--:|--:|
| decode 4 KB | 0.76 | 0.98 | 0.92 |
| encode 4 KB | 0.75 | 0.79 | 0.75 |
| decode 512 KB | 0.72 | 0.91 | 0.85 |
| encode 512 KB | 0.72 | 0.76 | 0.67 |

Medians of 8 rotated trials pinned to one CPU, from CI run
[47588800859](https://github.com/flying-dice/neoc-vnd-simd-json/actions/runs/47588800859) and a local run; simd-json
uses AVX2 on x86-64. CI fails an operation over 1.5x cjson's time and warns over 1.1x. Of sonic-rs, simd-json and
serde_json behind the same code, simd-json was the fastest.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:edge "$@"; }
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench against cjson, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage: 100% of src/ lines, through the features alone
kit coverage-units              # unit coverage: 100% of src/ lines, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                      # instructions per call; then -- --baseline=before
kit profile decode_large --side neoc --save-baseline before   # per-function cost in neoc; then --baseline before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change, and
`cargo fmt` formats in the style `lint` checks. CI runs the same checks on Linux amd64 and arm64, and the spec on macOS
for a NeoC release.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a
clone), linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md), how to
change a module (the story first, baselines before, numbers after), and
[executable-specs](.agents/skills/executable-specs/SKILL.md), how to write and keep the Gherkin in `features/`.

## Make a new module from this repository

A module puts a Luau API on a Rust crate. Create `flying-dice/neoc-vnd-<name>` from
[neoc-module-template](https://github.com/flying-dice/neoc-module-template) (this repository), clone it with
`--recurse-submodules`, and replace what is simd_json's:

| file | what to write |
|---|---|
| `Cargo.toml` | `[package] name = "neoc-<name>"` and its description; `[lib] name = "<name>"`; your crate in `[dependencies]` instead of simd-json, serde and thiserror (keep `features = ["serde"]` on neoc-module only for a serde format) |
| `bench/kit.toml` | `[module] name = "<name>"`; `[[reference]]`: the library people use for this today, as OpenResty ships it (`kind = "openresty"`) or plain Lua at a pinned commit (`kind = "lua"`) |
| `src/lib.rs` | your API, `#[mlua_ir::module("<name>")] mod api { ... }`, then `neoc_module::module!(<name>, api);`; a ```` ```luau ```` example on every function |
| `src/<file>.rs`, `src/<file>_tests.rs` | the work, on the raw Lua stack where values are many, and its unit tests (`decode.rs` is the pattern) |
| `types/<name>.d.luau` | delete `simd_json.d.luau`, then `NEOC_REGENERATE=1 cargo test --no-default-features --lib` |
| `features/*.feature` | your user stories; keep the set's shape: what goes in and comes out, round trips, failures, untrusted input, sizes |
| `tests/spec.rs` | the steps your stories need; the World, the generic steps and the require, types and performance features come with neoc-module-spec |
| `bench/workloads.lua` | your inputs, defined once: `bench.lua` times them against the reference, `benches/units.rs` counts their instructions and the size stories use them |
| `bench/bench.lua`, `benches/units.rs` | your operations, the same calls on both sides; your units, plus a floor that isolates the wrapped crate |
| `README.md` | what the module is for, its API and its numbers |

Keep everything else as it is: `.cargo/config.toml`, `.github/workflows/`, `.gitignore`, the two skill submodules and
their `.claude` links, the licences, the gates in `bench/kit.toml`, the NeoC pins, and rustfmt's and clippy's default style. They are the same in every module, and
what modules share comes from NeoC at one version: `neoc-module` (mlua, mlua-ir, `module!`, the serde bridge, the test
helpers), `neoc-module-spec` (the spec), the kit image and the reusable workflows. `kit doctor --strict`, the first job
of CI, refuses a repository that copies any of it or leaves out a template file, naming the rule and the fix (the
[DRY rules](https://github.com/flying-dice/neoc/blob/develop/tooling/module-kit/README.md#dry-rules)). If your module
needs something every module would want, add it to NeoC instead.

A module is performance aware from its first commit: the bench gates every operation at 1.5x the reference's time and
warns over 1.1x, the unit benches give instruction counts to compare against a baseline, and both coverage gates hold
at 100% of `src/` lines. A change is done when all of that passes in CI.

## NeoC version

This module follows NeoC edge until NeoC v0.2.0 is released: `neoc-module` and `neoc-module-spec` are pinned to a
`develop` commit, CI calls `native-module-ci.yml@develop` with `neoc: edge`, and the kit is `:edge`. At the release the
pins become `tag = "v0.2.0"`, CI `@v0.2.0` with `neoc: 0.2.0` and the kit `:0.2.0`. `release.yml` already names v0.2.0,
since a release is built against a NeoC release, never edge; once everything names it, tag `v<version>` to release.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
