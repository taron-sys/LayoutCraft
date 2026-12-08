//! A 1-D master whose ends do not run level (a card standing upright) keeps its direction when it is placed, as in Visio
//! (docs/04). The stencil is made by our own writers: a rectangle master that is then given the two ends.
use std::collections::BTreeMap;

use layoutcraft_vsdx::stencil::import_master;
use layoutcraft_vsdx::stencil_write::{add_master_from_shapes, new_stencil};
use layoutcraft_vsdx::writer::{add_master_instance, patch_page, write_package_edit, NewShape};
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

fn blank() -> Package {
    Package::from_bytes(&write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).unwrap()).unwrap()
}

fn open(bytes: &[u8]) -> Package {
    Package::from_bytes(bytes).unwrap()
}

/// The ends of a 2 x 0.25 in master drawn from (`bx`, `by`) to (`ex`, `ey`), once placed at (5, 4).
fn placed_ends(bx: f64, by: f64, ex: f64, ey: f64) -> [f64; 4] {
    let drawing = open(&patch_page(&blank(), 0, &[], &[NewShape::new("1", 96.0, 96.0, 192.0, 24.0)], &[]).unwrap());
    let (bytes, id, _) = add_master_from_shapes(&open(&new_stencil().unwrap()), &drawing, 0, &["1".to_string()], "Card").unwrap();
    let stencil = open(&bytes);
    let part = stencil.names().find(|n| n.starts_with("visio/masters/master") && n.ends_with(".xml") && !n.ends_with("masters.xml")).unwrap().to_string();
    let mut xml = stencil.text(&part).unwrap().to_string();
    let at = xml.find("<Shape ").unwrap();
    let after = at + xml[at..].find('>').unwrap() + 1;
    xml.insert_str(after, &format!("<Cell N='BeginX' V='{bx}'/><Cell N='BeginY' V='{by}'/><Cell N='EndX' V='{ex}'/><Cell N='EndY' V='{ey}'/>"));
    let stencil = open(&write_package_edit(&stencil, BTreeMap::from([(part, xml.into_bytes())]), &[]).unwrap());
    let (bytes, master) = import_master(&blank(), &stencil, &id).unwrap();
    let (bytes, _) = add_master_instance(&open(&bytes), 0, &master, 5.0, 4.0).unwrap();
    let page = open(&bytes).text("visio/pages/page1.xml").unwrap().to_string();
    ["BeginX", "BeginY", "EndX", "EndY"].map(|name| {
        let from = page.find(&format!("N='{name}' V='")).unwrap() + name.len() + 8;
        page[from..from + page[from..].find('\'').unwrap()].parse().unwrap()
    })
}

#[test]
fn an_upright_or_backwards_master_keeps_its_direction_round_the_drop_point() {
    for [bx, by, ex, ey] in [[1.0, 0.0, 1.0, 2.0], [1.0, 2.0, 1.0, 0.0], [2.0, 1.0, 0.0, 1.0]] {
        let placed = placed_ends(bx, by, ex, ey);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(close(placed[2] - placed[0], ex - bx) && close(placed[3] - placed[1], ey - by), "same direction: {placed:?}");
        assert!(close((placed[0] + placed[2]) / 2.0, 5.0) && close((placed[1] + placed[3]) / 2.0, 4.0), "round the drop point: {placed:?}");
    }
}
