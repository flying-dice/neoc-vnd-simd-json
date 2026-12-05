//! `require("simd_json")`: the simd-json crate as a native neoc module.
//!
//! `decode(text)` returns the document as plain Lua values; `encode(value)` returns JSON text.
//! JSON `null` is `simd_json.null`. A wrong argument raises; text that is not JSON, or a value JSON
//! cannot hold, returns `nil, message`.
//!
//! Both functions are plain Lua C functions. Decoding feeds the parser's events straight onto the
//! Lua stack, and encoding walks the table in place, so no value is copied into an intermediate
//! tree or held as an mlua reference: that conversion, not the JSON, was the cost of going through
//! mlua's serde bridge.

use std::ffi::c_int;

use mlua::ffi::{self, lua_State};
use mlua::prelude::*;

mod decode;
mod encode;

/// How deeply a document may nest, in both directions: serde_json's own limit, so every backend agrees.
const MAX_DEPTH: usize = 128;

/// The registry key under which neoc publishes the metatable that marks a table as an array.
const ARRAY_METATABLE: &std::ffi::CStr = c"neoc.array_metatable";

/// Pushes the array marker: the metatable neoc publishes, made and published here if this neoc has none.
/// Decoded arrays carry it, so an empty one is still written as `[]`.
unsafe fn push_array_metatable(state: *mut lua_State) {
    unsafe {
        if ffi::lua_getfield(state, ffi::LUA_REGISTRYINDEX, ARRAY_METATABLE.as_ptr()) != ffi::LUA_TTABLE {
            ffi::lua_pop(state, 1);
            ffi::lua_createtable(state, 0, 0);
            ffi::lua_pushvalue(state, -1);
            ffi::lua_setfield(state, ffi::LUA_REGISTRYINDEX, ARRAY_METATABLE.as_ptr());
        }
    }
}

/// How a call ends when it does not return values.
enum Failure {
    /// The caller passed the wrong thing: raise, as for any bad argument.
    Raise(String),
    /// The content cannot be converted: return `nil, message`.
    Return(String),
}

/// Runs a call body; turns a failure into an error or `nil, message` with nothing left on the stack
/// above `base` and no Rust value alive when `lua_error` unwinds.
unsafe fn finish(state: *mut lua_State, base: c_int, result: Result<c_int, Failure>) -> c_int {
    let (message, raise) = match result {
        Ok(results) => return results,
        Err(Failure::Raise(message)) => (message, true),
        Err(Failure::Return(message)) => (message, false),
    };
    unsafe {
        ffi::lua_settop(state, base);
        if !raise {
            ffi::lua_pushnil(state);
        }
        ffi::lua_pushlstring_(state, message.as_ptr().cast(), message.len());
        drop(message);
        if raise {
            ffi::lua_error(state);
        }
    }
    2
}

unsafe extern "C-unwind" fn decode(state: *mut lua_State) -> c_int {
    unsafe {
        let base = ffi::lua_gettop(state);
        let result = decode::decode(state);
        finish(state, base, result)
    }
}

unsafe extern "C-unwind" fn encode(state: *mut lua_State) -> c_int {
    unsafe {
        let base = ffi::lua_gettop(state);
        let result = encode::encode(state);
        finish(state, base, result)
    }
}

/// The module's table, as `require("simd_json")` returns it. Public for the unit benches.
#[cfg_attr(feature = "module", mlua::lua_module)]
pub fn simd_json(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    // SAFETY: both functions follow the Lua C function contract and raise only through lua_error.
    unsafe {
        exports.set("decode", lua.create_c_function(decode)?)?;
        exports.set("encode", lua.create_c_function(encode)?)?;
    }
    exports.set("null", LuaValue::NULL)?;
    Ok(exports)
}

#[cfg(feature = "module")]
neoc_module::abi!();
