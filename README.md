# simd_json for neoc

[![Live CI status](https://github.com/flying-dice/neoc-vnd-simd-json/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-simd-json/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-simd-json/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-simd-json/metrics/dashboard.dark.svg">
    <img alt="Module health dashboard: feature coverage, unit coverage and benchmark history from CI. See CI for details." src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-simd-json/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

Feature coverage measures Rust source lines executed through the Gherkin `.feature` files; unit coverage measures the
same source lines independently through Rust unit tests. Performance shows this module's own measured timings per Linux
architecture. The dashboard is read from the repository's dedicated `metrics` branch, which the shared native-module CI
workflow updates after each push or manual run on `main`; a measurement that CI could not collect is shown as
unavailable. The CI badge above is live.

The [simd-json](https://github.com/simd-lite/simd-json) crate as a native neoc module, required through a Luau alias and
granted by its library name, `simd_json`. It ships as a shared library (`.so`, `.dylib` on macOS); nothing is linked
into neoc. This is the reference module for native neoc modules; to start a new one, use
[neoc-module-template](https://github.com/flying-dice/neoc-module-template) ([a new module](#make-a-new-module)).

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Nothing fetches it for you: Lute's `lute pkg
install` gets this repository's source, not the library. Download it once per machine, into a `native/` folder in your
project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-simd_json-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-simd-json/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-simd_json.$e" &&
  mv "native/neoc-simd_json.$e" "native/simd_json.$e" && rm "$a" "$a.sha256"
```

The commands are chained, so nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. If it
fails, delete the downloads and don't use them.

The rename matters: you grant a library by its file name up to the first dot, without a leading `lib`, so
`simd_json.so` is granted as `simd_json`. Windows has no build; native modules aren't supported there. Don't commit
`native/`: each machine fetches its own.

## Use it

In your project, map an alias to the library in `.luaurc`, adding the line to your existing aliases:

```json
{ "aliases": { "simd_json": "./native/simd_json" } }
```

Then grant it by name: `neoc run --allow simd_json main.luau`.

To try it on its own, in a new folder so nothing of yours is overwritten:

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
mkdir simd-json-demo && cd simd-json-demo && {   # stops here if the folder exists
a=neoc-simd_json-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-simd-json/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-simd_json.$e" &&
  mv "native/neoc-simd_json.$e" "native/simd_json.$e" && rm "$a" "$a.sha256" &&
  echo '{ "aliases": { "simd_json": "./native/simd_json" } }' > .luaurc &&
  cat > demo.luau <<'LUAU' && neoc run --allow simd_json demo.luau
local json = require("@simd_json") -- or require("./native/simd_json")
local doc = assert(json.decode('{"name":"ada","tags":["a","b"],"none":null}'))
assert(doc.tags[2] == "b" and doc.none == json.null)
print((json.encode({ name = "ada", tags = { "a", "b" } })))
LUAU
}
# neoc-simd_json-0.1.0-x86_64-unknown-linux-gnu.tar.gz: OK
# {"name":"ada","tags":["a","b"]}
```

**From a package that depends on it.** A package that requires `@simd_json` (such as
[neoc-rc](https://github.com/flying-dice/neoc-rc)'s `@rc/simd`) finds it through your project's `.luaurc`, so the two
steps above are all it needs: fetch the library, then alias it as `simd_json`. Building an app with the right library for
each target (`neoc build`, [NeoC decision 041](https://github.com/flying-dice/neoc/blob/main/crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md))
is to take each target's library from these same release archives. That isn't built yet.

**Typing in luau-lsp.** The generated [`types/simd_json.d.luau`](types/simd_json.d.luau) declares `require("simd_json")`
only, the legacy import, so luau-lsp rejects `require("@simd_json")` with it. The declaration is generated from the
schema, so it is not edited in this repository; make a project copy that also accepts the alias, and pass that copy to
luau-lsp as the definitions file:

```sh
sed 's|^declare require: ((path: "simd_json") -> simd_json)$|&\n\t\& ((path: "@simd_json") -> simd_json)|' \
  /path/to/simd_json.d.luau > simd_json.alias.d.luau
```

The grant is the library's name, never the alias: `--allow simd_json`, or `NEOC_ALLOW=simd_json`. A script that holds it
can run any code the library holds; this module reads nothing but its arguments and opens no files or sockets.

The older bare-name way, `require("simd_json")` with `neoc-simd_json.so` on `LUA_CPATH`, still works in neoc v0.3.2
but is deprecated and will be retired: move to an alias or a relative path. Its declaration is the shipped
`types/simd_json.d.luau` as it is.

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
([`bench/workloads.lua`](bench/workloads.lua)). The table is a recorded v0.2.0 snapshot of neoc's time over cjson's, kept
as the comparison with cjson; the dashboard above tracks this module's own timings over time:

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
root. It builds what it tests and writes reports to `bench/out/`.

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.2 "$@"; }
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

This module builds against NeoC v0.3.2, the release that loads native libraries through aliases. `neoc-module` and
`neoc-module-spec` in `Cargo.toml`, the `native-module-ci.yml` and `native-module-release.yml` refs with `neoc: 0.3.2`,
and the kit `:0.3.2` all name that release (the kit refuses a mix). To move to a newer NeoC, change all of them together,
run `cargo update -p neoc-module`, and tag `v<version>` to release.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
