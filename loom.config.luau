-- simd_json as a native package (NeoC decision 040, design 009). An installer reads `package`; NeoC reads `native`.
-- A release publishes the package an app installs, neoc-simd_json-<version>.package.zip, written by NeoC's
-- native-module-release workflow from the per-target archives: this manifest with native.abi and each archive's URL and
-- sha256 filled in, and types/simd_json.d.luau. Keep `version` equal to Cargo.toml's.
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
