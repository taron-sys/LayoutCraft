// Icon, version information and manifest of layoutcraft-mcp.exe (see ../resources/win_resource.rs), and `cfg(private_fixtures)` when the
// private test corpus is present (docs/38-private-fixtures.md).
include!("../resources/win_resource.rs");

fn main() {
    embed("LayoutCraft", "LayoutCraft MCP server (stdio)", "layoutcraft-mcp");
    println!("cargo:rustc-check-cfg=cfg(private_fixtures)");
    // Only the corpus itself: watching the folder above would include rust/target, and every build would count as a change.
    // While the corpus is absent the script runs on every build, so that adding it is noticed.
    println!("cargo:rerun-if-changed=../../test/corpus");
    if std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../test/corpus").is_dir() {
        println!("cargo:rustc-cfg=private_fixtures");
    }
}
