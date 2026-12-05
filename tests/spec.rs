//! The executable spec: the Gherkin features in `features/`, run against the real `neoc` binary.
//!
//! Each scenario becomes one Luau script that requires the built module from an install folder on
//! LUA_CPATH, as a user's script would. JSON is compared here with serde_json, independently of the
//! module; Luau values are compared in Luau. `@kit` scenarios run the neoc module kit's bench and are
//! skipped unless SPEC_KIT=1.
//!
//!     NEOC=/path/to/neoc cargo test --test spec

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use cucumber::{World, given, then, when};

const MODULE: &str = "simd_json";

#[derive(Debug, Default, World)]
struct Spec {
    /// The Luau expression a When step calls.
    call: Option<String>,
    installed: bool,
    allowed: bool,
    output: Option<Output>,
}

// ---------------------------------------------------------------- the module in neoc

fn neoc() -> PathBuf {
    std::env::var_os("NEOC").map(PathBuf::from).unwrap_or_else(|| "neoc".into())
}

/// A folder holding the built library as neoc-simd_json.<ext>, as an install would.
fn install() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
        // `cargo test` builds the cdylib beside the test binary, in target/<profile>/deps.
        let deps = std::env::current_exe().unwrap().parent().unwrap().to_owned();
        let built = deps.join(format!("lib{MODULE}.{ext}"));
        assert!(built.is_file(), "{} not built", built.display());
        let dir = std::env::temp_dir().join(format!("{MODULE}-spec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&built, dir.join(format!("neoc-{MODULE}.{ext}"))).unwrap();
        dir
    })
}

fn cpath(dir: &Path) -> String {
    let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
    format!("{}/neoc-?.{ext}", dir.display())
}

/// Runs a Luau script under neoc with the module installed and/or granted.
fn run(script: &str, installed: bool, allowed: bool) -> Output {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let file = install().join(format!("scenario{}.luau", COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&file, script).unwrap();
    let mut command = Command::new(neoc());
    command.args(["run", "--no-prompt"]);
    if allowed {
        command.args(["--allow", MODULE]);
    }
    let empty = std::env::temp_dir().join(format!("{MODULE}-spec-empty"));
    std::fs::create_dir_all(&empty).unwrap();
    command.env("LUA_CPATH", cpath(if installed { install() } else { &empty }));
    command.arg(&file).output().unwrap_or_else(|e| panic!("cannot run {}: {e} (set NEOC)", neoc().display()))
}

const HELPERS: &str = r#"
local function equal(a, b)
    if type(a) ~= type(b) then return false end
    if type(a) ~= "table" then return a == b end
    for k, v in pairs(a) do if not equal(v, b[k]) then return false end end
    for k in pairs(b) do if a[k] == nil then return false end end
    return true
end
local function show(v)
    if type(v) == "table" then
        local parts = {}
        for k, x in pairs(v) do parts[#parts + 1] = tostring(k) .. " = " .. show(x) end
        table.sort(parts)
        return "{ " .. table.concat(parts, ", ") .. " }"
    end
    if type(v) == "string" then return string.format("%q", v) end
    return tostring(v)
end
"#;

/// Calls the scenario's expression and prints one line: `raised`, `nil`, or `expect`'s verdict.
fn outcome(world: &Spec, expect: &str) -> (String, String) {
    let call = world.call.as_deref().expect("a When step sets the call");
    let script = format!(
        "local simd_json = require(\"{MODULE}\")\n{HELPERS}\n\
         local ok, value, err = pcall(function() return {call} end)\n\
         if not ok then print(\"raised\\t\" .. tostring(value)) return end\n\
         if value == nil then print(\"nil\\t\" .. tostring(err)) return end\n{expect}\n"
    );
    let output = run(&script, true, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "neoc failed: {}\n{}", String::from_utf8_lossy(&output.stderr), stdout);
    let line = stdout.lines().last().unwrap_or_default().to_owned();
    let (kind, detail) = line.split_once('\t').unwrap_or((&line, ""));
    (kind.to_owned(), detail.to_owned())
}

/// Luau source for a JSON text, verbatim.
fn luau_text(text: &str) -> String {
    format!("[==[{text}]==]")
}

/// Named inputs a table cell cannot spell.
fn fixture(name: &str) -> Option<&'static str> {
    match name {
        "a table that contains itself" => Some("(function() local t = {} t.self = t return t end)()"),
        "[[[[ nested past 128 levels" => Some(r#"string.rep("[", 200) .. string.rep("]", 200)"#),
        _ => None,
    }
}

// ---------------------------------------------------------------- encode and decode

#[when(regex = r"^I encode (.+)$")]
fn encode(world: &mut Spec, value: String) {
    let value = fixture(&value).map(str::to_owned).unwrap_or(value);
    world.call = Some(format!("simd_json.encode({value})"));
}

#[when(regex = r"^I decode (.+)$")]
fn decode(world: &mut Spec, text: String) {
    let text = fixture(&text).map(str::to_owned).unwrap_or_else(|| luau_text(&text));
    world.call = Some(format!("simd_json.decode({text})"));
}

#[when(regex = r"^I pass the number (\d+) to decode$")]
fn decode_number(world: &mut Spec, number: String) {
    world.call = Some(format!("simd_json.decode({number})"));
}

fn encoded(world: &Spec) -> String {
    let (kind, detail) = outcome(world, r#"print("value\t" .. tostring(value))"#);
    assert_eq!(kind, "value", "expected JSON, got {kind}: {detail}");
    detail
}

#[then(regex = r"^I get the JSON (.+)$")]
fn exact_json(world: &mut Spec, json: String) {
    assert_eq!(encoded(world), json);
}

#[then(regex = r"^I get JSON equivalent to (.+)$")]
fn equivalent_json(world: &mut Spec, json: String) {
    let got = encoded(world);
    let got_value: serde_json::Value = serde_json::from_str(&got).unwrap_or_else(|e| panic!("{got} is not JSON: {e}"));
    let want: serde_json::Value = serde_json::from_str(&json).expect("the expected JSON parses");
    assert_eq!(got_value, want, "got {got}");
}

#[then(regex = r"^I get the value (.+)$")]
fn luau_value(world: &mut Spec, expected: String) {
    let expect = format!(
        "local expected = ({expected})\n\
         if equal(value, expected) then print(\"equal\") else print(\"differs\\t\" .. show(value)) end"
    );
    let (kind, detail) = outcome(world, &expect);
    assert_eq!(kind, "equal", "got {kind}: {detail}");
}

fn reported(world: &Spec) -> String {
    let (kind, detail) = outcome(world, r#"print("value\t" .. show(value))"#);
    assert_eq!(kind, "nil", "expected nil and a message, got {kind}: {detail}");
    assert!(!detail.is_empty() && detail != "nil", "the message is empty");
    detail
}

#[then(regex = r"^I get nil and a message$")]
fn nil_and_message(world: &mut Spec) {
    reported(world);
}

#[then(regex = r#"^I get nil and a message mentioning "(.+)"$"#)]
fn nil_and_message_mentioning(world: &mut Spec, words: String) {
    let message = reported(world);
    assert!(message.contains(&words), "{message:?} does not mention {words:?}");
}

#[then(regex = r#"^the call raises "(.+)"$"#)]
fn raises(world: &mut Spec, words: String) {
    let (kind, detail) = outcome(world, r#"print("value\t" .. show(value))"#);
    assert_eq!(kind, "raised", "expected an error, got {kind}: {detail}");
    assert!(detail.contains(&words), "{detail:?} does not mention {words:?}");
}

// ---------------------------------------------------------------- require

#[given(regex = r"^simd_json is installed on LUA_CPATH$")]
fn installed(world: &mut Spec) {
    world.installed = true;
}

#[given(regex = r"^simd_json is not on LUA_CPATH$")]
fn not_installed(world: &mut Spec) {
    world.installed = false;
}

#[given(regex = r"^the script is allowed simd_json$")]
fn allowed(world: &mut Spec) {
    world.allowed = true;
}

#[given(regex = r"^the script is not allowed simd_json$")]
fn not_allowed(world: &mut Spec) {
    world.allowed = false;
}

#[when(regex = r"^the script requires simd_json$")]
fn require(world: &mut Spec) {
    let script = format!("local m = require(\"{MODULE}\")\nprint(type(m.decode), type(m.encode))\n");
    world.output = Some(run(&script, world.installed, world.allowed));
}

fn required(world: &Spec) -> (&Output, String) {
    let output = world.output.as_ref().expect("the script ran");
    (output, String::from_utf8_lossy(&output.stderr).into_owned())
}

#[then(regex = r"^it gets the module$")]
fn gets_module(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "function\tfunction");
}

#[then(regex = r"^neoc refuses with a permission error naming simd_json$")]
fn refused(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(!output.status.success());
    assert!(stderr.contains("permission denied") && stderr.contains(MODULE), "{stderr}");
}

#[then(regex = r"^neoc reports the module is not found and lists the paths it tried$")]
fn not_found(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(!output.status.success());
    assert!(stderr.contains("not found") && stderr.contains(&format!("neoc-{MODULE}")), "{stderr}");
}

// ---------------------------------------------------------------- performance (@kit)

/// The kit's bench report, run once for all @kit scenarios.
fn bench() -> &'static serde_json::Value {
    static REPORT: OnceLock<serde_json::Value> = OnceLock::new();
    REPORT.get_or_init(|| {
        let repo = env!("CARGO_MANIFEST_DIR");
        let image = std::env::var("KIT_IMAGE").unwrap_or_else(|_| "neoc-module-kit".into());
        // The bench exits non-zero when a gate fails; the scenarios read the report instead.
        Command::new("docker")
            .args(["run", "--rm", "-v", &format!("{repo}:/work"), "-v", "neoc-kit-cache:/cache", &image, "bench"])
            .status()
            .expect("docker runs the neoc module kit");
        let report = std::fs::read_to_string(Path::new(repo).join("bench/out/bench.json")).expect("bench.json");
        serde_json::from_str(&report).unwrap()
    })
}

#[when(regex = r"^the neoc module kit benches (\w+) against OpenResty's cjson$")]
fn benches(world: &mut Spec, operation: String) {
    bench();
    world.call = Some(operation);
}

#[then(regex = r"^simd_json takes at most ([\d.]+) times cjson's time$")]
fn at_most(world: &mut Spec, limit: f64) {
    let operation = world.call.as_deref().unwrap();
    let ratio = bench()["operations"][operation]["openresty-cjson"]["ratio"]
        .as_f64()
        .unwrap_or_else(|| panic!("no ratio for {operation} in bench.json"));
    assert!(ratio <= limit, "{operation}: {ratio:.3}× cjson's time");
}

fn main() {
    let kit = std::env::var("SPEC_KIT").is_ok_and(|v| v == "1");
    futures::executor::block_on(
        Spec::cucumber()
            .fail_on_skipped()
            .filter_run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/features"), move |feature, _, scenario| {
                let tagged = |tags: &[String]| tags.iter().any(|t| t == "kit");
                kit || !(tagged(&feature.tags) || tagged(&scenario.tags))
            }),
    );
}
