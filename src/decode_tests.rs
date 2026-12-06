//! Unit tests of decode.rs, run with Luau embedded (`cargo test --lib --no-default-features`). Kept
//! out of decode.rs so that coverage measures the module, not its tests.

use neoc_module::mlua::prelude::*;

fn decoder() -> (Lua, LuaFunction) {
    let lua = neoc_module::testing::lua();
    let decode = crate::simd_json(&lua).unwrap().get("decode").unwrap();
    (lua, decode)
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
    assert!(
        doc.get::<LuaTable>("o").unwrap().metatable().is_none(),
        "objects do not"
    );
}

#[test]
fn every_array_shares_one_marker_published_in_the_registry() {
    let (lua, decode) = decoder();
    let first: LuaTable = decode.call("[]").unwrap();
    let second: LuaTable = decode.call("[1]").unwrap();
    let published: LuaTable = lua
        .named_registry_value(neoc_module::ARRAY_METATABLE)
        .unwrap();
    assert_eq!(first.metatable().unwrap(), published);
    assert_eq!(second.metatable().unwrap(), published);
}

#[test]
fn returns_nil_and_why_for_text_that_is_not_json() {
    let (_lua, decode) = decoder();
    for text in ["{bad}", "{\"a\":1} trailing", "", "[\u{ff}]"] {
        let (value, err): (LuaValue, Option<LuaTable>) = decode.call(text).unwrap();
        assert!(value.is_nil(), "{text:?}");
        assert_eq!(
            err.unwrap().get::<String>("kind").unwrap(),
            "syntax",
            "{text:?}"
        );
    }
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let (value, err): (LuaValue, Option<LuaTable>) = decode.call(deep).unwrap();
    assert!(
        value.is_nil()
            && err
                .unwrap()
                .get::<String>("message")
                .unwrap()
                .contains("nests")
    );
}

#[test]
fn raises_for_an_argument_that_is_not_text() {
    let (_lua, decode) = decoder();
    let err = decode.call::<LuaValue>(42).unwrap_err().to_string();
    assert!(err.contains("expected a string"), "{err}");
}
