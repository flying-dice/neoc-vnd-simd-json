//! The executable spec: the Gherkin features in `features/`, run against the built module as a black box.
//!
//! The neoc module kit runs it (`neoc-module-kit spec`): it builds the release library, benches it, then
//! runs this with the kit's `neoc` and the library it built. This file never builds or looks for the
//! library itself:
//!
//! - `NEOC`: the neoc binary to run scenarios with.
//! - `SPEC_LIBRARY`: the built library, named `neoc-simd_json.so` (or `.dylib`); its folder goes on LUA_CPATH.
//! - `SPEC_BENCH_REPORT`: the kit's bench.json; `@kit` scenarios run only when it is given.
//!
//! Each scenario is one Luau script requiring the module as a user's script would. JSON is compared here
//! with serde_json, independently of the module; Luau values are compared in Luau.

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
    /// Declared members: name to whether it is declared as a function.
    declared: Vec<(String, bool)>,
    /// Exported members: name to its Luau type.
    exported: Vec<(String, String)>,
    /// A sized document: the bytes asked for, the text, and the text after decoding and encoding it again.
    sized: Option<(usize, String, String)>,
}

// ---------------------------------------------------------------- the module in neoc

const KIT: &str = "run the spec through the neoc module kit: docker run --rm -v \"$PWD:/work\" -v neoc-kit-cache:/cache neoc-module-kit spec";

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_else(|| panic!("{name} is not set: {KIT}"))
}

fn neoc() -> PathBuf {
    env_path("NEOC")
}

/// The built library under test, as the kit hands it over.
fn library() -> &'static Path {
    static LIBRARY: OnceLock<PathBuf> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let library = env_path("SPEC_LIBRARY");
        assert!(library.is_file(), "SPEC_LIBRARY {} does not exist", library.display());
        let name = library.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with(&format!("neoc-{MODULE}.")), "SPEC_LIBRARY must be named neoc-{MODULE}.<ext>, not {name}");
        library
    })
}

/// The LUA_CPATH that finds the library under test, or (not installed) nothing.
fn cpath(installed: bool) -> String {
    if !installed {
        return format!("{}/neoc-?.so", scratch("empty").display());
    }
    let library = library();
    let ext = library.extension().unwrap().to_string_lossy();
    format!("{}/neoc-?.{ext}", library.parent().unwrap().display())
}

/// A folder of this run's own, for scenario scripts: never beside the library under test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{MODULE}-spec-{}", std::process::id())).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs a Luau script under neoc with the module installed and/or granted.
fn run(script: &str, installed: bool, allowed: bool) -> Output {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let file = scratch("scripts").join(format!("scenario{}.luau", COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&file, script).unwrap();
    let mut command = Command::new(neoc());
    command.args(["run", "--no-prompt"]);
    if allowed {
        command.args(["--allow", MODULE]);
    }
    command.env("LUA_CPATH", cpath(installed));
    command.arg(&file).output().unwrap_or_else(|e| panic!("cannot run NEOC {}: {e}", neoc().display()))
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
         if not ok then print(\"raised\\t\" .. (string.gsub(tostring(value), \"%s+\", \" \"))) return end\n\
         if value == nil then print(\"nil\\t\" .. tostring(if type(err) == \"table\" then err.message else err)) return end\n{expect}\n"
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
        "data nested 200 levels deep" => {
            Some("(function() local t = {} local c = t for _ = 1, 200 do c.x = {} c = c.x end return t end)()")
        }
        "a document nested 200 levels deep" => Some(r#"string.rep("[", 200) .. string.rep("]", 200)"#),
        "empty text" => Some(r#""""#),
        "text that is not UTF-8" => Some(r#""[\255]""#),
        "a string that is not UTF-8" => Some(r#""\255""#),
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

#[when(regex = r"^the JSON (.+) is decoded and encoded again$")]
fn decode_encode(world: &mut Spec, json: String) {
    world.call = Some(format!("simd_json.encode((simd_json.decode({})))", luau_text(&json)));
}

#[when(regex = r"^the value (.+) is encoded and decoded again$")]
fn encode_decode(world: &mut Spec, value: String) {
    world.call = Some(format!("simd_json.decode((simd_json.encode({value})))"));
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

// ---------------------------------------------------------------- documents of every size

/// A record holding every kind of JSON value; the document repeats it until it is big enough.
const RECORD: &str = r#"'{"id":%d,"name":"item-%d","text":"Zo\\u00eb \\"quoted\\" \\\\ \u{2713}\\nline two","negative":-%d,"fraction":%d.25,"exponent":1.5e3,"yes":true,"no":false,"none":null,"list":[1,"two",3.5,false,null],"empty_list":[],"empty_object":{},"nested":{"deep":{"deeper":[{"key":"value"}]}}}'"#;

#[when(regex = r"^a document of at least (\d+) (KB|MB) holding every kind of JSON value is decoded and encoded again$")]
fn sized_document(world: &mut Spec, amount: usize, unit: String) {
    let bytes = amount * if unit == "MB" { 1 << 20 } else { 1 << 10 };
    let script = format!(
        "local simd_json = require(\"{MODULE}\")\n\
         local parts, size, i = {{}}, 0, 0\n\
         while size < {bytes} do\n\
             i += 1\n\
             parts[i] = string.format({RECORD}, i, i, i, i)\n\
             size += #parts[i] + 1\n\
         end\n\
         local document = '{{\"records\":[' .. table.concat(parts, \",\") .. ']}}'\n\
         local value, decode_err = simd_json.decode(document)\n\
         assert(value ~= nil, decode_err and decode_err.message)\n\
         local again, encode_err = simd_json.encode(value)\n\
         assert(again ~= nil, encode_err and encode_err.message)\n\
         print(\"original\\t\" .. document)\n\
         print(\"encoded\\t\" .. again)\n"
    );
    let output = run(&script, true, true);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    let line = |prefix: &str| {
        stdout.lines().find_map(|l| l.strip_prefix(prefix)).unwrap_or_else(|| panic!("no {prefix} line")).to_owned()
    };
    world.sized = Some((bytes, line("original\t"), line("encoded\t")));
}

/// JSON equality with numbers compared by value: 1.5e3 written back as 1500 is the same number.
fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Number, Object};
    match (a, b) {
        (Number(x), Number(y)) => x.as_f64() == y.as_f64(),
        (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Object(x), Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

#[then(regex = r"^the JSON is equivalent to the original$")]
fn equivalent_to_original(world: &mut Spec) {
    let (bytes, original, encoded) = world.sized.as_ref().expect("a sized document");
    assert!(original.len() >= *bytes, "the document is {} bytes, under {bytes}", original.len());
    let original: serde_json::Value = serde_json::from_str(original).expect("the original is JSON");
    let encoded: serde_json::Value = serde_json::from_str(encoded).expect("the encoded text is JSON");
    assert!(same(&original, &encoded), "the document changed on its way through decode and encode");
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

// ---------------------------------------------------------------- declarations

/// The members of `declare <module>: { ... }`, each with whether its type is a function type.
fn declared_members(text: &str) -> Vec<(String, bool)> {
    // Generated declarations type the module as `export type <module> = { ... }`.
    let start = text.find(&format!("export type {MODULE} = {{")).expect("the module's type");
    let body = &text[start..];
    let body = &body[body.find('{').expect("a table type") + 1..body.rfind('}').expect("its end")];
    body.lines()
        .map(|line| line.split("--").next().unwrap().trim())
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (name, kind) = line.split_once(':').unwrap_or_else(|| panic!("not a member: {line}"));
            (name.trim().to_owned(), kind.trim().starts_with('(') && kind.contains("->"))
        })
        .collect()
}

#[given(regex = r"^the declarations in types/simd_json.d.luau$")]
fn declarations(world: &mut Spec) {
    // Shipped as written: the release archive carries this file unchanged.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("types/{MODULE}.d.luau"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    world.declared = declared_members(&text);
    assert!(!world.declared.is_empty(), "{} declares nothing", path.display());
}

#[when(regex = r#"^I list what require\("simd_json"\) exports$"#)]
fn exports(world: &mut Spec) {
    let script = format!(
        "local m = require(\"{MODULE}\")\nfor name, value in pairs(m) do print(name .. \"\\t\" .. type(value)) end\n"
    );
    let output = run(&script, true, true);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    world.exported = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect();
}

#[then(regex = r"^every export is declared, a function as a function$")]
fn exports_declared(world: &mut Spec) {
    let missing: Vec<String> = world
        .exported
        .iter()
        .filter_map(|(name, kind)| match world.declared.iter().find(|(d, _)| d == name) {
            None => Some(format!("{name} ({kind}) is not declared")),
            Some((_, is_fn)) if *is_fn != (kind == "function") => {
                Some(format!("{name} is a {kind} but declared as {}", if *is_fn { "a function" } else { "a value" }))
            }
            Some(_) => None,
        })
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[then(regex = r"^every declaration is exported$")]
fn declarations_exported(world: &mut Spec) {
    let stale: Vec<&String> =
        world.declared.iter().map(|(name, _)| name).filter(|name| !world.exported.iter().any(|(e, _)| e == *name)).collect();
    assert!(stale.is_empty(), "declared but not exported: {stale:?}");
}

// ---------------------------------------------------------------- performance (@kit)

/// The bench report the kit wrote before running the spec.
fn bench() -> &'static serde_json::Value {
    static REPORT: OnceLock<serde_json::Value> = OnceLock::new();
    REPORT.get_or_init(|| {
        let path = env_path("SPEC_BENCH_REPORT");
        let report = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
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
    // Fail at once, before any scenario, when not run by the kit.
    neoc();
    library();
    let kit = std::env::var_os("SPEC_BENCH_REPORT").is_some();
    futures::executor::block_on(
        Spec::cucumber()
            .fail_on_skipped()
            .filter_run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/features"), move |feature, _, scenario| {
                let tagged = |tags: &[String]| tags.iter().any(|t| t == "kit");
                kit || !(tagged(&feature.tags) || tagged(&scenario.tags))
            }),
    );
}
