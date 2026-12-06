//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. `neoc_module::module!` adds the declarations and
//! doc-example tests.

use neoc_module::mlua::prelude::*;

struct Module {
    lua: Lua,
    decode: LuaFunction,
    encode: LuaFunction,
}

fn module() -> Module {
    let lua = neoc_module::testing::lua();
    let exports = crate::simd_json(&lua).unwrap();
    Module {
        decode: exports.get("decode").unwrap(),
        encode: exports.get("encode").unwrap(),
        lua,
    }
}

impl Module {
    /// The JSON for the value of a Luau expression, or the message of the error it returns.
    fn encode(&self, luau: &str) -> (Option<String>, Option<String>) {
        let value: LuaValue = self.lua.load(format!("return {luau}")).eval().unwrap();
        message(self.encode.call(value).unwrap())
    }

    fn json(&self, luau: &str) -> String {
        let (json, err) = self.encode(luau);
        json.unwrap_or_else(|| panic!("{luau}: {err:?}"))
    }

    fn refusal(&self, value: impl IntoLua) -> String {
        let (json, err) = message(self.encode.call(value).unwrap());
        assert!(json.is_none(), "{json:?}");
        err.unwrap()
    }
}

/// `encode`'s results with its error reduced to the error's message, after checking its kind.
fn message((json, err): (Option<String>, Option<LuaTable>)) -> (Option<String>, Option<String>) {
    let err = err.map(|err| {
        assert_eq!(err.get::<String>("kind").unwrap(), "unsupported");
        err.get::<String>("message").unwrap()
    });
    (json, err)
}

#[test]
fn encodes_every_kind_of_value() {
    let m = module();
    for (luau, json) in [
        ("nil", "null"),
        ("true", "true"),
        ("42", "42"),
        ("3.0", "3"),
        ("1.5", "1.5"),
        ("'a\"b'", r#""a\"b""#),
        ("{ 1, 'two', { 3 } }", r#"[1,"two",[3]]"#),
        ("{ a = { b = false } }", r#"{"a":{"b":false}}"#),
        ("{ [1.5] = 'x' }", r#"{"1.5":"x"}"#),
        ("{}", "{}"),
        ("setmetatable({}, {})", "{}"),
    ] {
        assert_eq!(m.json(luau), json, "{luau}");
    }
    let mixed = m.json("{ [1] = 'a', note = 'b' }");
    assert!(
        mixed.contains(r#""1":"a""#) && mixed.contains(r#""note":"b""#),
        "{mixed}"
    );
    assert_eq!(m.encode.call::<String>(LuaValue::NULL).unwrap(), "null");
}

#[test]
fn a_decoded_empty_array_is_written_as_an_array() {
    let m = module();
    let doc: LuaValue = m.decode.call(r#"{"ports":[]}"#).unwrap();
    assert_eq!(m.encode.call::<String>(doc).unwrap(), r#"{"ports":[]}"#);
}

#[test]
fn returns_nil_and_why_for_values_json_cannot_hold() {
    let m = module();
    for (luau, reason) in [
        ("function() end", "function"),
        ("0 / 0", "NaN"),
        ("math.huge", "infinity"),
        ("{ [1] = 'a', [3] = 'c' }", "sparse array"),
        ("{ [true] = 'yes' }", "key"),
        ("'\\255'", "UTF-8"),
        ("{ ['\\255'] = 1 }", "UTF-8"),
        ("coroutine.create(function() end)", "thread"),
        ("buffer.create(1)", "buffer"),
        ("vector.create(1, 2, 3)", "vector"),
        (
            "(function() local t = {} t.self = t return t end)()",
            "nests",
        ),
    ] {
        let (json, err) = m.encode(luau);
        assert!(json.is_none(), "{luau}: {json:?}");
        assert!(
            err.as_deref().unwrap_or_default().contains(reason),
            "{luau}: {err:?}"
        );
    }
    assert!(
        m.refusal(LuaLightUserData(std::ptr::dangling_mut()))
            .contains("userdata")
    );
    assert!(
        m.refusal(m.lua.create_any_userdata(0u8).unwrap())
            .contains("userdata")
    );
}

#[test]
fn nothing_is_nil_and_writes_null() {
    let m = module();
    assert_eq!(m.encode.call::<String>(()).unwrap(), "null");
}
