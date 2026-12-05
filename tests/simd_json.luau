-- The simd_json module as a script sees it. Run with the built library on LUA_CPATH:
--   neoc run --no-prompt --allow simd_json 'tests/*.luau'
local simd_json = require("simd_json")

-- decode gives plain Lua values; null is simd_json.null.
local doc = assert(simd_json.decode('{"name":"ada","age":36,"pi":3.25,"ok":true,"tags":["a","b"],"none":null,"nested":{"x":[1,[2,3]]}}'))
assert(doc.name == "ada" and doc.age == 36 and doc.pi == 3.25 and doc.ok == true)
assert(#doc.tags == 2 and doc.tags[1] == "a" and doc.tags[2] == "b")
assert(doc.none == simd_json.null)
assert(doc.nested.x[2][2] == 3)
assert(simd_json.decode("42") == 42 and simd_json.decode('"\\u00e9\\n"') == "é\n" and simd_json.decode("null") == simd_json.null)

-- encode writes arrays for dense 1..n tables and objects otherwise; an empty table is {}.
assert(simd_json.encode({ 1, 2, "three", true }) == '[1,2,"three",true]')
assert(simd_json.encode({ a = 1 }) == '{"a":1}')
assert(simd_json.encode({}) == "{}")
assert(simd_json.encode({ x = simd_json.null }) == '{"x":null}')
assert(simd_json.encode(1.5) == "1.5" and simd_json.encode(-3) == "-3" and simd_json.encode("q\"\n") == '"q\\"\\n"')
assert(simd_json.encode({ [1] = "a", [2] = "b", k = "v" }):find('"k":"v"'), "mixed keys make an object")
assert(simd_json.encode({ [10] = "x" }) == nil, "a sparse array is refused")

-- round trip
local again = assert(simd_json.decode(assert(simd_json.encode(doc))))
assert(again.nested.x[2][1] == 2 and again.tags[2] == "b" and again.none == simd_json.null)

-- content errors return nil, message
local value, err = simd_json.decode("{bad}")
assert(value == nil and type(err) == "string", "invalid JSON returns nil, err")
value, err = simd_json.decode('{"a":1} trailing')
assert(value == nil and err, "trailing text is refused")
value, err = simd_json.encode({ f = function() end })
assert(value == nil and err:find("function"), err)
value, err = simd_json.encode(0 / 0)
assert(value == nil and err:find("NaN"), err)
local loop = {}
loop.self = loop
value, err = simd_json.encode(loop)
assert(value == nil and err:find("nests"), err)
local deep = string.rep("[", 200) .. string.rep("]", 200)
value, err = simd_json.decode(deep)
assert(value == nil and err, "too deep")

-- a wrong argument raises
assert(not pcall(simd_json.decode, 42), "decode needs a string")
assert(not pcall(simd_json.encode), "encode needs a value")

print("simd_json tests passed")
