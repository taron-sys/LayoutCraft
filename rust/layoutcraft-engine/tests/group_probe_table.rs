//! The size of the exported picture for synthetic one-group pages, as measured in Visio (a hidden instance exported each page at 192 pixels
//! per inch; sizes in inches below). A group of 4 x 2 in at (5, 5) holds filled rectangles in its own coordinates; it is turned or flipped.
//! Provenance: pages written by our own writer from our own XML and exported through the application's automation interface; the numbers are
//! the measured sizes. No Microsoft file or asset is used. The group cases are the import's job (the group's turn and flip are folded into
//! its children), so the test goes through the engine.
use std::io::Write as _;

const MAIN: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn rectangle(id: u32, x: f64, y: f64, w: f64, h: f64) -> String {
    format!(
        "<Shape ID='{id}' Type='Shape'><Cell N='PinX' V='{}'/><Cell N='PinY' V='{}'/><Cell N='Width' V='{w}'/><Cell N='Height' V='{h}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/><Cell N='FillForegnd' V='#c0392b'/><Cell N='FillPattern' V='1'/><Cell N='LinePattern' V='0'/>\
         <Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='{w}'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='{w}'/><Cell N='Y' V='{h}'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='{h}'/></Row><Row T='LineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section></Shape>",
        x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0
    )
}

fn group(children: &str, degrees: f64, flip_y: u32) -> String {
    format!(
        "<Shape ID='1' Type='Group'><Cell N='PinX' V='5'/><Cell N='PinY' V='5'/><Cell N='Width' V='4'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='2'/><Cell N='LocPinY' V='1'/><Cell N='Angle' V='{}'/><Cell N='FlipY' V='{flip_y}'/><Shapes>{children}</Shapes></Shape>",
        degrees.to_radians()
    )
}

/// The picture (width, height) in inches of a page holding this shape.
fn picture(shape: &str) -> (f64, f64) {
    let blank = layoutcraft_vsdx::write_blank_document(&layoutcraft_vsdx::BlankOptions { width_in: 10.0, height_in: 10.0, metric: false, name: "Probe".to_string() }).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&blank)).unwrap();
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().to_string();
            zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
            if name == "visio/pages/page1.xml" {
                zip.write_all(format!("<?xml version='1.0' encoding='utf-8'?><PageContents {MAIN}><Shapes>{shape}</Shapes></PageContents>").as_bytes()).unwrap();
            } else {
                std::io::copy(&mut entry, &mut zip).unwrap();
            }
        }
        zip.finish().unwrap();
    }
    let mut engine = layoutcraft_engine::Engine::default();
    engine.open(out).expect("the page opens");
    let svg = engine.svg(0, true).expect("a page").expect("an svg");
    let at = svg.find("width=\"").expect("a width") + 7;
    let width: f64 = svg[at..].split('"').next().unwrap().parse().unwrap();
    let at = svg.find("height=\"").expect("a height") + 8;
    let height: f64 = svg[at..].split('"').next().unwrap().parse().unwrap();
    (width / 96.0, height / 96.0)
}

fn check(name: &str, shape: String, visio: (f64, f64)) {
    let (w, h) = picture(&shape);
    assert!((w - visio.0).abs() <= 0.03 && (h - visio.1).abs() <= 0.03, "{name}: ours {w:.2} x {h:.2} in, Visio {:.2} x {:.2} in", visio.0, visio.1);
}

#[test]
fn a_turned_or_flipped_group_is_exported_by_its_members_in_their_turned_places() {
    let fits = rectangle(2, 0.0, 0.0, 4.0, 2.0);
    let hang = rectangle(2, 0.0, 0.0, 4.0, 2.0) + &rectangle(3, 3.0, 1.5, 2.0, 1.0);
    let small = rectangle(2, 1.0, 0.5, 2.0, 1.0);
    let beside = rectangle(2, 0.0, 0.0, 1.0, 1.0) + &rectangle(3, 6.0, 0.0, 1.0, 1.0);
    check("members inside, not turned", group(&fits, 0.0, 0), (4.0, 2.0));
    check("members inside, turned 30", group(&fits, 30.0, 0), (4.46, 3.73));
    check("a member hangs out, not turned", group(&hang, 0.0, 0), (5.0, 2.5));
    check("a member hangs out, turned 30", group(&hang, 30.0, 0), (4.58, 4.67));
    check("a member hangs out, flipped up-down and turned 30", group(&hang, 30.0, 1), (5.58, 3.73));
    check("a smaller member, turned 30", group(&small, 30.0, 0), (2.23, 1.87));
    check("members beside the group box, turned 90", group(&beside, 90.0, 0), (1.0, 7.0));
}
