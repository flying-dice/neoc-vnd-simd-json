# simd_json for neoc

The [simd-json](https://github.com/simd-lite/simd-json) crate as a native neoc module, required through a Luau alias and
granted by its library name, `simd_json`. It ships as a shared library (`.so`, `.dylib` on macOS); nothing is linked
into neoc. This is the reference module for native neoc modules; to start a new one, use
[neoc-module-template](https://github.com/flying-dice/neoc-module-template) ([a new module](#make-a-new-module)).

## Use it

Put the library in your project under the name `simd_json` (the release archive's `neoc-simd_json.so` is renamed; a
file's name up to its first dot, without a leading `lib`, is the name you grant), map an alias to it in `.luaurc`, and
grant it by that name:

```sh
mkdir -p native
cp neoc-simd_json.dylib native/simd_json.dylib   # .so on Linux
echo '{ "aliases": { "simd_json": "./native/simd_json" } }' > .luaurc
cat > main.luau <<'LUAU'
local json = require("@simd_json") -- or require("./native/simd_json")
local doc = assert(json.decode('{"name":"ada","tags":["a","b"],"none":null}'))
assert(doc.tags[2] == "b" and doc.none == json.null)
print((json.encode({ name = "ada", tags = { "a", "b" } })))
LUAU
neoc run --allow simd_json main.luau
# {"name":"ada","tags":["a","b"]}
```

The grant is the library's name, never the alias: `--allow simd_json`, or `NEOC_ALLOW=simd_json`. A script that holds it
can run any code the library holds; this module reads nothing but its arguments and opens no files or sockets.

The older bare-name way, `require("simd_json")` with `neoc-simd_json.so` on `LUA_CPATH`, still works in neoc v0.3.0
but is deprecated and will be retired: move to an alias or a relative path.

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

| operation | GitHub Linux x86-64 | GitHub Linux arm64 |
|---|--:|--:|
| decode 4 KB | 0.76 | 0.92 |
| encode 4 KB | 0.63 | 0.81 |
| decode 512 KB | 0.67 | 0.86 |
| encode 512 KB | 0.60 | 0.77 |

Medians of 8 rotated trials pinned to one CPU, from the v0.2.0 CI run
[47611183991](https://github.com/flying-dice/neoc-vnd-simd-json/actions/runs/47611183991); simd-json uses AVX2 on
x86-64. CI fails an operation over 1.5x cjson's time and warns over 1.1x. Of sonic-rs, simd-json and serde_json behind
the same code, simd-json was the fastest. Both coverage gates, the spec's features and the unit tests, hold at 100% of
`src/` lines (79 of 79) in that run, on both architectures.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }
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
[fd-build](.agents/skills/fd-build/SKILL.md), how to build, starting with the Gherkin in `features/` written from the user stories.

## Make a new module

Start from [neoc-module-template](https://github.com/flying-dice/neoc-module-template): choose **Use this template** on
GitHub, create `flying-dice/neoc-vnd-<name>`, clone it with `--recurse-submodules` and follow its README, which renames
and rewrites it file by file. It carries this module's code under a placeholder name and passes the same CI as it
stands. This repository stays the reference: the finished form of that example, with its bench numbers.

## NeoC version

This module is moving to NeoC v0.3.0, the release that loads native libraries through aliases. Until it is published,
`neoc-module` and `neoc-module-spec` in `Cargo.toml` are path dependencies on a local NeoC tree (the `lute` branch), each
marked `TODO(release)`. At the release, replace both with `git = "https://github.com/flying-dice/neoc", tag = "v0.3.0"`,
then change the CI `native-module-ci.yml@v0.3.0` ref with `neoc: 0.3.0`, `release.yml` and the kit `:0.3.0` together
(the kit refuses a mix), run `cargo update -p neoc-module`, and tag `v<version>` to release.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
