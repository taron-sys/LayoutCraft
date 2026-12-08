//! A master of several shapes is placed as one group of all of them, centred on the drop point (what Visio does). The stencil
//! is made by our own writers: a grouped master whose group is then taken away.
use std::collections::BTreeMap;

use layoutcraft_vsdx::stencil::import_master;
use layoutcraft_vsdx::stencil_write::{add_master_from_shapes, new_stencil};
use layoutcraft_vsdx::validate::validate_bytes;
use layoutcraft_vsdx::writer::{add_master_instance, patch_page, write_package_edit, NewShape};
use layoutcraft_vsdx::{import_document, write_blank_document, BlankOptions, Package};

fn blank() -> Package {
    Package::from_bytes(&write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).unwrap()).unwrap()
}

fn open(bytes: &[u8]) -> Package {
    Package::from_bytes(bytes).unwrap()
}

/// A stencil with one master that holds two rectangles side by side, not grouped.
fn two_shape_stencil() -> (Package, String) {
    let drawing = open(&patch_page(&blank(), 0, &[], &[NewShape::new("1", 96.0, 96.0, 192.0, 96.0), NewShape::new("2", 384.0, 96.0, 96.0, 96.0)], &[]).unwrap());
    let stencil = open(&new_stencil().unwrap());
    let (bytes, id, _) = add_master_from_shapes(&stencil, &drawing, 0, &["1".to_string(), "2".to_string()], "Pair").unwrap();
    let stencil = open(&bytes);
    // take the group away: its members, which are placed relative to it, become the master's own shapes
    let part = stencil.names().find(|n| n.starts_with("visio/masters/master") && n.ends_with(".xml") && !n.ends_with("masters.xml")).unwrap().to_string();
    let xml = stencil.text(&part).unwrap();
    let outer = xml.find("<Shapes>").unwrap();
    let inner = outer + 8 + xml[outer + 8..].find("<Shapes>").unwrap();
    let end = xml.rfind("</Shapes></Shape></Shapes>").unwrap();
    let flat = format!("{}<Shapes>{}</Shapes>{}", &xml[..outer], &xml[inner + 8..end], &xml[end + "</Shapes></Shape></Shapes>".len()..]);
    let bytes = write_package_edit(&stencil, BTreeMap::from([(part, flat.into_bytes())]), &[]).unwrap();
    (open(&bytes), id)
}

#[test]
fn every_shape_of_the_master_is_placed_round_the_drop_point() {
    let (stencil, id) = two_shape_stencil();
    let (bytes, master) = import_master(&blank(), &stencil, &id).unwrap();
    let (bytes, group) = add_master_instance(&open(&bytes), 0, &master, 5.0, 4.0).unwrap();
    let report = validate_bytes(&bytes);
    assert!(!report.has_errors(), "{}", report.to_text());
    let document = import_document(&open(&bytes)).unwrap();
    let shapes = &document.pages[0].shapes;
    assert_eq!(shapes.len(), 2, "both shapes, each once: {shapes:?}");
    let left = shapes.iter().map(|s| s.x).fold(f64::MAX, f64::min);
    let right = shapes.iter().map(|s| s.x + s.w).fold(f64::MIN, f64::max);
    assert!(((left + right) / 2.0 - 5.0 * 96.0).abs() < 1.0, "centred on the drop point: {left} {right}");
    assert!(right - left > 3.0 * 96.0, "side by side as in the master: {left} {right}");
    // the members follow the group's size, as in a group drawn in Visio
    let page = open(&bytes).text("visio/pages/page1.xml").unwrap().to_string();
    assert!(page.contains(&format!("F='Sheet.{group}!Width*")), "{page}");
}
