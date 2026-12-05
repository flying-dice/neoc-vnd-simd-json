//! Unit tests of decode.rs, run with Luau embedded (`cargo test --lib --no-default-features`). Kept
//! out of decode.rs so that coverage measures the module, not its tests.

use mlua::prelude::*;

use super::*;

fn decoder() -> (Lua, LuaFunction) {
    let lua = Lua::new();
    let decode = crate::simd_json(&lua).unwrap().get("decode").unwrap();
    (lua, decode)
}

/// Runs `f` on the raw state of a fresh Lua, leaving nothing behind.
fn with_state(f: impl FnOnce(*mut lua_State)) {
    let lua = Lua::new();
    // SAFETY: f only pushes plain values and the stack is emptied before returning.
    unsafe {
        lua.exec_raw::<()>((), |state| {
            f(state);
            ffi::lua_settop(state, 0);
        })
    }
    .unwrap();
}

fn is_null(value: &LuaValue) -> bool {
    matches!(value, LuaValue::LightUserData(ud) if ud.0.is_null())
}

#[test]
fn decodes_every_kind_of_value() {
    let (_lua, decode) = decoder();
    let doc: LuaTable = decode
        .call(r#"{"s":"x","t":true,"n":-3,"u":18446744073709551615,"f":2.5,"z":null,"a":[1,[]],"o":{}}"#)
        .unwrap();
    assert_eq!(doc.get::<String>("s").unwrap(), "x");
    assert!(doc.get::<bool>("t").unwrap());
    assert_eq!(doc.get::<f64>("n").unwrap(), -3.0);
    assert_eq!(doc.get::<f64>("u").unwrap(), u64::MAX as f64);
    assert_eq!(doc.get::<f64>("f").unwrap(), 2.5);
    assert!(is_null(&doc.get::<LuaValue>("z").unwrap()));
    let array: LuaTable = doc.get("a").unwrap();
    assert_eq!(array.raw_len(), 2);
    assert!(array.metatable().is_some(), "arrays carry the array marker");
    assert!(doc.get::<LuaTable>("o").unwrap().metatable().is_none(), "objects do not");
}

#[test]
fn every_array_shares_one_marker_published_in_the_registry() {
    let (lua, decode) = decoder();
    let first: LuaTable = decode.call("[]").unwrap();
    let second: LuaTable = decode.call("[1]").unwrap();
    let published: LuaTable = lua.named_registry_value("neoc.array_metatable").unwrap();
    assert_eq!(first.metatable().unwrap(), published);
    assert_eq!(second.metatable().unwrap(), published);
}

#[test]
fn returns_nil_and_why_for_text_that_is_not_json() {
    let (_lua, decode) = decoder();
    for text in ["{bad}", "{\"a\":1} trailing", "", "[\u{ff}]"] {
        let (value, err): (LuaValue, Option<LuaTable>) = decode.call(text).unwrap();
        assert!(value.is_nil(), "{text:?}");
        assert_eq!(err.unwrap().get::<String>("kind").unwrap(), "syntax", "{text:?}");
    }
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let (value, err): (LuaValue, Option<LuaTable>) = decode.call(deep).unwrap();
    assert!(value.is_nil() && err.unwrap().get::<String>("message").unwrap().contains("nests"));
}

#[test]
fn raises_for_an_argument_that_is_not_text() {
    let (_lua, decode) = decoder();
    let err = decode.call::<LuaValue>(42).unwrap_err().to_string();
    assert!(err.contains("expected a string"), "{err}");
}

#[test]
fn refuses_to_nest_past_the_limit_or_the_stack() {
    with_state(|state| unsafe {
        let err = Push { state, depth: MAX_DEPTH, marker: 0 }.nested().err().unwrap();
        assert!(err.contains("nests"));
        while ffi::lua_checkstack(state, 1) != 0 {
            ffi::lua_pushnil(state);
        }
        let err = Push { state, depth: 0, marker: 0 }.nested().err().unwrap();
        assert!(err.contains("stack"));
    });
}

#[test]
fn a_missing_value_is_null_and_both_visitors_say_what_they_expect() {
    with_state(|state| unsafe {
        Push { state, depth: 0, marker: 0 }.visit_none::<de::value::Error>().unwrap();
        assert!(ffi::lua_type(state, -1) == ffi::LUA_TLIGHTUSERDATA && ffi::lua_touserdata(state, -1).is_null());
        let push = Push { state, depth: 0, marker: 0 };
        assert_eq!((&push as &dyn de::Expected).to_string(), "a JSON value");
        assert_eq!((&Key(push) as &dyn de::Expected).to_string(), "an object key");
    });
}
