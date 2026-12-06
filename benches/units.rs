//! Unit benches: instructions per call of the module's own functions, counted by callgrind (gungraun).
//! Deterministic, so a change of 1% shows. The neoc module kit runs them with Luau embedded:
//!
//!     docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache neoc-module-kit units [--save-baseline=NAME | --baseline=NAME]
//!
//! Each bench builds its Lua state and input in a setup that is not counted, and returns the state so
//! that dropping it is not counted either. The workloads match bench/bench.lua.

use std::hint::black_box;

use gungraun::prelude::*;
use neoc_module::mlua::prelude::*;

/// The 96-job build queue.
fn queue() -> String {
    let jobs: Vec<String> = (1..=96)
        .map(|i| format!(r#"{{"id":{i},"name":"job-{i}","enabled":true,"tags":["build","release"]}}"#))
        .collect();
    format!(r#"{{"jobs":[{}]}}"#, jobs.join(","))
}

/// An API page: 500 records with nested objects, fractions, escapes, non-ASCII text and nulls.
fn page() -> String {
    let records: Vec<String> = (1..=500)
        .map(|i| {
            format!(
                r#"{{"id":{i},"user":{{"login":"user{i}","name":"Zoë \"{i}\" Ångström","admin":{},"score":{}}},"text":"line one\nline two\t✓ {i}","tags":["a","b","c"],"geo":null,"ratio":{}}}"#,
                i % 7 == 0,
                i as f64 * 0.25,
                (i % 9) as f64 / 8.0
            )
        })
        .collect();
    format!(r#"{{"page":1,"total":500,"records":[{}]}}"#, records.join(","))
}

/// A Lua state with the module loaded and one of its functions.
fn module(function: &str) -> (Lua, LuaFunction) {
    let lua = Lua::new();
    let exports = simd_json::simd_json(&lua).expect("module table");
    let function = exports.get(function).expect("function");
    (lua, function)
}

fn decoding(text: String) -> (Lua, LuaFunction, LuaString) {
    let (lua, decode) = module("decode");
    let text = lua.create_string(text).unwrap();
    (lua, decode, text)
}

fn encoding(text: String) -> (Lua, LuaFunction, LuaValue) {
    let (lua, encode) = module("encode");
    let decode: LuaFunction = simd_json::simd_json(&lua).unwrap().get("decode").unwrap();
    let document: LuaValue = decode.call(text).unwrap();
    (lua, encode, document)
}

// decode: JSON text to Lua values, through the module's C function.
#[library_benchmark]
#[bench::queue(args = (queue()), setup = decoding)]
#[bench::page(args = (page()), setup = decoding)]
fn decode((lua, decode, text): (Lua, LuaFunction, LuaString)) -> (Lua, LuaValue) {
    let value: LuaValue = black_box(&decode).call(black_box(text)).unwrap();
    (lua, value)
}

// encode: Lua values to JSON text, through the module's C function.
#[library_benchmark]
#[bench::queue(args = (queue()), setup = encoding)]
#[bench::page(args = (page()), setup = encoding)]
fn encode((lua, encode, document): (Lua, LuaFunction, LuaValue)) -> (Lua, LuaValue) {
    let json: LuaValue = black_box(&encode).call(black_box(document)).unwrap();
    (lua, json)
}

// simd-json alone, parsing without building anything: the floor decode can approach.
#[library_benchmark]
#[bench::queue(queue().into_bytes())]
#[bench::page(page().into_bytes())]
fn parse_only(mut bytes: Vec<u8>) -> Vec<u8> {
    let _: serde::de::IgnoredAny = simd::serde::from_slice(black_box(&mut bytes)).unwrap();
    bytes
}

library_benchmark_group!(name = units, benchmarks = [decode, encode, parse_only]);
main!(library_benchmark_groups = units);
