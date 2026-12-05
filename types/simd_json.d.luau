-- require("simd_json"): the simd-json crate as a native neoc module.
declare simd_json: {
    -- JSON null, as decode returns it and encode accepts it.
    null: any,
    -- Parse JSON text into plain Lua values, or nil and why the text is not JSON.
    decode: (text: string) -> (any, string?),
    -- Write a value as compact JSON, or nil and why it cannot be (a function, NaN, a sparse array,
    -- a table nested past 128 levels or containing itself). A table with keys 1..n is an array.
    encode: (value: any) -> (string?, string?),
}
return simd_json
