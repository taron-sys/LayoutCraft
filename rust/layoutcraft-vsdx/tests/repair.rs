//! Open and Repair of a package: each repair is shown by a package made by our own writer and broken in one way; a healthy package is left
//! alone; what is repaired validates and opens. Nothing here reads a file of someone else.
use std::collections::BTreeMap;
use std::io::Write;

use layoutcraft_vsdx::repair::repair;
use layoutcraft_vsdx::validate::validate_bytes;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

fn blank() -> Vec<u8> {
    write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank drawing")
}

fn edited(bytes: &[u8], replace: &[(&str, &str)], remove: &[&str]) -> Vec<u8> {
    let package = Package::from_bytes(bytes).expect("package");
    let extras: BTreeMap<String, Vec<u8>> = replace.iter().map(|(name, text)| (name.to_string(), text.as_bytes().to_vec())).collect();
    let remove: Vec<String> = remove.iter().map(|s| s.to_string()).collect();
    write_package_edit(&package, extras, &remove).expect("rewrite")
}

fn rules(fixes: &[layoutcraft_vsdx::repair::Fix]) -> Vec<&'static str> {
    fixes.iter().map(|f| f.rule).collect()
}

#[test]
fn a_healthy_package_is_left_alone_and_repairing_twice_changes_nothing() {
    let result = repair(&blank(), Some("vsdx")).expect("repair");
    assert!(!result.changed(), "{:?}", result.fixed);
    assert!(!result.remaining.has_errors());
    let again = repair(&result.bytes, Some("vsdx")).expect("repair");
    assert!(!again.changed());
}

#[test]
fn missing_content_types_are_written_again_and_the_drawing_still_opens() {
    let broken = edited(&blank(), &[], &["[Content_Types].xml"]);
    assert!(validate_bytes(&broken).has_errors());
    let result = repair(&broken, Some("vsdx")).expect("repair");
    assert!(rules(&result.fixed).contains(&"repair-content-types-rebuilt"), "{:?}", result.fixed);
    assert!(!result.remaining.has_errors(), "{}", result.remaining.to_text());
    let package = Package::from_bytes(&result.bytes).expect("opens");
    assert_eq!(package.pages().expect("pages").len(), Package::from_bytes(&blank()).expect("opens").pages().expect("pages").len());
    let types = package.text("[Content_Types].xml").expect("types");
    assert!(types.contains("application/vnd.ms-visio.drawing.main+xml") && types.contains("application/vnd.ms-visio.page+xml"), "{types}");
}

#[test]
fn a_stencil_gets_the_type_of_a_stencil() {
    let stencil = layoutcraft_vsdx::builtin::builtin_stencil().expect("stencil");
    let broken = edited(&stencil, &[], &["[Content_Types].xml"]);
    for hint in [Some("vssx"), None] {
        let result = repair(&broken, hint).expect("repair");
        let types = Package::from_bytes(&result.bytes).expect("opens").text("[Content_Types].xml").expect("types").to_string();
        assert!(types.contains("application/vnd.ms-visio.stencil.main+xml"), "{hint:?}: {types}");
        assert!(!result.remaining.has_errors(), "{}", result.remaining.to_text());
    }
}

#[test]
fn the_relationship_that_names_the_main_part_is_put_back() {
    let none = edited(&blank(), &[], &["_rels/.rels"]);
    let result = repair(&none, None).expect("repair");
    assert!(rules(&result.fixed).contains(&"repair-main-relationship"));
    assert!(!result.remaining.has_errors(), "{}", result.remaining.to_text());

    // a package that has other relationships keeps them
    let empty = "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId7' Type='http://example.invalid/t' Target='https://example.invalid/' TargetMode='External'/></Relationships>";
    let result = repair(&edited(&blank(), &[("_rels/.rels", empty)], &[]), None).expect("repair");
    let text = Package::from_bytes(&result.bytes).expect("opens").text("_rels/.rels").expect("rels").to_string();
    assert!(text.contains("rId7") && text.contains("visio/document.xml"), "{text}");
}

#[test]
fn a_relationship_and_an_override_that_point_nowhere_are_taken_out() {
    let rels = "visio/_rels/document.xml.rels";
    let package = Package::from_bytes(&blank()).expect("package");
    let broken_rels = package.text(rels).expect("rels").replace("</Relationships>", "<Relationship Id='rIdGone' Type='http://example.invalid/t' Target='missing/nothing.xml'/></Relationships>");
    let types = package.text("[Content_Types].xml").expect("types").replace("</Types>", "<Override PartName='/visio/nothing.xml' ContentType='application/xml'/></Types>");
    let broken = edited(&blank(), &[(rels, &broken_rels), ("[Content_Types].xml", &types)], &[]);
    let before = validate_bytes(&broken);
    assert!(before.rules().contains(&"opc-relationship-dangling") && before.rules().contains(&"opc-override-without-part"));

    let result = repair(&broken, None).expect("repair");
    assert!(rules(&result.fixed).contains(&"repair-relationship-removed") && rules(&result.fixed).contains(&"repair-override-removed"), "{:?}", result.fixed);
    assert!(result.remaining.diagnostics.is_empty(), "{}", result.remaining.to_text());
    // the relationships that were fine are still there
    assert!(Package::from_bytes(&result.bytes).expect("opens").text(rels).expect("rels").contains("masters"));
}

#[test]
fn a_part_without_a_content_type_gets_one_by_its_name() {
    let none_declared = "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'><Default Extension='rels' ContentType='application/vnd.openxmlformats-package.relationships+xml'/></Types>";
    let result = repair(&edited(&blank(), &[("[Content_Types].xml", none_declared)], &[]), Some("vsdx")).expect("repair");
    assert!(rules(&result.fixed).contains(&"repair-content-type-added"));
    assert!(!result.remaining.has_errors(), "{}", result.remaining.to_text());
}

/// Every part of the package stored without compression, so that one byte can be changed without breaking the structure.
fn stored(bytes: &[u8]) -> Vec<u8> {
    let package = Package::from_bytes(bytes).expect("package");
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for name in package.names() {
        writer.start_file(name, options).expect("entry");
        writer.write_all(package.entry(name).expect("data")).expect("data");
    }
    writer.finish().expect("zip").into_inner()
}

#[test]
fn an_entry_with_a_wrong_checksum_is_kept_and_said_so() {
    let mut damaged = stored(&blank());
    // a letter of the application name in docProps/app.xml
    let at = damaged.windows(11).position(|w| w == b"LayoutCraft").expect("the application name is stored as it is");
    damaged[at] = b'M';
    assert!(Package::from_bytes(&damaged).is_err(), "the strict reader refuses a wrong checksum");
    let result = repair(&damaged, Some("vsdx")).expect("repair");
    assert!(rules(&result.fixed).contains(&"zip-recovered") && rules(&result.fixed).contains(&"zip-crc-mismatch"), "{:?}", result.fixed);
    assert!(result.dropped.is_empty());
    assert!(!result.remaining.has_errors(), "{}", result.remaining.to_text());
    assert!(Package::from_bytes(&result.bytes).is_ok());
}

#[test]
fn a_file_without_a_readable_directory_cannot_be_repaired_and_says_so() {
    assert!(repair(b"not a zip at all", None).is_err());
    assert!(repair(&[], None).is_err());
    let whole = blank();
    let message = repair(&whole[..whole.len() / 2], None).expect_err("a cut file has no directory").to_string();
    assert!(message.contains("nothing can be recovered"), "{message}");
}