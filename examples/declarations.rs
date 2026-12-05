//! Prints the declarations generated from the module schema: `cargo run --example declarations > types/simd_json.d.luau`.
fn main() {
    print!("{}", mlua_ir_gen::luau::file(&simd_json::schema()));
}
