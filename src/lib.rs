//! `require("simd_json")`: the simd-json crate as a native neoc module.
//!
//! The API is an mlua-ir module, so its declarations are generated from these signatures. Decoding walks simd-json's
//! tape straight onto the Lua stack; encoding hands the table, walked where it lies, to simd-json's serializer through
//! neoc-module's serde bridge. No value is copied into an intermediate tree or held as an mlua reference.

use neoc_module::{mlua, mlua_ir};

mod decode;

/// JSON for neoc, over the simd-json crate.
#[mlua_ir::module("simd_json")]
mod api {
    use super::{mlua, mlua_ir};
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError};
    use neoc_module::serde::Options;
    use serde::Serialize;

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
        /// than 127 levels.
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
        /// is not UTF-8, or nesting past 127 levels (which includes a table that contains itself).
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    /// JSON null, as `decode` returns it and `encode` accepts it.
    #[allow(non_upper_case_globals)]
    pub const null: mlua_ir::Null = mlua_ir::Null;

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
        let json = neoc_module::serde::encode(lua, value.value, &Options::JSON, |v| simd::to_vec(v).map_err(|e| e.to_string()));
        Ok(json?.map(Bytes).map_err(|reason| EncodeError::Unsupported { reason }))
    }
}

neoc_module::module!(simd_json, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(all(test, not(feature = "module")))]
#[path = "encode_tests.rs"]
mod encode_tests;
