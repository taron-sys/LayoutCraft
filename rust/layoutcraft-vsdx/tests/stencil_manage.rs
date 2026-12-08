//! Renaming, deleting, duplicating and reordering the masters of a stencil. The stencil is made here from rectangles drawn by
//! the test.
use layoutcraft_vsdx::draw::{draw_shape, DrawKind};
use layoutcraft_vsdx::stencil::{import_master, master_list};
use layoutcraft_vsdx::stencil_manage::{delete_master, duplicate_master, move_master, rename_master};
use layoutcraft_vsdx::stencil_write::{add_master_from_shapes, new_stencil};
use layoutcraft_vsdx::{BlankOptions, Package};

fn drawing() -> Package {
    let options = BlankOptions { width_in: 8.5, height_in: 11.0, metric: false, name: "Page-1".to_string() };
    Package::from_bytes(&layoutcraft_vsdx::write_blank_document(&options).unwrap()).unwrap()
}

/// A stencil with the masters Alpha, Beta and Gamma, and their IDs.
fn stencil() -> (Package, Vec<String>) {
    let (bytes, id) = draw_shape(&drawing(), 0, DrawKind::from_code(0).unwrap(), 1.0, 1.0, 2.0, 2.0).unwrap();
    let source = Package::from_bytes(&bytes).unwrap();
    let mut stencil = Package::from_bytes(&new_stencil().unwrap()).unwrap();
    let mut ids = Vec::new();
    for name in ["Alpha", "Beta", "Gamma"] {
        let (bytes, master, _) = add_master_from_shapes(&stencil, &source, 0, &[id.clone()], name).unwrap();
        stencil = Package::from_bytes(&bytes).unwrap();
        ids.push(master);
    }
    (stencil, ids)
}

fn names(stencil: &Package) -> Vec<String> {
    master_list(stencil).unwrap().as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap().to_string()).collect()
}

fn checked(bytes: Vec<u8>) -> Package {
    let report = layoutcraft_vsdx::validate::validate_bytes(&bytes);
    assert!(!report.has_errors(), "{report:#?}");
    Package::from_bytes(&bytes).unwrap()
}

#[test]
fn masters_are_renamed_moved_copied_and_deleted() {
    let (stencil, ids) = stencil();
    let (bytes, name) = rename_master(&stencil, &ids[1], "Gamma").unwrap();
    let stencil = checked(bytes);
    assert!(name != "Gamma" && names(&stencil) == ["Alpha".to_string(), name.clone(), "Gamma".to_string()], "{name}");
    // a master may keep its name in another spelling
    let (bytes, name) = rename_master(&stencil, &ids[0], "ALPHA").unwrap();
    assert_eq!(name, "ALPHA");
    let stencil = checked(bytes);

    let stencil = checked(move_master(&stencil, &ids[2], 0).unwrap());
    assert_eq!(names(&stencil)[0], "Gamma");
    let stencil = checked(move_master(&stencil, &ids[2], 9).unwrap());
    assert_eq!(names(&stencil)[2], "Gamma");

    let (bytes, copy, copy_name) = duplicate_master(&stencil, &ids[0]).unwrap();
    let stencil = checked(bytes);
    assert_eq!(names(&stencil)[1], copy_name);
    assert!(!ids.contains(&copy) && copy_name != "ALPHA");

    let stencil = checked(delete_master(&stencil, &ids[0]).unwrap());
    assert_eq!(names(&stencil).len(), 3);
    assert!(!names(&stencil).contains(&"ALPHA".to_string()));
    // the copy stands on its own: it can still be placed
    let (bytes, _) = import_master(&drawing(), &stencil, &copy).unwrap();
    assert!(!layoutcraft_vsdx::validate::validate_bytes(&bytes).has_errors());
    assert!(delete_master(&stencil, &ids[0]).is_err() && rename_master(&stencil, &copy, "  ").is_err());
}
