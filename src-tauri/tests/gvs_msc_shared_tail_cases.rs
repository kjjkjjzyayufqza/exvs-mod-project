//! Synthetic bytecode regressions for GVS shared conditional tails.

use app_lib::msc_toolchain::{compile_in_process, decompile_gvs_in_process, decompile_in_process};

fn round_trip(src: &str) -> (Vec<u8>, Vec<u8>, String) {
    let original = compile_in_process(src).unwrap();
    let source = decompile_gvs_in_process(&original).unwrap().c_source;
    let rebuilt = compile_in_process(&source).unwrap();
    (original, rebuilt, source)
}

#[test]
fn gvs_shared_tail_keeps_only_the_original_inner_else() {
    let (original, rebuilt, source) = round_trip(
        "int global0; int global1; void main() { \
         if (global0) { if (global1) {} else {} } }",
    );
    assert_eq!(source.matches("else").count(), 1, "{source}");
    assert_eq!(original, rebuilt);
}

#[test]
fn gvs_shared_tail_preserves_nonempty_inner_then_and_nested_depth() {
    let (original, rebuilt, source) = round_trip(
        "int global0; int global1; int global2; void main() { \
         if (global0) { if (global1) { if (global2) { global2++; } else {} } } }",
    );
    assert_eq!(source.matches("else").count(), 1, "{source}");
    assert_eq!(original, rebuilt);
}

#[test]
fn gvs_shared_tail_preserves_an_explicit_outer_empty_else() {
    for src in [
        "int global0; void main() { if (global0) {} else {} }",
        "int global0; int global1; void main() { \
         if (global0) { if (global1) {} else {} } else {} }",
        "int global0; int global1; void main() { \
         if (global0) { if (global1) {} else {} } else { global0++; } }",
    ] {
        let (original, rebuilt, _) = round_trip(src);
        assert_eq!(original, rebuilt, "{src}");
    }
}

#[test]
fn gvs_shared_tail_does_not_change_the_default_exvs2_decompiler() {
    let original = compile_in_process(
        "int global0; int global1; void main() { \
         if (global0) { if (global1) {} else {} } }",
    )
    .unwrap();
    let source = decompile_in_process(&original).unwrap().c_source;
    assert_eq!(source.matches("else").count(), 2, "{source}");
    let rebuilt = compile_in_process(&source).unwrap();
    let code_end = |bytes: &[u8]| u32::from_le_bytes(bytes[0x10..0x14].try_into().unwrap());
    assert_eq!(code_end(&rebuilt), code_end(&original) + 5);
}
