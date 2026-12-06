-- simd_json's operations for the kit's bench: this module under neoc, the cjson OpenResty ships under LuaJIT. Both
-- have decode(text) and encode(value), so the same calls run on both sides, over the documents in workloads.lua.
local harness = require("harness")
local workloads = require("workloads")
local json
if jit then
    json = require("cjson")
else
    json = require("simd_json")
end

local operations = {}
for _, size in ipairs({ "small", "large" }) do
    local text = workloads.document(workloads.sizes[size])
    local document = assert(json.decode(text))
    table.insert(operations, { name = "decode_" .. size, fn = json.decode, input = text })
    table.insert(operations, { name = "encode_" .. size, fn = json.encode, input = document, check = json.decode })
end
harness.run(operations)
