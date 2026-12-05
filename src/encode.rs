//! Lua values to JSON text, by walking the value where it lies on the Lua stack.

use std::ffi::c_int;

use mlua::ffi::{self, lua_State};
use serde::ser::{self, Error as _, Serialize, SerializeMap, SerializeSeq, Serializer};

use crate::MAX_DEPTH;

/// `encode(value)`: the JSON text, or why the value cannot be written as JSON. A failure of Lua itself
/// (out of memory) is the outer error, and raises.
pub(crate) fn encode(lua: &mlua::Lua, value: mlua::Value) -> mlua::Result<Result<Vec<u8>, String>> {
    let mut json = Err(String::new());
    // SAFETY: the value is the closure's first argument; the walk pops what it pushes, and the frame is
    // emptied before returning.
    let walked = unsafe {
        lua.exec_raw::<()>(value, |state| {
            json = write(&Slot { state, index: 1, depth: 0 });
            ffi::lua_settop(state, 0);
        })
    };
    walked.map(|()| json)
}

fn write(slot: &Slot) -> Result<Vec<u8>, String> {
    simd::to_vec(slot).map_err(|e| e.to_string())
}

/// The Lua value at an absolute stack index.
struct Slot {
    state: *mut lua_State,
    index: c_int,
    depth: usize,
}

/// The largest integer a Lua number holds exactly; integral numbers up to it are written without a fraction.
const EXACT: f64 = 9_007_199_254_740_992.0;

impl Slot {
    /// The value now on top of the stack, one level deeper.
    fn top(&self) -> Slot {
        // SAFETY: state is the running Lua state.
        Slot { state: self.state, index: unsafe { ffi::lua_gettop(self.state) }, depth: self.depth + 1 }
    }

    /// Whether the table carries the array marker, as decoded arrays do.
    unsafe fn marked_array(&self) -> bool {
        unsafe {
            if ffi::lua_getmetatable(self.state, self.index) == 0 {
                return false;
            }
            crate::push_array_metatable(self.state);
            let marked = ffi::lua_rawequal(self.state, -1, -2) != 0;
            ffi::lua_pop(self.state, 2);
            marked
        }
    }

    /// The length of a table whose keys are exactly 1..n, `Some(0)` for an empty table that carries the array
    /// marker, and `None` for any other empty table (written `{}`) or a table with any other key. Stops at the
    /// first key that is not a positive integer, so an object costs one key, not a walk of all of them.
    unsafe fn array_length(&self) -> Result<Option<usize>, String> {
        unsafe {
            let (mut count, mut max) = (0usize, 0f64);
            ffi::lua_pushnil(self.state);
            while ffi::lua_next(self.state, self.index) != 0 {
                let key = ffi::lua_tonumber(self.state, -2);
                if ffi::lua_type(self.state, -2) != ffi::LUA_TNUMBER || key < 1.0 || key.fract() != 0.0 {
                    ffi::lua_pop(self.state, 2); // the value and the key: the walk ends here
                    return Ok(None);
                }
                count += 1;
                max = max.max(key);
                ffi::lua_pop(self.state, 1);
            }
            match count {
                0 => Ok(self.marked_array().then_some(0)),
                n if max as usize == n => Ok(Some(n)),
                _ => Err("cannot encode a sparse array".into()),
            }
        }
    }
}

// SAFETY (all of Serialize): the slot is a live index of the running state, the stack is checked
// before each push, and every push is popped before returning on success. On failure the caller
// resets the stack.
impl Serialize for Slot {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = self.state;
        unsafe {
            match ffi::lua_type(state, self.index) {
                ffi::LUA_TNIL => serializer.serialize_unit(),
                ffi::LUA_TBOOLEAN => serializer.serialize_bool(ffi::lua_toboolean(state, self.index) != 0),
                ffi::LUA_TNUMBER => number(serializer, ffi::lua_tonumber(state, self.index)),
                ffi::LUA_TSTRING => serializer.serialize_str(text(state, self.index)?),
                ffi::LUA_TLIGHTUSERDATA if ffi::lua_touserdata(state, self.index).is_null() => {
                    serializer.serialize_unit()
                }
                ffi::LUA_TTABLE => self.table(serializer),
                kind => Err(S::Error::custom(format_args!(
                    "cannot encode a {}",
                    std::ffi::CStr::from_ptr(ffi::lua_typename(state, kind)).to_string_lossy()
                ))),
            }
        }
    }
}

impl Slot {
    unsafe fn table<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = self.state;
        if self.depth >= MAX_DEPTH {
            return Err(S::Error::custom(format_args!("value nests deeper than {MAX_DEPTH} levels (or contains itself)")));
        }
        unsafe {
            // Bounded nesting keeps the walk far inside Luau's stack, so growing it cannot fail.
            let grown = ffi::lua_checkstack(state, 3);
            debug_assert!(grown != 0, "{MAX_DEPTH} levels of 3 slots fit in Luau's stack");
            match self.array_length().map_err(S::Error::custom)? {
                Some(length) => {
                    let mut seq = serializer.serialize_seq(Some(length))?;
                    for i in 1..=length as c_int {
                        ffi::lua_rawgeti_(state, self.index, i);
                        let element = seq.serialize_element(&self.top());
                        ffi::lua_pop(state, 1);
                        element?;
                    }
                    seq.end()
                }
                None => {
                    let mut map = serializer.serialize_map(None)?;
                    ffi::lua_pushnil(state);
                    while ffi::lua_next(state, self.index) != 0 {
                        let value = self.top();
                        let key = value.index - 1;
                        let entry = match ffi::lua_type(state, key) {
                            ffi::LUA_TSTRING => map.serialize_entry(text(state, key)?, &value),
                            // A number key is written as text; never lua_tolstring it, which would break lua_next.
                            ffi::LUA_TNUMBER => map.serialize_entry(&number_key(ffi::lua_tonumber(state, key)), &value),
                            _ => Err(S::Error::custom("cannot encode a table key that is not a string or number")),
                        };
                        ffi::lua_pop(state, 1);
                        entry?;
                    }
                    map.end()
                }
            }
        }
    }
}

unsafe fn text<'a, E: ser::Error>(state: *mut lua_State, index: c_int) -> Result<&'a str, E> {
    let mut len = 0;
    // SAFETY: the string is on the stack until its slot is popped, after its use.
    let bytes = unsafe { std::slice::from_raw_parts(ffi::lua_tolstring(state, index, &mut len).cast::<u8>(), len) };
    std::str::from_utf8(bytes).map_err(|_| E::custom("cannot encode a string that is not UTF-8"))
}

fn number<S: Serializer>(serializer: S, n: f64) -> Result<S::Ok, S::Error> {
    if n.fract() == 0.0 && n.abs() <= EXACT {
        serializer.serialize_i64(n as i64)
    } else if n.is_finite() {
        serializer.serialize_f64(n)
    } else {
        Err(S::Error::custom("cannot encode NaN or infinity"))
    }
}

fn number_key(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() <= EXACT {
        itoa::Buffer::new().format(n as i64).to_owned()
    } else {
        n.to_string()
    }
}

#[cfg(all(test, not(feature = "module")))]
#[path = "encode_tests.rs"]
mod tests;
