-- simd_json's part of the benchmark: this module under neoc, the cjson OpenResty ships under
-- LuaJIT. Both have decode(text) and encode(value), so the same calls run on both sides.
local harness = require("harness")
local json
if jit then
    json = require("cjson")
else
    json = require("simd_json")
end

-- The 96-job build queue.
local jobs = {}
for i = 1, 96 do
    jobs[i] = string.format('{"id":%d,"name":"job-%d","enabled":true,"tags":["build","release"]}', i, i)
end
local queue = '{"jobs":[' .. table.concat(jobs, ",") .. "]}"

-- An API page: 500 records with nested objects, fractions, escapes, non-ASCII text and nulls.
local records = {}
for i = 1, 500 do
    records[i] = string.format(
        '{"id":%d,"user":{"login":"user%d","name":"Zoë \\"%d\\" Ångström","admin":%s,"score":%s},'
            .. '"text":"line one\\nline two\\t✓ %d","tags":["a","b","c"],"geo":null,"ratio":%s}',
        i, i, i, i % 7 == 0 and "true" or "false", i * 0.25, i, (i % 9) / 8
    )
end
local page = '{"page":1,"total":500,"records":[' .. table.concat(records, ",") .. "]}"

local queue_doc, page_doc = assert(json.decode(queue)), assert(json.decode(page))
harness.run({
    { name = "decode_queue", fn = json.decode, input = queue },
    { name = "encode_queue", fn = json.encode, input = queue_doc, check = json.decode },
    { name = "decode_page", fn = json.decode, input = page },
    { name = "encode_page", fn = json.encode, input = page_doc, check = json.decode },
})
