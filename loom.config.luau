-- simd_json as a native package (NeoC decision 041, design 009). Loom reads `package`; NeoC's build is to read `native`.
-- This file is the publisher's input: releasing is to fill in native.abi and each target's archive URL and sha256
-- (NeoC story 035; not built yet). Until then a user fetches the library by hand (README, "Get the library").
-- Keep `version` equal to Cargo.toml's.
return {
	package = {
		name = "simd_json",
		version = "0.1.0",
		dependencies = {},
	},
	native = {
		module = "simd_json",
		alias = "simd_json_native",
	},
}
