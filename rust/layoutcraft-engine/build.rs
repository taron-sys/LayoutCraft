//! Sets `cfg(private_fixtures)` when the private test corpus is present (docs/38-private-fixtures.md): tests that read
//! `test/` or `examples/` are compiled only then, so a public clone without those folders still builds and tests green.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(private_fixtures)");
    // Only the corpus itself: watching the folder above would include rust/target, and every build would count as a change.
    // While the corpus is absent the script runs on every build, so that adding it is noticed.
    println!("cargo:rerun-if-changed=../../test/corpus");
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus");
    if corpus.is_dir() {
        println!("cargo:rustc-cfg=private_fixtures");
    }
}
