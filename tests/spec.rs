//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! JSON is compared here with serde_json, independently of the module; Luau values are compared in Luau.

use cucumber::{then, when};
use neoc_module_spec::{Spec, luau_text, run_script};

/// Named inputs a table cell cannot spell, beyond the ones every module has (`neoc_module_spec::fixture`).
fn fixture(name: &str) -> Option<String> {
    match name {
        "a document nested 200 levels deep" => Some(r#"string.rep("[", 200) .. string.rep("]", 200)"#.into()),
        "text that is not UTF-8" => Some(r#""[\255]""#.into()),
        _ => neoc_module_spec::fixture(name),
    }
}

// ---------------------------------------------------------------- encode and decode

#[when(regex = r"^I encode (.+)$")]
fn encode(world: &mut Spec, value: String) {
    world.call = Some(format!("simd_json.encode({})", fixture(&value).unwrap_or(value)));
}

#[when(regex = r"^I decode (.+)$")]
fn decode(world: &mut Spec, text: String) {
    world.call = Some(format!("simd_json.decode({})", fixture(&text).unwrap_or_else(|| luau_text(&text))));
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

#[then(regex = r"^I get the JSON (.+)$")]
fn exact_json(world: &mut Spec, json: String) {
    assert_eq!(world.value_text(), json);
}

#[then(regex = r"^I get JSON equivalent to (.+)$")]
fn equivalent_json(world: &mut Spec, json: String) {
    let got = world.value_text();
    let got_value: serde_json::Value = serde_json::from_str(&got).unwrap_or_else(|e| panic!("{got} is not JSON: {e}"));
    let want: serde_json::Value = serde_json::from_str(&json).expect("the expected JSON parses");
    assert_eq!(got_value, want, "got {got}");
}

// ---------------------------------------------------------------- documents of every size

/// A sized document: the bytes asked for, the text, and the text after decoding and encoding it again.
#[derive(Default)]
struct Sized(usize, String, String);

/// A record holding every kind of JSON value; the document repeats it until it is big enough.
const RECORD: &str = r#"'{"id":%d,"name":"item-%d","text":"Zo\\u00eb \\"quoted\\" \\\\ \u{2713}\\nline two","negative":-%d,"fraction":%d.25,"exponent":1.5e3,"yes":true,"no":false,"none":null,"list":[1,"two",3.5,false,null],"empty_list":[],"empty_object":{},"nested":{"deep":{"deeper":[{"key":"value"}]}}}'"#;

#[when(regex = r"^a document of at least (\d+) (KB|MB) holding every kind of JSON value is decoded and encoded again$")]
fn sized_document(world: &mut Spec, amount: usize, unit: String) {
    let bytes = amount * if unit == "MB" { 1 << 20 } else { 1 << 10 };
    let script = format!(
        "local simd_json = require(\"simd_json\")\n\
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
    let output = run_script(&script);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    let line = |prefix: &str| {
        stdout.lines().find_map(|l| l.strip_prefix(prefix)).unwrap_or_else(|| panic!("no {prefix} line")).to_owned()
    };
    *world.state() = Sized(bytes, line("original\t"), line("encoded\t"));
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
    let Sized(bytes, original, encoded) = world.state::<Sized>();
    assert!(original.len() >= *bytes, "the document is {} bytes, under {bytes}", original.len());
    let original: serde_json::Value = serde_json::from_str(original).expect("the original is JSON");
    let encoded: serde_json::Value = serde_json::from_str(encoded).expect("the encoded text is JSON");
    assert!(same(&original, &encoded), "the document changed on its way through decode and encode");
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
