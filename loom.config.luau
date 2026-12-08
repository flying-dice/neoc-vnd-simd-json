-- simd_json as a native package (NeoC decision 040, design 009). An installer reads `package`; NeoC reads `native`.
-- The package an app installs is this manifest with native.abi and each per-target release archive's URL and sha256
-- filled in, plus types/simd_json.d.luau: what NeoC's release workflow is to publish (NeoC story 035; not yet built).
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
