//! A stencil made from shapes of a drawing: it reopens, its master can be dropped, and what a shape inherits from a master of the
//! drawing is written into the new master. The drawings and stencils are made by our own writers.
use std::collections::BTreeMap;

use layoutcraft_vsdx::stencil::{import_master, master_list};
use layoutcraft_vsdx::stencil_write::{add_master_from_shapes, new_stencil};
use layoutcraft_vsdx::validate::validate_bytes;
use layoutcraft_vsdx::writer::{add_master_instance, patch_page_cells, write_package_edit, ShapeCellPatch};
use layoutcraft_vsdx::{import_document, write_blank_document, BlankOptions, Package};

fn blank() -> Package {
    Package::from_bytes(&write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).unwrap()).unwrap()
}

fn open(bytes: &[u8]) -> Package {
    Package::from_bytes(bytes).unwrap()
}

/// A drawing with an instance of built-in master `master`, and the instance's ID.
fn with_instance(drawing: &Package, master: &str, x: f64, y: f64) -> (Package, String) {
    let builtin = open(&layoutcraft_vsdx::builtin::builtin_stencil().unwrap());
    let (bytes, id) = import_master(drawing, &builtin, master).unwrap();
    let (bytes, shape) = add_master_instance(&open(&bytes), 0, &id, x, y).unwrap();
    (open(&bytes), shape)
}

/// Drop master `id` of `stencil` on a fresh drawing and import the result.
fn dropped(stencil: &Package, id: &str) -> layoutcraft_model::Document {
    let (bytes, master) = import_master(&blank(), stencil, id).unwrap();
    let (bytes, _) = add_master_instance(&open(&bytes), 0, &master, 3.0, 3.0).unwrap();
    import_document(&open(&bytes)).unwrap()
}

#[test]
fn a_new_stencil_is_a_healthy_package_without_masters() {
    let bytes = new_stencil().unwrap();
    let report = validate_bytes(&bytes);
    assert!(!report.has_errors(), "{}", report.to_text());
    assert_eq!(master_list(&open(&bytes)).unwrap().as_array().unwrap().len(), 0);
    // Visio refuses a stencil without these two (docs/57-stencil-writing.md)
    let stencil = open(&bytes);
    assert!(stencil.contains("visio/windows.xml") && stencil.contains("visio/pages/pages.xml"));
}

#[test]
fn an_instance_becomes_a_master_that_stands_on_its_own() {
    let (drawing, shape) = with_instance(&blank(), "1", 6.0, 5.0);
    // a change of the instance itself is part of the new master
    let bytes = patch_page_cells(&drawing, 0, &[ShapeCellPatch::new(shape.clone()).set("FillForegnd", "#ff0000")]).unwrap();
    let stencil = open(&new_stencil().unwrap());
    let (bytes, id, name) = add_master_from_shapes(&stencil, &open(&bytes), 0, &[shape], "My box").unwrap();
    assert_eq!(name, "My box");
    let report = validate_bytes(&bytes);
    assert!(!report.has_errors(), "{}", report.to_text());
    let stencil = open(&bytes);
    let list = master_list(&stencil).unwrap();
    assert_eq!(list[0]["name"], "My box");
    assert!(list[0]["w"].as_f64().unwrap() > list[0]["h"].as_f64().unwrap(), "the rectangle's size came from its master: {list}");
    let document = dropped(&stencil, &id);
    let drawn = &document.pages[0].shapes[0];
    assert!(drawn.w > drawn.h && drawn.h > 0.0);
    assert_eq!(drawn.fill.as_deref().map(str::to_ascii_lowercase), Some("#ff0000".to_string()));
}

#[test]
fn several_shapes_become_one_group_and_names_stay_unique() {
    let (drawing, first) = with_instance(&blank(), "1", 2.0, 5.0);
    let (drawing, second) = with_instance(&drawing, "3", 5.0, 5.0);
    let stencil = open(&new_stencil().unwrap());
    let (bytes, _, _) = add_master_from_shapes(&stencil, &drawing, 0, &[first.clone(), second.clone()], "Pair").unwrap();
    let (bytes, id, name) = add_master_from_shapes(&open(&bytes), &drawing, 0, &[first], "Pair").unwrap();
    assert_eq!(name, "Pair.2");
    let stencil = open(&bytes);
    assert_eq!(master_list(&stencil).unwrap().as_array().unwrap().len(), 2);
    let pair = master_list(&stencil).unwrap()[0].clone();
    assert!(pair["w"].as_f64().unwrap() > 3.0, "it spans both shapes: {pair}");
    let first_id = pair["id"].as_str().unwrap();
    let drawn = dropped(&stencil, first_id);
    assert!(drawn.pages[0].shapes.len() + drawn.pages[0].shapes.iter().map(|s| s.parts.len()).sum::<usize>() >= 3, "the group and both shapes in it are drawn: {:?}", drawn.pages[0].shapes);
    assert_ne!(first_id, id);
}

#[test]
fn a_picture_goes_along_and_the_drawing_is_not_changed() {
    let png: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
        0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0xff, 0x3f, 0x03, 0x00, 0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let (bytes, picture) = layoutcraft_vsdx::draw::insert_picture(&blank(), 0, png, 1.0, 1.0, 3.0, 2.0).unwrap();
    let drawing = open(&bytes);
    let (bytes, id, _) = add_master_from_shapes(&open(&new_stencil().unwrap()), &drawing, 0, &[picture], "Photo").unwrap();
    let stencil = open(&bytes);
    assert!(stencil.names().any(|n| n.starts_with("visio/media/") && stencil.entry(n) == Some(png)));
    assert!(dropped(&stencil, &id).pages[0].shapes[0].image.is_some());
    // an existing stencil only gains parts: what we do not know stays as it is
    let extra: BTreeMap<String, Vec<u8>> = [("custom/item.xml".to_string(), b"<keep/>".to_vec())].into_iter().collect();
    let kept = open(&write_package_edit(&stencil, extra, &[]).unwrap());
    let (bytes, _, _) = add_master_from_shapes(&kept, &drawing, 0, &[drawing_shape(&drawing)], "Again").unwrap();
    assert_eq!(open(&bytes).entry("custom/item.xml"), Some(&b"<keep/>"[..]));
}

fn drawing_shape(drawing: &Package) -> String {
    import_document(drawing).unwrap().pages[0].shapes[0].visio_id.clone().unwrap()
}

