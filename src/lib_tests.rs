//! Unit tests of the module's surface, run with Luau embedded (`cargo test --lib --no-default-features`).

use neoc_module::testing;

#[test]
fn the_declarations_are_the_ones_the_schema_generates() {
    testing::assert_declarations_current(&crate::schema(), "types/simd_json.d.luau");
}

#[test]
fn every_function_has_a_doc_example_and_every_example_runs() {
    testing::run_doc_examples(&crate::schema(), crate::simd_json);
}
