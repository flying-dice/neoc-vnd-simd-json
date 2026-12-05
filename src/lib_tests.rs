//! Unit tests of the module's surface, run with Luau embedded (`cargo test --lib --no-default-features`).

use super::*;

#[test]
fn the_declarations_are_the_ones_the_schema_generates() {
    assert_eq!(
        include_str!("../types/simd_json.d.luau"),
        mlua_ir_gen::luau::file(&schema()),
        "regenerate them: cargo run --no-default-features --example declarations > types/simd_json.d.luau"
    );
}

#[test]
fn every_function_has_a_doc_example_and_every_example_runs() {
    let schema = schema();
    let examples = mlua_ir_gen::examples(&schema);
    for function in &schema.modules[0].functions {
        let name = format!("simd_json.{}", function.name);
        assert!(examples.iter().any(|e| e.source == name), "{name} needs a ```luau example in its doc comment");
    }
    for example in &examples {
        let lua = crate::testing::lua();
        let module = simd_json(&lua).unwrap();
        let require = lua.create_function(move |_, _: String| Ok(module.clone())).unwrap();
        lua.globals().set("require", require).unwrap();
        lua.load(&example.code).exec().unwrap_or_else(|e| panic!("{}: {e}", example.source));
    }
}
