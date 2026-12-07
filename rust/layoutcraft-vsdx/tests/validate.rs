//! The package validator: each rule is shown by a package made by our own writer and then broken in one way; a healthy
//! package gives no error. Nothing here reads a file of someone else.
use std::collections::BTreeMap;

use layoutcraft_vsdx::validate::{validate_bytes, Severity};
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

fn blank() -> Vec<u8> {
    write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank drawing")
}

/// `bytes` with some parts replaced and some removed.
fn edited(bytes: &[u8], replace: &[(&str, &str)], remove: &[&str]) -> Vec<u8> {
    let package = Package::from_bytes(bytes).expect("package");
    let extras: BTreeMap<String, Vec<u8>> = replace.iter().map(|(name, text)| (name.to_string(), text.as_bytes().to_vec())).collect();
    let remove: Vec<String> = remove.iter().map(|s| s.to_string()).collect();
    write_package_edit(&package, extras, &remove).expect("rewrite")
}

fn page_part(bytes: &[u8]) -> String {
    let package = Package::from_bytes(bytes).expect("package");
    let name = package.names().find(|n| n.starts_with("visio/pages/page") && n.ends_with(".xml")).expect("a page part").to_string();
    name
}

#[test]
fn a_package_our_writer_made_has_no_error() {
    let report = validate_bytes(&blank());
    assert!(report.opens);
    assert!(!report.has_errors(), "{}", report.to_text());
}

#[test]
fn the_report_is_the_same_every_time() {
    let broken = edited(&blank(), &[("visio/document.xml", "<a>")], &["_rels/.rels"]);
    assert_eq!(validate_bytes(&broken), validate_bytes(&broken));
    let json = validate_bytes(&broken).to_json();
    assert_eq!(json["opens"], true);
    assert!(json["errors"].as_u64().unwrap_or(0) >= 2);
}

#[test]
fn a_file_that_is_not_a_zip_is_told_apart_from_a_damaged_one() {
    assert_eq!(validate_bytes(&[]).rules(), ["zip-empty"]);
    assert_eq!(validate_bytes(b"just some text, not a package").rules(), ["zip-not-zip"]);
    let whole = blank();
    let cut = &whole[..whole.len() / 2];
    let report = validate_bytes(cut);
    assert!(!report.opens);
    assert!(report.rules().contains(&"zip-unreadable"), "{}", report.to_text());
}

#[test]
fn missing_content_types_are_found() {
    let without = edited(&blank(), &[], &["[Content_Types].xml"]);
    assert!(validate_bytes(&without).rules().contains(&"opc-content-types-missing"));

    let page = page_part(&blank());
    let none_declared = edited(&blank(), &[("[Content_Types].xml", "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>")], &[]);
    let report = validate_bytes(&none_declared);
    assert!(report.diagnostics.iter().any(|d| d.rule == "opc-part-without-content-type" && d.part.as_deref() == Some(page.as_str())), "{}", report.to_text());
}

#[test]
fn a_relationship_to_a_part_that_is_not_there_is_found_and_located() {
    let rels = "visio/_rels/document.xml.rels";
    let package = Package::from_bytes(&blank()).expect("package");
    let original = package.text(rels).expect("document rels").to_string();
    let broken_rels = original.replace("</Relationships>", "<Relationship Id='rIdGone' Type='http://example.invalid/t' Target='missing/nothing.xml'/></Relationships>");
    let report = validate_bytes(&edited(&blank(), &[(rels, &broken_rels)], &[]));
    let hit = report.diagnostics.iter().find(|d| d.rule == "opc-relationship-dangling").expect("dangling relationship");
    assert_eq!(hit.part.as_deref(), Some(rels));
    assert!(hit.message.contains("rIdGone"));
    // an external target is not looked up in the package
    let external = original.replace("</Relationships>", "<Relationship Id='rIdWeb' Type='http://example.invalid/t' Target='https://example.invalid/' TargetMode='External'/></Relationships>");
    assert!(!validate_bytes(&edited(&blank(), &[(rels, &external)], &[])).has_errors());
}

#[test]
fn a_package_that_names_no_main_part_is_found() {
    let report = validate_bytes(&edited(&blank(), &[], &["_rels/.rels"]));
    assert!(report.rules().contains(&"opc-package-rels-missing"));
    let empty = "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'/>";
    let report = validate_bytes(&edited(&blank(), &[("_rels/.rels", empty)], &[]));
    assert!(report.rules().contains(&"opc-no-main-part"), "{}", report.to_text());
}

#[test]
fn xml_that_cannot_be_read_is_found_in_its_part() {
    let page = page_part(&blank());
    let report = validate_bytes(&edited(&blank(), &[(page.as_str(), "<PageContents><Shapes></PageContents>")], &[]));
    let hit = report.diagnostics.iter().find(|d| d.rule == "xml-malformed").expect("malformed xml");
    assert_eq!(hit.part.as_deref(), Some(page.as_str()));
    assert_eq!(hit.severity, Severity::Error);

    let doctype = "<!DOCTYPE x [<!ENTITY a 'b'>]><x/>";
    let report = validate_bytes(&edited(&blank(), &[(page.as_str(), doctype)], &[]));
    assert!(report.rules().contains(&"xml-declaration-refused"));
}

#[test]
fn a_package_without_a_drawing_in_it_is_said_to_be_one() {
    let report = validate_bytes(&edited(&blank(), &[], &["visio/document.xml"]));
    assert!(report.rules().contains(&"vsdx-document-missing"), "{}", report.to_text());
}

/// A page part with the given `Shapes` and `Connects` inside, written over the page of a blank drawing.
fn with_page_body(shapes: &str, connects: &str) -> Vec<u8> {
    let page = page_part(&blank());
    let xml = format!("<?xml version='1.0' encoding='utf-8' ?><PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Shapes>{shapes}</Shapes><Connects>{connects}</Connects></PageContents>");
    edited(&blank(), &[(page.as_str(), xml.as_str())], &[])
}

#[test]
fn shapes_that_name_each_other_wrongly_are_found_as_warnings() {
    let page = page_part(&blank());
    let fine = validate_bytes(&with_page_body("<Shape ID='1'/><Shape ID='2'/>", "<Connect FromSheet='1' FromCell='BeginX' ToSheet='2' ToCell='PinX'/>"));
    assert!(fine.diagnostics.is_empty(), "{}", fine.to_text());

    let repeated = validate_bytes(&with_page_body("<Shape ID='7'/><Shape ID='7'/>", ""));
    let hit = repeated.diagnostics.iter().find(|d| d.rule == "vsdx-duplicate-shape-id").expect("repeated id");
    assert_eq!((hit.part.as_deref(), hit.severity), (Some(page.as_str()), Severity::Warning));

    // the ID that Visio itself repeats is no finding
    assert!(validate_bytes(&with_page_body("<Shape ID='4294967295'/><Shape ID='4294967295'/>", "")).diagnostics.is_empty());

    let dangling = validate_bytes(&with_page_body("<Shape ID='1'/>", "<Connect FromSheet='1' FromCell='BeginX' ToSheet='9' ToCell='PinX'/>"));
    assert!(dangling.rules().contains(&"vsdx-connect-dangling"), "{}", dangling.to_text());
    assert!(!dangling.has_errors(), "a finding about the drawing is a warning");

    let no_master = validate_bytes(&with_page_body("<Shape ID='1' Master='42'/>", ""));
    assert!(no_master.rules().contains(&"vsdx-master-missing"), "{}", no_master.to_text());
}