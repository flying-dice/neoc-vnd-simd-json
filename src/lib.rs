//! `require("simd_json")`: the simd-json crate as a native neoc module.
//!
//! The API is an mlua-ir module, so its declarations are generated from these signatures. Inside,
//! decoding feeds the parser's events straight onto the Lua stack and encoding walks the table in place
//! (through `Lua::exec_raw`), so no value is copied into an intermediate tree or held as an mlua
//! reference: that per-value conversion, not the JSON, was the cost of mlua's serde bridge.

use mlua::ffi::{self, lua_State};
use mlua::prelude::*;
use mlua_ir::ir::Ty;
use mlua_ir::{IntoLuaRet, Registry, Shape};

mod decode;
mod encode;

/// How deeply a document may nest, in both directions: serde_json's own limit, so every backend agrees.
const MAX_DEPTH: usize = 128;

/// The registry key under which neoc publishes the metatable that marks a table as an array.
const ARRAY_METATABLE: &std::ffi::CStr = c"neoc.array_metatable";

/// Pushes the array marker: the metatable neoc publishes in its registry. Decoded arrays carry it, so an empty
/// one is still written as `[]`. The neoc of the pinned NeoC version always publishes it.
unsafe fn push_array_metatable(state: *mut lua_State) {
    unsafe { ffi::lua_getfield(state, ffi::LUA_REGISTRYINDEX, ARRAY_METATABLE.as_ptr()) };
}

/// The module's table, as `require("simd_json")` returns it. Public for the unit benches.
#[cfg_attr(feature = "module", mlua::lua_module)]
pub fn simd_json(lua: &Lua) -> LuaResult<LuaTable> {
    api::__mlua_ir_install(lua)
}

/// The module's schema, from which `types/simd_json.d.luau` is generated (`cargo run --no-default-features
/// --example declarations`). Not part of the shipped library.
#[cfg(not(feature = "module"))]
pub fn schema() -> mlua_ir::ir::Ir {
    mlua_ir::schema(env!("CARGO_PKG_VERSION"))
}

/// JSON null: the null light userdata.
pub struct Null;

impl Shape for Null {
    fn shape(_: &mut Registry) -> Ty {
        Ty::Unknown { reason: "JSON null: a light userdata equal only to itself".into() }
    }
}

impl IntoLuaRet for Null {
    fn into_lua_ret(self, _: &Lua, _: &'static str) -> LuaResult<LuaValue> {
        Ok(LuaValue::NULL)
    }
}

/// JSON for neoc, over the simd-json crate.
#[mlua_ir::module("simd_json")]
mod api {
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError};
    use serde::Serialize;

    use super::Null;

    mlua_ir::unknown_reason!(
        /// Why `decode`'s result has no declared shape.
        Json = "whatever JSON text was decoded: its shape is the text's, not this API's"
    );
    mlua_ir::unknown_reason!(
        /// Why `encode` takes any value.
        Data = "any plain data: tables, strings, numbers, booleans, nil and simd_json.null"
    );

    /// Why text is not JSON.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum DecodeError {
        /// The text breaks JSON's grammar, has text after the document, is not UTF-8, or nests deeper
        /// than 128 levels.
        #[error("{reason}")]
        Syntax {
            /// What the parser said.
            reason: String,
        },
    }

    /// Why a value cannot be written as JSON.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum EncodeError {
        /// The value holds something JSON has no form for: a function, thread, buffer, vector or
        /// userdata, NaN or infinity, a sparse array, a key that is not a string or number, text that
        /// is not UTF-8, or nesting past 128 levels (which includes a table that contains itself).
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    /// JSON null, as `decode` returns it and `encode` accepts it.
    #[allow(non_upper_case_globals)]
    pub const null: Null = Null;

    /// Parse JSON text into plain Luau values: objects become tables keyed by name, arrays become
    /// sequences (marked, so an empty one is written as `[]` again), and `null` is `simd_json.null`.
    ///
    /// ```luau
    /// local doc = simd_json.decode('{"name":"ada","tags":["a","b"],"port":null}') :: any
    /// assert(doc.name == "ada" and doc.tags[2] == "b" and doc.port == simd_json.null)
    /// local bad, err = simd_json.decode("{bad}")
    /// assert(bad == nil and err ~= nil and err.kind == "syntax")
    /// ```
    pub fn decode(lua: &Lua, text: Bytes) -> mlua::Result<Result<Live<Json>, DecodeError>> {
        Ok(crate::decode::decode(lua, text.0)?.map(Live::new).map_err(|reason| DecodeError::Syntax { reason }))
    }

    /// Write a value as compact JSON. A table whose keys are exactly 1 to n is an array, an empty table
    /// is `{}` unless it is an array `decode` returned, and any other table is an object whose number
    /// keys are written as text.
    ///
    /// ```luau
    /// assert(simd_json.encode({ "build", "release", 3 }) == '["build","release",3]')
    /// assert(simd_json.encode({ port = simd_json.null }) == '{"port":null}')
    /// local bad, err = simd_json.encode({ handler = print })
    /// assert(bad == nil and err ~= nil and err.kind == "unsupported")
    /// ```
    pub fn encode(lua: &Lua, value: Live<Data>) -> mlua::Result<Result<Bytes, EncodeError>> {
        Ok(crate::encode::encode(lua, value.value)?.map(Bytes).map_err(|reason| EncodeError::Unsupported { reason }))
    }
}

#[cfg(feature = "module")]
neoc_module::abi!();

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;

/// For unit tests: a Lua state with what neoc gives a module, the published array marker.
#[cfg(all(test, not(feature = "module")))]
mod testing {
    pub(crate) fn lua() -> mlua::Lua {
        let lua = mlua::Lua::new();
        lua.set_named_registry_value("neoc.array_metatable", lua.create_table().unwrap()).unwrap();
        lua
    }
}
