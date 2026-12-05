//! GDI ARC, CHORD and PIE records (the outline of Visio's Cloud stencil is built from them).
use layoutcraft_vsdx::emf::emf_to_svg_at;

const SIGNATURE: u32 = 0x464D_4520;

fn emf_rec(kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut size = 8 + payload.len();
    let pad = (4 - size % 4) % 4;
    size += pad;
    let mut out = Vec::new();
    out.extend(kind.to_le_bytes());
    out.extend((size as u32).to_le_bytes());
    out.extend(payload);
    out.extend(std::iter::repeat(0u8).take(pad));
    out
}

fn header(w: i32, h: i32) -> Vec<u8> {
    let mut p = Vec::new();
    for v in [0, 0, w - 1, h - 1] {
        p.extend(v.to_le_bytes());
    }
    for v in [0, 0, w * 10, h * 10] {
        p.extend(v.to_le_bytes());
    }
    p.extend(SIGNATURE.to_le_bytes());
    p.extend(0x0001_0000u32.to_le_bytes());
    p.extend(0u32.to_le_bytes());
    p.extend(0u32.to_le_bytes());
    p.extend(8u16.to_le_bytes());
    p.extend(0u16.to_le_bytes());
    p.extend([0u8; 12]);
    for v in [w, h, w / 10, h / 10] {
        p.extend(v.to_le_bytes());
    }
    emf_rec(1, &p)
}

fn arc_record(kind: u32) -> Vec<u8> {
    let mut p = Vec::new();
    for v in [0i32, 0, 100, 100, 100, 50, 0, 50] {
        // bounding box, then the start and end points on the rays
        p.extend(v.to_le_bytes());
    }
    emf_rec(kind, &p)
}

fn picture(kind: u32) -> Vec<u8> {
    let mut emf = header(100, 100);
    emf.extend(arc_record(kind));
    emf.extend(emf_rec(14, &[0u8; 12]));
    emf
}

/// The y values of the points of the first path.
fn ys(svg: &str) -> Vec<f64> {
    let d = svg.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
    let numbers: Vec<f64> = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|t| t.parse().ok()).collect();
    numbers.chunks(2).map(|pair| pair[1]).collect()
}

#[test]
fn an_arc_runs_counter_clockwise_from_its_start_to_its_end() {
    // from the right (100, 50) to the left (0, 50) counter-clockwise on screen: over the top half of the ellipse
    let svg = emf_to_svg_at(&picture(45), None).unwrap().svg;
    let ys = ys(&svg);
    assert!(ys.len() > 10, "{svg}");
    assert!(ys.iter().all(|y| *y <= 50.5) && ys.iter().any(|y| *y < 1.0), "{svg}");
    assert!(!svg.contains('Z'), "an arc is open: {svg}");
}

#[test]
fn a_pie_and_a_chord_are_closed_and_the_pie_goes_through_the_centre() {
    let pie = emf_to_svg_at(&picture(47), None).unwrap().svg;
    assert!(pie.contains('Z') && pie.contains("L50.00 50.00"), "{pie}");
    let chord = emf_to_svg_at(&picture(46), None).unwrap().svg;
    assert!(chord.contains('Z'), "{chord}");
}
