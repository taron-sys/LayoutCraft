//! A binary `.vsd` keeps the switch that hides a shape's text (docs/47).
#![cfg(private_fixtures)]
use std::io::{Cursor, Read};

/// The stencil master of this drawing hides its caption (`HideText`); Visio shows the page without it.
#[test]
fn a_binary_vsd_keeps_the_switch_that_hides_a_caption() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/visioStencils/Documents/IT Vendors/SuperMicro PWS 1K62 BR v2013.vsd");
    let converted = layoutcraft_vsdx::legacy::convert(&std::fs::read(path).unwrap()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(converted.vsdx)).unwrap();
    let mut master = String::new();
    archive.by_name("visio/masters/master1.xml").unwrap().read_to_string(&mut master).unwrap();
    let hidden = master.split("<Cell ").any(|cell| cell.starts_with("N=\"HideText\" V=\"1\"") || cell.starts_with("N='HideText' V='1'"));
    assert!(hidden, "the caption of the master stays hidden");
}
