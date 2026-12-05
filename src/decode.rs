//! JSON text to Lua values, pushed straight onto the Lua stack as the parser reports them.

use std::ffi::c_int;
use std::fmt;

use mlua::ffi::{self, lua_State};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};

use crate::{Failure, MAX_DEPTH};

/// `decode(text)`: one value on success.
pub(crate) unsafe fn decode(state: *mut lua_State) -> Result<c_int, Failure> {
    unsafe {
        if ffi::lua_type(state, 1) != ffi::LUA_TSTRING {
            return Err(Failure::Raise("bad argument #1 to 'decode' (string expected)".into()));
        }
        let mut len = 0;
        let text = ffi::lua_tolstring(state, 1, &mut len);
        // SAFETY: the string stays on the stack (argument 1) for the whole call.
        let bytes = std::slice::from_raw_parts(text.cast::<u8>(), len);
        parse(state, bytes).map_err(Failure::Return)?;
        Ok(1)
    }
}

unsafe fn parse(state: *mut lua_State, bytes: &[u8]) -> Result<(), String> {
    // simd-json parses in place, so it needs its own copy.
    let mut owned = bytes.to_vec();
    let mut de = simd::Deserializer::from_slice(&mut owned).map_err(|e| e.to_string())?;
    // SAFETY: a C function starts with room for the marker; the decoded value goes on top of it.
    let marker = unsafe {
        crate::push_array_metatable(state);
        ffi::lua_gettop(state)
    };
    Push { state, depth: 0, marker }.deserialize(&mut de).map_err(|e| e.to_string())
}

/// Deserializes one JSON value by pushing it onto the Lua stack.
#[derive(Clone, Copy)]
struct Push {
    state: *mut lua_State,
    depth: usize,
    /// Where the array marker sits on the stack.
    marker: c_int,
}

impl Push {
    /// The seed for a member of this container, with room for it and its key on the stack. Not generic over
    /// the parser's error type, so every caller shares one copy.
    fn nested(self) -> Result<Push, String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!("document nests deeper than {MAX_DEPTH} levels"));
        }
        // SAFETY: state is the running Lua state.
        if unsafe { ffi::lua_checkstack(self.state, 3) } == 0 {
            return Err("out of Lua stack space".into());
        }
        Ok(Push { depth: self.depth + 1, ..self })
    }

    fn push_str(self, text: &str) {
        // SAFETY: lua_pushlstring_ copies the bytes.
        unsafe { ffi::lua_pushlstring_(self.state, text.as_ptr().cast(), text.len()) }
    }
}

impl<'de> DeserializeSeed<'de> for Push {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

// SAFETY (all methods): the state is the running Lua state, and `nested` reserved the slots used.
impl<'de> Visitor<'de> for Push {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<(), E> {
        unsafe { ffi::lua_pushboolean(self.state, v as c_int) };
        Ok(())
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<(), E> {
        unsafe { ffi::lua_pushnumber(self.state, v as f64) };
        Ok(())
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<(), E> {
        unsafe { ffi::lua_pushnumber(self.state, v as f64) };
        Ok(())
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<(), E> {
        unsafe { ffi::lua_pushnumber(self.state, v) };
        Ok(())
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.push_str(v);
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        // JSON null is simd_json.null: the null light userdata.
        unsafe { ffi::lua_pushlightuserdata(self.state, std::ptr::null_mut()) };
        Ok(())
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.visit_unit()
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let member = self.nested().map_err(de::Error::custom)?;
        let hint = seq.size_hint().unwrap_or(0).min(1 << 16) as c_int;
        unsafe {
            ffi::lua_createtable(self.state, hint, 0);
            ffi::lua_pushvalue(self.state, self.marker);
            ffi::lua_setmetatable(self.state, -2);
        }
        let mut index: c_int = 0;
        while seq.next_element_seed(member)?.is_some() {
            index += 1;
            unsafe { ffi::lua_rawseti_(self.state, -2, index) };
        }
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let member = self.nested().map_err(de::Error::custom)?;
        let hint = map.size_hint().unwrap_or(0).min(1 << 16) as c_int;
        unsafe { ffi::lua_createtable(self.state, 0, hint) };
        while map.next_key_seed(Key(self))?.is_some() {
            map.next_value_seed(member)?;
            unsafe { ffi::lua_rawset(self.state, -3) };
        }
        Ok(())
    }
}

/// An object key, pushed as a Lua string.
struct Key(Push);

impl<'de> DeserializeSeed<'de> for Key {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl<'de> Visitor<'de> for Key {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an object key")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.0.push_str(v);
        Ok(())
    }
}

#[cfg(all(test, not(feature = "module")))]
#[path = "decode_tests.rs"]
mod tests;
