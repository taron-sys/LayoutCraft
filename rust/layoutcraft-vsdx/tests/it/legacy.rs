//! Drawings in the old formats (`layoutcraft_vsdx::legacy`). The inputs are built here by hand from the layout recorded in
//! `docs/47-legacy-formats.md`; they are our own work, so no third-party drawing is needed to run these tests.
use crate::hostile::{mutate_bytes, scale, seed, Rng, Sweep};
use layoutcraft_vsdx::{import_document, legacy, Package};

/// A record of a version 11 drawing: header, data and the zero bytes that separate it from the next one.
fn record(kind: u32, id: u32, data: &[u8], trailer: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for word in [kind, id, 0, data.len() as u32] {
        out.extend(word.to_le_bytes());
    }
    out.extend([0, 0, 0]);
    out.extend(data);
    out.extend(vec![0; trailer]);
    out
}

fn cells(values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|value| std::iter::once(0x41).chain(value.to_le_bytes())).collect()
}

/// A shape record: no parent, master and master shape as given, no styles.
fn shape(id: u32, master: Option<u32>, master_shape: Option<u32>) -> Vec<u8> {
    let mut data = vec![0xffu8; 54];
    data[10..14].copy_from_slice(&0u32.to_le_bytes());
    data[18..22].copy_from_slice(&master.unwrap_or(u32::MAX).to_le_bytes());
    data[26..30].copy_from_slice(&master_shape.unwrap_or(u32::MAX).to_le_bytes());
    let mut out = record(0x48, id, &data, 0);
    // PinX, PinY, Width, Height, LocPinX, LocPinY, Angle, then the two flips
    let mut transform = cells(&[4.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    transform.extend([0, 0, 0]);
    out.extend(record(0x9b, 1, &transform, 0));
    out
}

fn geometry(points: &[(f64, f64)]) -> Vec<u8> {
    // the list record: header length 0, the ids of the section's flags and rows
    let mut list = 0u32.to_le_bytes().to_vec();
    list.extend((4 * (points.len() as u32 + 1)).to_le_bytes());
    for id in 0..=points.len() as u32 {
        list.extend(id.to_le_bytes());
    }
    let mut out = record(0x6c, 2, &list, 0);
    out.extend(record(0x89, 0, &[0, 0, 0], 0));
    for (at, (x, y)) in points.iter().enumerate() {
        out.extend(record(if at == 0 { 0x8a } else { 0x8b }, at as u32 + 1, &cells(&[*x, *y]), 0));
    }
    out
}

struct Document {
    bytes: Vec<u8>,
}

impl Document {
    /// Append a stream and return the 18-byte pointer to it. A compressed stream here consists of literal bytes only.
    fn stream(&mut self, kind: u32, mut format: u16, data: &[u8], compress: bool) -> Vec<u8> {
        let stored: Vec<u8> = if compress {
            format |= 2;
            data.chunks(8).flat_map(|chunk| std::iter::once(0xff).chain(chunk.iter().copied())).collect()
        } else {
            data.to_vec()
        };
        let mut pointer = Vec::new();
        for word in [kind, 0, self.bytes.len() as u32, stored.len() as u32] {
            pointer.extend(word.to_le_bytes());
        }
        pointer.extend(format.to_le_bytes());
        self.bytes.extend(stored);
        pointer
    }

    fn list(&mut self, kind: u32, children: &[Vec<u8>]) -> Vec<u8> {
        let mut data = Vec::new();
        for word in [8u32, 0, children.len() as u32, 0] {
            data.extend(word.to_le_bytes());
        }
        data.extend(children.concat());
        self.stream(kind, 0x50, &data, false)
    }
}

/// A compound file holding one stream, `VisioDocument` ([MS-CFB]: header, one FAT sector, one directory sector, the stream).
fn compound(mut stream: Vec<u8>) -> Vec<u8> {
    stream.resize(stream.len().max(4096).next_multiple_of(512), 0);
    let sectors = stream.len() / 512;
    assert!(sectors + 2 <= 128);
    let mut header = vec![0u8; 512];
    header[..8].copy_from_slice(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]);
    let mut put = |at: usize, value: u32| header[at..at + 4].copy_from_slice(&value.to_le_bytes());
    put(30, 9 | (6 << 16));
    put(44, 1);
    put(48, 1);
    put(56, 4096);
    put(60, 0xffff_fffe);
    put(68, 0xffff_fffe);
    for slot in 1..109 {
        put(76 + slot * 4, u32::MAX);
    }
    let mut fat = vec![u32::MAX; 128];
    fat[0] = 0xffff_fffd;
    fat[1] = 0xffff_fffe;
    for n in 0..sectors {
        fat[2 + n] = if n + 1 == sectors { 0xffff_fffe } else { 3 + n as u32 };
    }
    let mut directory = vec![0u8; 512];
    for (slot, (name, kind, start, size)) in [("Root Entry", 5u8, 0xffff_fffeu32, 0u32), ("VisioDocument", 2, 2, stream.len() as u32)].iter().enumerate() {
        let entry = &mut directory[slot * 128..(slot + 1) * 128];
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        entry[..wide.len()].copy_from_slice(&wide);
        entry[64..66].copy_from_slice(&(wide.len() as u16 + 2).to_le_bytes());
        entry[66] = *kind;
        entry[116..120].copy_from_slice(&start.to_le_bytes());
        entry[120..124].copy_from_slice(&size.to_le_bytes());
    }
    let fat: Vec<u8> = fat.iter().flat_map(|value| value.to_le_bytes()).collect();
    [header, fat, directory, stream].concat()
}

/// A drawing with one master (a closed outline of three rows) and one page whose shape keeps two of those rows and has a text.
fn binary(version: u8) -> Vec<u8> {
    binary_with(version, &[])
}

/// A formula block: length, type 2, cell number, tokens.
fn formula(cell: u8, tokens: &[u8]) -> Vec<u8> {
    [&(tokens.len() as u32 + 6).to_le_bytes()[..], &[2, cell], tokens].concat()
}

/// A second shape, 1-D, whose begin is glued to the first connection point of shape 1 and whose end walks around shape 1.
fn glued_line() -> Vec<u8> {
    let reference = |column: u8| [&[0x70][..], &1u32.to_le_bytes(), &0u32.to_le_bytes(), &[7, column, 0]].concat();
    let point = [reference(0), reference(1), vec![0x80, 0x0b, 0, 0, 0x40, 0x7a, 0x33, 0, 0, 0x40, 0xfe]].concat();
    let walking = [0x75, 0x67, 0, 0, 0x60, 0x75, 0x66, 0, 0, 0x60, 0x75, 0x65, 0, 0, 0x60, 0x7a, 0x70, 0, 0, 0x40, 0xfe];
    let mut ends = cells(&[1.0, 1.0, 3.0, 2.0]);
    for (cell, tokens) in [(0, &point[..]), (1, &point[..]), (2, &walking[..]), (3, &walking[..])] {
        ends.extend(formula(cell, tokens));
    }
    let trigger = [&[0x74, 0x4e, 0, 0, 0x60][..], &1u32.to_le_bytes(), &[0x7a, 0x73, 0, 0, 0x40, 0xfe]].concat();
    [shape(2, None, None), record(0x9d, 3, &ends, 0), record(0xa4, 4, &formula(12, &trigger), 0)].concat()
}

/// [`binary`] with more records at the end of its page.
fn binary_with(version: u8, more: &[u8]) -> Vec<u8> {
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = version;
    let master_shape = [shape(5, None, None), geometry(&[(0.0, 0.0), (2.0, 0.0), (2.0, 1.0)])].concat();
    let master_shape = document.stream(0x48, 0xd0, &master_shape, false);
    let master = document.list(0x1e, &[master_shape]);
    // The master's stream index (0) is what page shapes refer to; its shape's id is in its record.
    let stencils = document.list(0x1d, &[master]);
    let mut sheet = record(0x46, 0, &[0xff; 54], 0);
    sheet.extend(record(0x92, 0, &cells(&[8.5, 11.0, 0.125, -0.125, 1.0, 1.0]), 4));
    let text: Vec<u8> = [0u8; 8].into_iter().chain("Hello\0".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let page = [sheet, shape(1, Some(0), Some(5)), geometry(&[(0.0, 0.0), (2.0, 1.0)]), record(0x0e, 3, &text, 0), more.to_vec()].concat();
    let page = document.stream(0x15, 0xd0, &page, true);
    let pages = document.list(0x27, &[page]);
    let trailer = document.list(0x14, &[stencils, pages]);
    document.bytes[0x24..0x24 + 18].copy_from_slice(&trailer);
    compound(document.bytes)
}

const XML: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<VisioDocument xmlns="http://schemas.microsoft.com/visio/2003/core">
 <Colors><ColorEntry IX="2" RGB="#FF0000"/></Colors>
 <FaceNames><FaceName ID="4" Name="Example Sans"/></FaceNames>
 <Pages><Page ID="0" NameU="Plan"><PageSheet><PageProps><PageWidth>8.5</PageWidth><PageHeight>11</PageHeight></PageProps></PageSheet>
  <Shapes><Shape ID="1" Type="Shape" MasterShape="9">
   <XForm><PinX>4</PinX><PinY>5</PinY><Width>2</Width><Height>1</Height><LocPinX F="Width*0.5">1</LocPinX><LocPinY>0.5</LocPinY></XForm>
   <Fill><FillForegnd>2</FillForegnd><FillPattern>1</FillPattern></Fill>
   <Char IX="0"><Font>4</Font></Char>
   <Geom IX="0"><MoveTo IX="1"><X>0</X><Y>0</Y></MoveTo><LineTo IX="2"><X>2</X><Y>0</Y></LineTo><LineTo IX="3"><X>2</X><Y>1</Y></LineTo></Geom>
   <Text><cp IX="0"/>Hello&#x1E; world</Text>
  </Shape></Shapes>
 </Page></Pages>
</VisioDocument>"##;

fn converted(bytes: &[u8]) -> (Package, Vec<String>) {
    let converted = legacy::convert(bytes).expect("converts");
    (Package::from_bytes(&converted.vsdx).expect("a package"), converted.notes)
}

#[test]
fn a_binary_drawing_becomes_a_package_with_its_page_shape_and_text() {
    let bytes = binary(11);
    assert_eq!(legacy::detect(&bytes), Some(legacy::LegacyKind::Binary));
    let (package, notes) = converted(&bytes);
    let document = import_document(&package).unwrap();
    let page = &document.pages[0];
    assert_eq!(page.shapes.len(), 1);
    assert_eq!(page.shapes[0].label, "Hello");
    assert!(page.shapes[0].w > page.shapes[0].h);
    assert!(notes.iter().any(|note| note.contains("glued")), "{notes:?}");
    // The shape has two of the master section's three rows: the third must not be inherited.
    let page_xml = package.text("visio/pages/page1.xml").unwrap();
    assert!(page_xml.contains("IX='3' Del='1'"), "{page_xml}");
}

#[test]
fn stored_connector_glue_becomes_connections_and_formulas() {
    for version in [6, 11] {
        // a version 6 record without a list has no trailer, like the version 11 records built here
        let (package, _) = converted(&binary_with(version, &glued_line()));
        let page = package.text("visio/pages/page1.xml").unwrap();
        for expected in [
            "FromSheet='2' FromCell='BeginX' ToSheet='1' ToCell='Connections.X1'",
            "FromSheet='2' FromCell='EndX' ToSheet='1' ToCell='PinX'",
            "PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))",
            "_WALKGLUE(EndTrigger,BegTrigger,WalkPreference)",
            "_XFTRIGGER(Sheet.1!EventXFMod)",
        ] {
            assert!(page.contains(expected), "version {version}: no {expected} in {page}");
        }
    }
}

#[test]
fn a_curve_that_takes_its_points_from_the_master_stays_a_curve() {
    // one more section on the page's shape: a polyline row whose point list reference says "the master's"
    let mut row = cells(&[2.0, 1.0]);
    row.extend([0xe9, 0x8b, 0x02, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0, 0]);
    let mut list = 0u32.to_le_bytes().to_vec();
    list.extend(4u32.to_le_bytes());
    list.extend(2u32.to_le_bytes());
    let section = [record(0x6c, 3, &list, 0), record(0xc1, 2, &row, 0)].concat();
    let (package, notes) = converted(&binary_with(11, &section));
    let page = package.text("visio/pages/page1.xml").unwrap();
    assert!(page.contains("T='PolylineTo'"), "{page}");
    assert!(!notes.iter().any(|note| note.contains("straight line")), "{notes:?}");
}

#[test]
fn outline_sections_are_numbered_in_the_order_the_shape_lists_them() {
    // a shape record that lists its two geometry list records (ids 7 and 8) the other way round
    let mut data = vec![0xffu8; 54];
    for (at, word) in [(0, 46u32), (4, 8), (10, 0)] {
        data[at..at + 4].copy_from_slice(&word.to_le_bytes());
    }
    data.extend([8u32, 7].iter().flat_map(|id| id.to_le_bytes()));
    let section = |id: u32, x: f64| {
        let mut list = 0u32.to_le_bytes().to_vec();
        list.extend(4u32.to_le_bytes());
        list.extend(1u32.to_le_bytes());
        [record(0x6c, id, &list, 0), record(0x8a, 1, &cells(&[x, 0.0]), 0)].concat()
    };
    let more = [record(0x48, 2, &data, 0), section(7, 0.25), section(8, 0.75)].concat();
    let (package, _) = converted(&binary_with(11, &more));
    let page = package.text("visio/pages/page1.xml").unwrap();
    let shape = &page[page.find("Shape ID='2'").unwrap()..];
    let (first, second) = (shape.find("V='0.75'").unwrap(), shape.find("V='0.25'").unwrap());
    assert!(first < second && shape[..first].contains("IX='0'"), "{shape}");
}

/// A stencil whose master shape is stored as a tree of streams: the shape's own stream holds its record and points to one
/// stream for its transform and one for its geometry list, which points to a stream per row.
fn stencil_with_a_tree_shape() -> Vec<u8> {
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 11;
    let mut transform = cells(&[4.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    transform.extend([0, 0, 0]);
    let transform = document.stream(0x9b, 0, &transform, false);
    let mut rows = vec![document.stream(0x89, 0, &[0, 0, 0], false)];
    for (at, (x, y)) in [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0)].iter().enumerate() {
        rows.push(document.stream(if at == 0 { 0x8a } else { 0x8b }, 0, &cells(&[*x, *y]), false));
    }
    let geometry = document.list(0x6c, &rows);
    // the shape's record, whose first word says where the pointers follow
    let mut data = vec![0xffu8; 54];
    data[..4].copy_from_slice(&58u32.to_le_bytes());
    data[10..14].copy_from_slice(&0u32.to_le_bytes());
    for word in [0u32, 2, 0] {
        data.extend(word.to_le_bytes());
    }
    data.extend([transform, geometry].concat());
    let shape = document.stream(0x48, 0x50, &data, false);
    let master = document.list(0x1e, &[shape]);
    let stencils = document.list(0x1d, &[master]);
    let trailer = document.list(0x14, &[stencils]);
    document.bytes[0x24..0x24 + 18].copy_from_slice(&trailer);
    compound(document.bytes)
}

#[test]
fn a_master_shape_stored_as_a_tree_of_streams_keeps_its_size_and_outline() {
    let (package, _) = converted(&stencil_with_a_tree_shape());
    let master = package.text("visio/masters/master1.xml").unwrap();
    for expected in ["<Shape ID=", "N='Width' V='2'", "T='MoveTo'", "T='LineTo'"] {
        assert!(master.contains(expected), "no {expected} in {master}");
    }
}

#[test]
fn a_tree_shape_whose_record_list_is_not_marked_as_pointers_keeps_its_size() {
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 11;
    let mut transform = cells(&[4.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    transform.extend([0, 0, 0]);
    let transform = document.stream(0x9b, 0, &transform, false);
    // the list of the shape's own records, laid out like a pointer stream but with format 0
    let mut list: Vec<u8> = [8u32, 0, 1, 0].iter().flat_map(|word| word.to_le_bytes()).collect();
    list.extend(transform);
    let list = document.stream(0x68, 0, &list, false);
    let mut data = vec![0xffu8; 54];
    data[..4].copy_from_slice(&58u32.to_le_bytes());
    data[10..14].copy_from_slice(&0u32.to_le_bytes());
    for word in [0u32, 1, 0] {
        data.extend(word.to_le_bytes());
    }
    data.extend(list);
    let shape = document.stream(0x4e, 0x50, &data, false);
    let master = document.list(0x1e, &[shape]);
    let stencils = document.list(0x1d, &[master]);
    let trailer = document.list(0x14, &[stencils]);
    document.bytes[0x24..0x24 + 18].copy_from_slice(&trailer);
    let (package, _) = converted(&compound(document.bytes));
    let master = package.text("visio/masters/master1.xml").unwrap();
    assert!(master.contains("N='Width' V='2'") && master.contains("N='PinY' V='5'"), "{master}");
}

/// A version 5 pointer stream: a header of `start` bytes that ends with the number of 16-byte places, then the places.
fn pointers_5(start: usize, places: &[Vec<u8>]) -> Vec<u8> {
    let mut data = vec![0u8; start];
    data[start - 2..].copy_from_slice(&(places.len() as u16).to_le_bytes());
    data.extend(places.concat());
    data
}

/// A version 5 drawing: 16-byte pointers, record headers of 12 bytes and records that hold others behind a directory.
fn binary_5() -> Vec<u8> {
    fn record_5(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &id.to_le_bytes(), &[0, 0x54, 0, 0], &(data.len() as u32).to_le_bytes(), data].concat()
    }
    /// A record holding `parts`: four bytes, the parts, `type, offset` pairs, their number and where the pairs start.
    fn holder(kind: u16, parts: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut data = vec![0u8; 4];
        let mut directory = Vec::new();
        for (part, bytes) in parts {
            directory.extend([part.to_le_bytes(), (data.len() as u16).to_le_bytes()].concat());
            data.extend(bytes);
        }
        let at = data.len() as u16;
        data.extend(directory);
        data.extend([(parts.len() as u16).to_le_bytes(), at.to_le_bytes()].concat());
        record_5(kind, u16::MAX, &data)
    }
    /// The 18-byte pointer `stream` answers, in the 16 bytes of version 5.
    fn short(pointer: &[u8]) -> Vec<u8> {
        [&pointer[0..2], &pointer[16..18], &pointer[4..8], &pointer[8..16]].concat()
    }
    /// A shape: no parent, no master, no styles; its box and a triangle.
    fn shape_5(id: u16, pin_x: f64) -> Vec<u8> {
        let mut header = vec![0xffu8; 32];
        header[2..4].copy_from_slice(&0u16.to_le_bytes());
        let mut transform = cells(&[pin_x, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
        transform.extend([0, 0]);
        let mut rows = vec![(0x89, vec![0, 1, 0])];
        for (at, (x, y)) in [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0)].iter().enumerate() {
            rows.push((if at == 0 { 0x8a } else { 0x8b }, cells(&[*x, *y])));
        }
        [record_5(0x48, id, &header), holder(0x68, &[(0x9b, transform)]), holder(0x6c, &rows)].concat()
    }
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 5;
    let page_properties = holder(0x68, &[(0x92, cells(&[8.5, 11.0, 0.125, -0.125, 1.0, 1.0]))]);
    // the list names the shapes from the back to the front: 2 before 1
    let order = holder(0x65, &[(0x83, [2u16.to_le_bytes(), 0x48u16.to_le_bytes()].concat()), (0x83, [1u16.to_le_bytes(), 0x48u16.to_le_bytes()].concat())]);
    let page = [record_5(0x46, 0, &[0xff; 32]), page_properties, order, shape_5(1, 2.0), shape_5(2, 6.0)].concat();
    let page = short(&document.stream(0x15, 0xd0, &page, true));
    let pages = pointers_5(0x10, &[page]);
    let pages = short(&document.stream(0x27, 0x50, &pages, true));
    // an empty place between the pointers
    let trailer = pointers_5(0x88, &[vec![0; 16], pages]);
    let trailer = short(&document.stream(0x14, 0x50, &trailer, true));
    document.bytes[0x24..0x24 + 16].copy_from_slice(&trailer);
    compound(document.bytes)
}

#[test]
fn a_version_5_drawing_keeps_its_page_shapes_outlines_and_stacking_order() {
    let (package, _) = converted(&binary_5());
    let page = package.text("visio/pages/page1.xml").unwrap();
    for expected in ["N='PinX' V='6'", "N='Width' V='2'", "T='MoveTo'", "T='LineTo'"] {
        assert!(page.contains(expected), "no {expected} in {page}");
    }
    assert!(page.find("<Shape ID='2'").unwrap() < page.find("<Shape ID='1'").unwrap(), "{page}");
    let document = import_document(&package).unwrap();
    assert_eq!(document.pages[0].shapes.len(), 2);
}

#[test]
fn a_version_5_shape_data_is_read_with_names_and_cells() {
    fn record_5(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &id.to_le_bytes(), &[0, 0x54, 0, 0], &(data.len() as u32).to_le_bytes(), data].concat()
    }
    fn holder(kind: u16, parts: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut data = vec![0u8; 4];
        let mut directory = Vec::new();
        for (part, bytes) in parts {
            directory.extend([part.to_le_bytes(), (data.len() as u16).to_le_bytes()].concat());
            data.extend(bytes);
        }
        let at = data.len() as u16;
        data.extend(directory);
        data.extend([(parts.len() as u16).to_le_bytes(), at.to_le_bytes()].concat());
        record_5(kind, u16::MAX, &data)
    }
    fn string_block(cell: u8, text: &str) -> Vec<u8> {
        let mut content = vec![2, cell, 0x60, text.len() as u8];
        content.extend(text.as_bytes());
        content.extend([0, 0xfe]);
        let mut out = ((content.len() + 2) as u16).to_le_bytes().to_vec();
        out.extend(content);
        out
    }
    fn double_block(cell: u8, value: f64) -> Vec<u8> {
        let mut content = vec![2, cell, 0x20];
        content.extend(value.to_le_bytes());
        content.push(0xfe);
        let mut out = ((content.len() + 2) as u16).to_le_bytes().to_vec();
        out.extend(content);
        out
    }
    fn integer_block(cell: u8, value: u16) -> Vec<u8> {
        let content = [&[2u8, cell, 0x62][..], &value.to_le_bytes(), &[0xfe]].concat();
        let mut out = ((content.len() + 2) as u16).to_le_bytes().to_vec();
        out.extend(content);
        out
    }
    fn bool_block(cell: u8, value: bool) -> Vec<u8> {
        let content = vec![2, cell, 0x61, value as u8, 0xfe];
        let mut out = ((content.len() + 2) as u16).to_le_bytes().to_vec();
        out.extend(content);
        out
    }
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 5;
    let short = |pointer: Vec<u8>| [&pointer[0..2], &pointer[16..18], &pointer[4..8], &pointer[8..16]].concat();
    // two names: index 0 Thickness, index 1 VisDoorFrameWidth (padded to four-byte places, as the name table is)
    let mut names: Vec<u8> = [[0u8; 4], 2u32.to_le_bytes()].concat();
    names.extend(b"\x01\x00Thickness\x00");
    names.extend(b"\x01\x00VisDoorFrameWidth\x00");
    let names = short(document.stream(0x32, 0x40, &names, true));
    // the page sheet's property row: string value, prompt, label, format, sort key 0, type 4, invisible
    let mut page_property = vec![0u8; 26];
    page_property[0] = 0xe8;
    page_property[17] = 4;
    for block in [
        string_block(2, "Door Frame Width"),
        string_block(1, "Choose the door width."),
        string_block(3, "1 in.;2 in.;3 in."),
        string_block(0, "2 in."),
        double_block(4, 0.0),
        integer_block(5, 4),
        bool_block(6, true),
    ] {
        page_property.extend(block);
    }
    // the shape's property row: numeric value 4 in (in the record header), prompt, label, format, type 4, invisible
    let mut shape_property = vec![0u8; 26];
    shape_property[0] = 0x41;
    shape_property[1..9].copy_from_slice(&4.0f64.to_le_bytes());
    shape_property[17] = 4;
    for block in [
        string_block(2, "Thickness"),
        string_block(1, "How thick it is."),
        string_block(3, "1 in.;2 in.;3 in.;4 in."),
        integer_block(5, 4),
        bool_block(6, true),
    ] {
        shape_property.extend(block);
    }
    let mut header = vec![0xffu8; 32];
    header[2..4].copy_from_slice(&0u16.to_le_bytes());
    let mut transform = cells(&[2.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    transform.extend([0, 0]);
    let shape = [record_5(0x48, 1, &header), holder(0x68, &[(0x9b, transform)])].concat();
    let page = [
        record_5(0x46, 0, &[0xff; 32]),
        record_5(0xc9, 0, &[1, 0, 1, 0, 1, 0]),
        record_5(0xb6, 1, &page_property),
        shape,
        record_5(0xc9, 0, &[1, 0, 0, 0, 1, 0]),
        record_5(0xb6, 1, &shape_property),
    ]
    .concat();
    let page = short(document.stream(0x15, 0xd0, &page, true));
    let pages = pointers_5(0x10, &[page]);
    let pages = short(document.stream(0x27, 0x50, &pages, true));
    let trailer = pointers_5(0x88, &[vec![0; 16], pages, names]);
    let trailer = short(document.stream(0x14, 0x50, &trailer, true));
    document.bytes[0x24..0x24 + 16].copy_from_slice(&trailer);
    let (package, _) = converted(&compound(document.bytes));
    let page_xml = package.text("visio/pages/page1.xml").unwrap();
    assert!(page_xml.contains("<Row N='Thickness'>"), "{page_xml}");
    for expected in ["N='Value' V='4'", "N='Type' V='4'", "N='Prompt' V='How thick it is.'", "N='Label' V='Thickness'", "N='Format' V='1 in.;2 in.;3 in.;4 in.'", "N='Invisible' V='1'"] {
        assert!(page_xml.contains(expected), "no {expected} in {page_xml}");
    }
    let pages_xml = package.text("visio/pages/pages.xml").unwrap();
    assert!(pages_xml.contains("<Row N='VisDoorFrameWidth'>"), "{pages_xml}");
    for expected in ["N='Value' V='2 in.'", "N='Label' V='Door Frame Width'", "N='SortKey' V='0'", "N='Invisible' V='1'"] {
        assert!(pages_xml.contains(expected), "no {expected} in {pages_xml}");
    }
    let document = import_document(&package).unwrap();
    let row = document.pages[0].shapes[0].data.first().expect("the shape's shape data row");
    assert_eq!((row.name.as_str(), row.label.as_str(), row.value.as_str(), row.prompt.as_str(), row.format.as_str(), row.r#type, row.invisible), ("Thickness", "Thickness", "4", "How thick it is.", "1 in.;2 in.;3 in.;4 in.", 4, 1), "{row:?}");
}

#[test]
fn a_version_5_shape_keeps_its_text_block_settings_and_colour() {
    fn record_5(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &id.to_le_bytes(), &[0, 0x54, 0, 0], &(data.len() as u32).to_le_bytes(), data].concat()
    }
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 5;
    let short = |pointer: Vec<u8>| [&pointer[0..2], &pointer[16..18], &pointer[4..8], &pointer[8..16]].concat();
    // after the four-byte stream header: two bytes, the colour count, a byte, then the colours (red, green, blue, alpha)
    let mut palette = vec![0u8; 4];
    palette.extend([0, 3, 25, 0]);
    for _ in 0..24 {
        palette.extend([0, 0, 0, 0]);
    }
    palette.extend([0x84, 0x17, 0xe9, 0]);
    let palette = short(document.stream(0x16, 0x40, &palette, true));
    let mut header = vec![0xffu8; 32];
    header[2..4].copy_from_slice(&0u16.to_le_bytes());
    let mut transform = cells(&[2.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    transform.extend([0, 0]);
    // the text block: four margins, vertical alignment 1, colour 25 in the file's table, one literal block for the cell
    let mut text_block = cells(&[0.0, 0.0, 0.0, 0.0]);
    text_block.extend([1, 25, 1, 0, 8, 0, 2, 5, 0x62, 25, 0, 0xfe]);
    // the text position and size: a non-zero byte lies in the padding before the record's cells
    let text_transform = cells(&[30.0, 12.0, 58.5, 6.4, 29.25, -1.333333333, 0.0]);
    let mut body = vec![0u8; 4];
    let mut directory: Vec<(u16, u16)> = Vec::new();
    directory.push((0x9b, body.len() as u16));
    body.extend(&transform);
    directory.push((0x9c, body.len() as u16));
    body.extend([0, 0x49, 0]);
    body.extend(&text_transform);
    directory.push((0x87, body.len() as u16));
    body.push(0);
    body.extend(&text_block);
    let at = body.len() as u16;
    for (kind, offset) in directory {
        body.extend(kind.to_le_bytes());
        body.extend(offset.to_le_bytes());
    }
    body.extend(3u16.to_le_bytes());
    body.extend(at.to_le_bytes());
    let shape = [record_5(0x48, 1, &header), record_5(0x68, u16::MAX, &body)].concat();
    let page = [record_5(0x46, 0, &[0xff; 32]), shape].concat();
    let page = short(document.stream(0x15, 0xd0, &page, true));
    let pages = pointers_5(0x10, &[page]);
    let pages = short(document.stream(0x27, 0x50, &pages, true));
    // colours are read before the pages, as in a file's trailer
    let trailer = pointers_5(0x88, &[palette, pages]);
    let trailer = short(document.stream(0x14, 0x50, &trailer, true));
    document.bytes[0x24..0x24 + 16].copy_from_slice(&trailer);
    let (package, _) = converted(&compound(document.bytes));
    let page_xml = package.text("visio/pages/page1.xml").unwrap();
    for expected in [
        "N='LeftMargin' V='0'", "N='RightMargin' V='0'", "N='TopMargin' V='0'", "N='BottomMargin' V='0'",
        "N='VerticalAlign' V='1'", "N='TextBkgnd' V='#8417e9'", "N='TextBkgndTrans' V='0'",
        "N='TxtPinX' V='30'", "N='TxtPinY' V='12'", "N='TxtWidth' V='58.5'", "N='TxtHeight' V='6.4'",
        "N='TxtLocPinX' V='29.25'", "N='TxtLocPinY' V='-1.333333333'", "N='TxtAngle' V='0'",
    ] {
        assert!(page_xml.contains(expected), "no {expected} in {page_xml}");
    }
}

#[test]
fn a_version_5_instance_keeps_its_master_hatch_and_fields() {
    fn record_5(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes()[..], &id.to_le_bytes(), &[0, 0x54, 0, 0], &(data.len() as u32).to_le_bytes(), data].concat()
    }
    /// A version 5 record holding parts: each part starts behind `padding` bytes, and the directory names where they start.
    fn holder_5(kind: u16, parts: &[(u16, usize, Vec<u8>)]) -> Vec<u8> {
        let mut data = vec![0u8; 4];
        let mut entries = Vec::new();
        for (part, padding, bytes) in parts {
            entries.push((*part, data.len() as u16));
            data.extend(vec![0u8; *padding]);
            data.extend(bytes);
        }
        let at = data.len() as u16;
        for (part, offset) in entries {
            data.extend(part.to_le_bytes());
            data.extend(offset.to_le_bytes());
        }
        data.extend((parts.len() as u16).to_le_bytes());
        data.extend(at.to_le_bytes());
        record_5(kind, u16::MAX, &data)
    }
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 5;
    let short = |pointer: Vec<u8>| [&pointer[0..2], &pointer[16..18], &pointer[4..8], &pointer[8..16]].concat();
    // a master shape (id 5) with a hatched green fill
    let mut master_header = vec![0xffu8; 32];
    master_header[2..4].copy_from_slice(&0u16.to_le_bytes());
    let mut transform = cells(&[60.0, 60.0, 120.0, 120.0, 60.0, 60.0, 0.0]);
    transform.extend([0, 0]);
    let fill = vec![9u8, 1, 2, 0, 1, 0];
    /// Text transform cells and formula blocks: `length u16, 2, cell, postfix tokens, 0xfe`.
    fn text_transform_5(values: &[f64; 7], blocks: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let mut body = cells(values);
        body.extend(if blocks.is_empty() { vec![0u8; 6] } else { vec![0, 0, 0, 1, 0, 0] });
        for (cell, tokens) in blocks {
            let mut content = vec![2, *cell];
            content.extend(tokens);
            content.push(0xfe);
            body.extend(((content.len() + 2) as u16).to_le_bytes());
            body.extend(content);
        }
        body
    }
    let text_width = vec![0x75, 0x4c, 0x60, 0x81, 0x01, 0x2d, 0x40];
    let text_height = vec![0x75, 0x4c, 0x60, 0x75, 0x1f, 0x60, 0x80, 0x2e, 0x40];
    let mut half_width = vec![0x75, 0x1f, 0x60, 0x20];
    half_width.extend(0.5f64.to_le_bytes());
    half_width.push(0x05);
    let master_text = text_transform_5(&[0.5, 0.25, 0.1, 0.13, 0.05, -0.02, 0.0], &[(2, text_width), (3, text_height), (4, half_width)]);
    // the fill and text transform records start at the container's next four-byte boundary, behind the padding the directory names
    let master_shape = [
        record_5(0x48, 5, &master_header),
        holder_5(0x68, &[(0x9b, 0, transform), (0x86, 3, fill), (0x9c, 2, master_text)]),
    ]
    .concat();
    let master_shape = short(document.stream(0x48, 0xd0, &master_shape, true));
    let master = pointers_5(0x3c, &[master_shape]);
    let master = short(document.stream(0x1e, 0x50, &master, true));
    let stencils = pointers_5(0x24, &[master]);
    let stencils = short(document.stream(0x1d, 0x50, &stencils, true));
    // a page shape that uses the master, with two fields: the second one starts at a non-zero offset before its alignment
    let mut header = vec![0xffu8; 32];
    header[2..4].copy_from_slice(&0u16.to_le_bytes());
    header[4..6].copy_from_slice(&1u16.to_le_bytes());
    header[6..8].copy_from_slice(&0u16.to_le_bytes());
    header[8..10].copy_from_slice(&5u16.to_le_bytes());
    let mut shape_transform = cells(&[2.0, 5.0, 2.0, 1.0, 1.0, 0.5, 0.0]);
    shape_transform.extend([0, 0]);
    // one holder with the second field behind two bytes of padding, as a real file stores it
    let mut two_fields_data = vec![0u8; 4];
    let mut entries = Vec::new();
    entries.push((0xa1u16, two_fields_data.len() as u16));
    two_fields_data.extend([0, 0, 0, 0xe8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    entries.push((0xa1u16, two_fields_data.len() as u16));
    two_fields_data.extend([0, 0]);
    two_fields_data.extend([0, 0, 0, 0xe8, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let at = two_fields_data.len() as u16;
    for (kind, offset) in entries {
        two_fields_data.extend(kind.to_le_bytes());
        two_fields_data.extend(offset.to_le_bytes());
    }
    two_fields_data.extend(2u16.to_le_bytes());
    two_fields_data.extend(at.to_le_bytes());
    let text = [&[0u8; 8][..], b"Left \x1e  %\nRight \x1e  $\0"].concat();
    let shape_text = text_transform_5(&[30.0, 12.0, 58.5, 6.4, 29.25, -1.333333333, 0.0], &[]);
    let shape = record_5(0x48, 1, &header);
    let holder = holder_5(0x68, &[(0x9b, 0, shape_transform), (0x9c, 3, shape_text)]);
    let name_rows = [record_5(0x2d, 0, b"one\0"), record_5(0x2d, 1, b"two\0")].concat();
    let fields = record_5(0x66, u16::MAX, &two_fields_data);
    let page = [record_5(0x46, 0, &[0xff; 32]), shape, holder, name_rows, fields, record_5(0x0e, 1, &text)].concat();
    let page = short(document.stream(0x15, 0xd0, &page, true));
    let pages = pointers_5(0x10, &[page]);
    let pages = short(document.stream(0x27, 0x50, &pages, true));
    let trailer = pointers_5(0x88, &[stencils, pages]);
    let trailer = short(document.stream(0x14, 0x50, &trailer, true));
    document.bytes[0x24..0x24 + 16].copy_from_slice(&trailer);
    let (package, _) = converted(&compound(document.bytes));
    let master_xml = package.text("visio/masters/master1.xml").unwrap();
    assert!(master_xml.contains("N='FillPattern' V='2'"), "{master_xml}");
    assert!(master_xml.contains("N='FillForegnd' V='#008000'") && master_xml.contains("N='FillBkgnd' V='#ffffff'"), "{master_xml}");
    for expected in ["N='TxtWidth'", "F='TEXTWIDTH(TheText)'", "F='TEXTHEIGHT(TheText,TxtWidth)'", "F='TxtWidth*0.5'"] {
        assert!(master_xml.contains(expected), "no {expected} in {master_xml}");
    }
    let page_xml = package.text("visio/pages/page1.xml").unwrap();
    assert!(page_xml.contains("<Shape ID='1' Type='Shape' Master='0'>"), "{page_xml}");
    assert!(!page_xml.contains("MasterShape"), "{page_xml}");
    for expected in [
        "N='TxtWidth' V='58.5' F='Inh'", "N='TxtHeight' V='6.4' F='Inh'", "N='TxtLocPinX' V='29.25' F='Inh'",
        "N='Value' V='one' U='STR'", "N='Value' V='two' U='STR'", "N='Format' V='esc(0)' U='STR'",
        "Left <fld IX='0'>one</fld>", "Right <fld IX='1'>two</fld>",
    ] {
        assert!(page_xml.contains(expected), "no {expected} in {page_xml}");
    }
    assert!(!page_xml.contains("%") && !page_xml.contains("$"), "{page_xml}");
}

#[test]
fn a_version_5_master_is_called_by_its_name() {
    let mut document = Document { bytes: vec![0; 0x40] };
    document.bytes[..20].copy_from_slice(b"Visio (TM) Drawing\r\n");
    document.bytes[0x1a] = 5;
    let short = |pointer: Vec<u8>| [&pointer[0..2], &pointer[16..18], &pointer[4..8], &pointer[8..16]].concat();
    // three places: a name, a free place, the name the master uses
    // a compressed stream starts with four bytes that are not part of the content
    let mut names: Vec<u8> = [[0u8; 4], 3u32.to_le_bytes()].concat();
    names.extend(b"\x01\x00Page-1\x00\x00\x00\x00");
    names.extend([0, 0, b'F', b'W']);
    names.extend(b"\x01\x00Router\x00\x00\x00\x00");
    let names = short(document.stream(0x32, 0x40, &names, true));
    // one pair: name number 2 belongs to element 0
    let pairs: Vec<u8> = [0u16, 0, 1, 2, 0].iter().flat_map(|word| word.to_le_bytes()).collect();
    let pairs = short(document.stream(0xc9, 0x40, &pairs, true));
    let mut header = vec![0xffu8; 32];
    header[2..4].copy_from_slice(&0u16.to_le_bytes());
    let shape: Vec<u8> = [&0x48u16.to_le_bytes()[..], &1u16.to_le_bytes(), &[0, 0x54, 0, 0], &32u32.to_le_bytes(), &header].concat();
    let shape = short(document.stream(0x48, 0xd0, &shape, true));
    let master = pointers_5(0x3c, &[shape]);
    let master = short(document.stream(0x1e, 0x50, &master, true));
    let stencils = pointers_5(0x24, &[master, pairs]);
    let stencils = short(document.stream(0x1d, 0x50, &stencils, true));
    let trailer = pointers_5(0x88, &[stencils, vec![0; 16], names]);
    let trailer = short(document.stream(0x14, 0x50, &trailer, true));
    document.bytes[0x24..0x24 + 16].copy_from_slice(&trailer);
    let (package, _) = converted(&compound(document.bytes));
    let masters = package.text("visio/masters/masters.xml").unwrap();
    assert!(masters.contains("Router"), "{masters}");
}

#[test]
fn damaged_version_5_drawings_never_panic() {
    let original = binary_5();
    let mut rng = Rng::new(seed() ^ 0x5e5);
    let mut sweep = Sweep::new("legacy version 5");
    for n in 0..1000 * scale() {
        let mut bytes = original.clone();
        for _ in 0..1 + rng.below(3) {
            mutate_bytes(&mut rng, &mut bytes);
        }
        sweep.run(&format!("#{n}"), bytes, |bytes| {
            if let Ok(converted) = legacy::convert(bytes) {
                if let Ok(package) = Package::from_bytes(&converted.vsdx) {
                    let _ = import_document(&package);
                }
            }
        });
    }
    sweep.finish();
}

#[test]
fn an_unreadable_binary_version_is_refused_by_name() {
    let error = legacy::convert(&binary(5)).unwrap_err().to_string();
    assert!(error.contains("version 5"), "{error}");
}

#[test]
fn an_xml_drawing_becomes_a_package_with_colours_fonts_formulas_and_text() {
    assert_eq!(legacy::detect(XML.as_bytes()), Some(legacy::LegacyKind::Xml));
    let (package, notes) = converted(XML.as_bytes());
    let page_xml = package.text("visio/pages/page1.xml").unwrap();
    // table numbers become what .vsdx writes, formulas stay, and the reference to a master that is not there goes
    assert!(page_xml.contains("N='FillForegnd' V='#ff0000'"), "{page_xml}");
    assert!(page_xml.contains("N='Font' V='Example Sans'"), "{page_xml}");
    assert!(page_xml.contains("F='Width*0.5'"), "{page_xml}");
    assert!(!page_xml.contains("MasterShape"), "{page_xml}");
    assert!(!notes.is_empty());
    let document = import_document(&package).unwrap();
    assert_eq!(document.pages[0].shapes[0].label, "Hello world");
}

#[test]
fn an_xml_drawing_without_a_namespace_opens_too() {
    let plain = XML.replace(" xmlns=\"http://schemas.microsoft.com/visio/2003/core\"", " xml:space=\"preserve\"");
    let commented = plain.replace("<VisioDocument", "<!-- written by another program -->\n<VisioDocument");
    for xml in [plain, commented] {
        assert_eq!(legacy::detect(xml.as_bytes()), Some(legacy::LegacyKind::Xml), "{xml}");
        let (package, _) = converted(xml.as_bytes());
        assert_eq!(import_document(&package).unwrap().pages[0].shapes[0].label, "Hello world");
    }
}

#[test]
fn other_files_are_not_taken_for_old_drawings() {
    let other_namespace = b"<VisioDocument xmlns='http://schemas.microsoft.com/office/visio/2012/main'><Pages/></VisioDocument>";
    let inside = b"<notes><VisioDocument><Pages/></VisioDocument></notes>";
    for bytes in [&b""[..], b"PK\x03\x04", b"<mxfile></mxfile>", b"<VisioDocument/>", other_namespace, inside, b"<VisioDocumentation></VisioDocumentation>"] {
        assert_eq!(legacy::detect(bytes), None, "{bytes:?}");
    }
}

#[test]
fn damaged_old_drawings_never_panic() {
    let seeds = [("binary", binary_with(11, &glued_line())), ("xml", XML.as_bytes().to_vec())];
    let mut rng = Rng::new(seed() ^ 0x1e6);
    let mut sweep = Sweep::new("legacy");
    for n in 0..1500 * scale() {
        let (name, original) = rng.pick(&seeds).clone();
        let mut bytes = original;
        for _ in 0..1 + rng.below(3) {
            mutate_bytes(&mut rng, &mut bytes);
        }
        sweep.run(&format!("#{n} {name}"), bytes, |bytes| {
            if let Ok(converted) = legacy::convert(bytes) {
                if let Ok(package) = Package::from_bytes(&converted.vsdx) {
                    let _ = import_document(&package);
                }
            }
        });
    }
    sweep.finish();
}
