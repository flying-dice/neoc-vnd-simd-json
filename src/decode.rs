//! JSON text to Lua values: simd-json parses the text into a tape of nodes, and the walk pushes each node
//! straight onto the Lua stack, with no tree in between.

use std::ffi::c_int;

use neoc_module::MAX_DEPTH;
use neoc_module::mlua::{
    self,
    ffi::{self, lua_State},
};
use simd::{Node, StaticNode};

/// `decode(text)`: the document built on the Lua stack, or why the text is not JSON. `bytes` is the
/// call's own copy of the text, which simd-json parses in place. A failure of Lua itself (out of memory)
/// is the outer error, and raises.
pub(crate) fn decode(
    lua: &mlua::Lua,
    mut bytes: Vec<u8>,
) -> mlua::Result<Result<mlua::Value, String>> {
    let mut failure = None;
    // SAFETY: the closure pushes plain values on its own frame and leaves exactly the document, or
    // nothing when the text is not JSON.
    let built = unsafe {
        lua.exec_raw::<mlua::Value>((), |state| {
            let base = ffi::lua_gettop(state);
            match parse(state, &mut bytes) {
                Ok(()) => ffi::lua_remove(state, -2), // the array marker, below the document
                Err(reason) => {
                    ffi::lua_settop(state, base);
                    failure = Some(reason);
                }
            }
        })
    };
    built.map(|document| failure.map_or(Ok(document), Err))
}

unsafe fn parse(state: *mut lua_State, bytes: &mut [u8]) -> Result<(), String> {
    let tape = simd::to_tape(bytes).map_err(|e| e.to_string())?;
    // SAFETY: the closure's frame has room for the marker; the document goes on top of it.
    unsafe {
        neoc_module::push_array_metatable(state);
        let mut walk = Walk {
            state,
            nodes: tape.0.iter(),
            marker: ffi::lua_gettop(state),
        };
        walk.push(0)
    }
}

/// A walk over the tape, in order: each container's members follow it, an object's as key and value.
struct Walk<'t, 'input> {
    state: *mut lua_State,
    nodes: std::slice::Iter<'t, Node<'input>>,
    /// Where the array marker sits on the stack.
    marker: c_int,
}

impl Walk<'_, '_> {
    /// Pushes the next node and everything it contains; `depth` is how many containers hold it.
    unsafe fn push(&mut self, depth: usize) -> Result<(), String> {
        // A well-formed tape has a node for every member its containers count.
        let node = self
            .nodes
            .next()
            .copied()
            .unwrap_or(Node::Static(StaticNode::Null));
        let state = self.state;
        unsafe {
            match node {
                Node::String(text) => {
                    ffi::lua_pushlstring_(state, text.as_ptr().cast(), text.len())
                }
                Node::Static(StaticNode::Null) => {
                    ffi::lua_pushlightuserdata(state, std::ptr::null_mut())
                }
                Node::Static(StaticNode::Bool(flag)) => {
                    ffi::lua_pushboolean(state, c_int::from(flag))
                }
                Node::Static(StaticNode::I64(n)) => ffi::lua_pushnumber(state, n as f64),
                Node::Static(StaticNode::U64(n)) => ffi::lua_pushnumber(state, n as f64),
                Node::Static(StaticNode::F64(n)) => ffi::lua_pushnumber(state, n),
                Node::Array { len, .. } => {
                    self.room(depth)?;
                    ffi::lua_createtable(state, c_int::try_from(len).unwrap_or(0), 0);
                    ffi::lua_pushvalue(state, self.marker);
                    ffi::lua_setmetatable(state, -2);
                    for index in 1..=len {
                        self.push(depth + 1)?;
                        ffi::lua_rawseti_(state, -2, index as c_int);
                    }
                }
                Node::Object { len, .. } => {
                    self.room(depth)?;
                    ffi::lua_createtable(state, 0, c_int::try_from(len).unwrap_or(0));
                    for _ in 0..len {
                        self.push(depth + 1)?; // the key, a string node
                        self.push(depth + 1)?;
                        ffi::lua_rawset(state, -3);
                    }
                }
            }
        }
        Ok(())
    }

    /// Refuses a container nested past the limit, and makes room for it, a member and a key. Bounded
    /// nesting keeps the walk far inside Luau's stack, so growing it cannot fail.
    unsafe fn room(&self, depth: usize) -> Result<(), String> {
        if depth >= MAX_DEPTH {
            return Err(format!("document nests deeper than {MAX_DEPTH} levels"));
        }
        // SAFETY: state is the running Lua state. MAX_DEPTH levels of 3 slots fit in Luau's stack.
        let grown = unsafe { ffi::lua_checkstack(self.state, 3) };
        debug_assert!(grown != 0, "the stack did not grow");
        Ok(())
    }
}

#[cfg(all(test, not(feature = "module")))]
#[path = "decode_tests.rs"]
mod tests;
