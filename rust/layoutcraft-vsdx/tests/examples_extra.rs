#![cfg(private_fixtures)] // reads the private test corpus (docs/38-private-fixtures.md)
use std::f64::consts::PI;
use std::path::PathBuf;
use layoutcraft_vsdx::{import_document, Package};

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("examples")
        .join(name)
}

#[test]
fn floor_plan_uses_drawing_scale_and_space_fields() {
    let package = Package::open(example("drawings/building/Simple.Rectangular.Room.Visio.Floor.Plan.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let page = &document.pages[0];
    assert!((page.scale - 1.0 / 48.0).abs() < 1e-6);
    let room = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("1"))
        .expect("room");
    assert!(!room.parts.is_empty(), "room walls");
    let space = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("157"))
        .expect("space");
    assert!(space.label.contains("Master Bedroom"));
    assert!(space.label.contains("551 sq. ft."));
    let part = &space.parts[0];
    let pattern = part.fill_pattern.as_ref().expect("hatch pattern");
    assert_eq!(pattern.kind, 2);
    assert_eq!(pattern.fore, "#008000");
    assert!(part.fill_opacity.is_some_and(|opacity| opacity < 0.5));
}

#[test]
fn org_chart_pictures_use_master_relative_media() {
    let package = Package::open(example("drawings/organization/Visio.Org.Chart.Diagram.Sample.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    assert_eq!(document.media.len(), 6);
    let images = document.pages[0]
        .shapes
        .iter()
        .filter(|shape| shape.image.is_some())
        .count();
    assert_eq!(images, 10);
    assert!(document.pages[0]
        .shapes
        .iter()
        .filter_map(|shape| shape.image.as_ref())
        .any(|image| image.name.as_deref() == Some("image1.jpeg")));
}

#[test]
fn network_stencils_hide_background_boxes_and_keep_style_gradient_fills() {
    // ImageNode/network stencils draw a full-box child from an
    // ImageNodeBackground style (LineColorTrans/FillForegndTrans = 100%).
    // It must stay invisible instead of outlining every device.
    let package = Package::open(example("drawings/network/computer-network.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let icon = document.pages[0]
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("2"))
        .expect("image node");
    assert!(
        icon.parts.iter().any(|part| part
            .fill_opacity
            .is_some_and(|opacity| opacity <= 0.001)
            && part.stroke_width.unwrap_or(0.0) == 0.0),
        "ImageNode background box should be transparent"
    );
    assert!(
        !icon.parts.iter().any(|part| part.stroke.as_deref()
            == Some("#000000")
            && part.stroke_width.unwrap_or(0.0) > 0.0),
        "stencil box outline is still visible"
    );

    // The Ethernet bus takes its gradient colours from the FillStyle's
    // FillGradient section; the shape rows only carry stop positions.
    let package = Package::open(example("drawings/network/Network Diagram_start.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let bus = document.pages[0]
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("5"))
        .expect("Ethernet bus");
    let gradient = bus
        .parts
        .iter()
        .find_map(|part| part.fill_gradient.as_ref())
        .expect("Ethernet bus gradient");
    let stops = gradient
        .get("stops")
        .and_then(|value| value.as_array())
        .expect("gradient stops");
    assert!(stops.len() >= 2);
    assert!(stops
        .iter()
        .any(|stop| stop.get("color").and_then(|color| color.as_str()) == Some("#4e8ec2")));
}

#[test]
fn electrical_stencils_keep_labels_upright_and_hide_variant_arms() {
    let package = Package::open(example("templates/Base Electrical.vstx")).unwrap();
    let document = import_document(&package).unwrap();
    let page = &document.pages[0];

    // Resistor instances are rotated 90 degrees but set TxtAngle = -Angle, so
    // the label must stay upright. Hidden SubType/Form arms must not draw.
    let resistor = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("20"))
        .expect("resistor");
    assert_eq!(resistor.parts.len(), 2, "hidden resistor arms drew");
    let text_rot = resistor.text_rot.expect("resistor TxtAngle");
    assert!(
        (resistor.rot * PI / 180.0 + text_rot).abs() < 1e-6,
        "resistor label is not upright"
    );

    // The fixed capacitor must not draw the variable-capacitor arrow arm.
    let capacitor = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("35"))
        .expect("capacitor");
    assert_eq!(capacitor.parts.len(), 4, "variable-capacitor arm drew");

    // The AC source triangle appears only when User.AT is set (it is 0 here).
    let ac = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("36"))
        .expect("AC source");
    assert_eq!(ac.parts.len(), 5, "AC variant triangle drew");

    // A connector glued to the rotated resistor must attach at its pin, not
    // at a doubly-rotated point.
    let connector = page
        .connectors
        .iter()
        .find(|connector| connector.visio_id.as_deref() == Some("140"))
        .expect("connector");
    let local = connector.from.local.as_ref().expect("glue local");
    assert!((local.get("y").and_then(|value| value.as_f64()).unwrap() - 0.4975).abs() < 1e-3);
}

#[test]
fn relative_elliptical_arcs_keep_stencil_glyphs() {
    let package = Package::open(example("drawings/cloud/Dev-Test-Deployment for PaaS.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let database = document.pages[0]
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("1723"))
        .expect("SQL database");
    // The "SQL" glyphs are RelEllipticalArcTo-heavy; the largest part is the
    // letter geometry. Before relative-arc support it collapsed to ~22 points.
    let glyph = database
        .parts
        .iter()
        .max_by_key(|part| part.d.len())
        .expect("SQL glyph part");
    assert!(
        glyph.d.matches('L').count() > 500,
        "relative elliptical arcs were dropped: {}",
        glyph.d.len()
    );
}

#[test]
fn uml_state_stencil_uses_theme_colours_rounded_frame_and_arrows() {
    let package = Package::open(example("drawings/software/UML State - ATM.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let page = &document.pages[0];

    let state = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("3"))
        .expect("state");
    // QuickStyleLineColor 102 resolves through the Visio variation palette.
    assert_eq!(state.stroke.as_deref(), Some("#73ae42"));
    assert!(
        state.rounding.is_some_and(|radius| radius > 5.0),
        "state frame should carry its Rounding radius"
    );
    let title = state
        .sub_texts
        .iter()
        .find(|text| text.text == "Idle")
        .expect("state title");
    assert_eq!(title.color, "#feffff");

    let detailed = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("49"))
        .expect("state with behaviour");
    let body = detailed
        .sub_texts
        .iter()
        .find(|text| text.text.contains("cardSubmitted"))
        .expect("behaviour text");
    assert_eq!(body.color, "#73ae42");

    // The Connector StyleSheet's themed EndArrow resolves to a filled arrow.
    let connector = page
        .connectors
        .iter()
        .find(|connector| connector.visio_id.as_deref() == Some("29"))
        .expect("connector");
    assert_eq!(connector.arrow_end.as_deref(), Some("filled"));
}

#[test]
fn sdl_final_state_draws_line_details_above_the_fill() {
    let package = Package::open(example("drawings/process/SDL Game Process.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let final_state = document.pages[0]
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("12"))
        .expect("final state");
    // Visio paints the filled circle first and the X detail on top.
    assert!(final_state
        .parts
        .iter()
        .any(|part| part.fill.as_deref() == Some("#d8cbb3")));
    let last = final_state.parts.last().expect("detail part");
    assert_eq!(last.fill.as_deref(), Some("none"));
    assert_eq!(last.stroke.as_deref(), Some("#316176"));
}

#[test]
fn empty_template_pages_expose_page_dimensions() {
    let package = Package::open(example("templates/Schedule.vstx")).unwrap();
    let pages = package.pages().unwrap();
    assert_eq!(pages.len(), 1);
    assert!(pages[0].width.is_some_and(|width| width > 10.0));
    assert!(pages[0].height.is_some_and(|height| height > 7.0));
    let document = import_document(&package).unwrap();
    assert!(document.pages[0].shapes.is_empty());
    assert!(document.pages[0].connectors.is_empty());
}

#[test]
fn background_pages_are_not_shown_as_drawing_pages() {
    let package = Package::open(example("drawings/network/Network Diagram_start.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    assert_eq!(document.pages.len(), 3);
    assert_eq!(document.pages[0].name, "Topology");
    assert!(document
        .pages
        .iter()
        .all(|page| !page.name.starts_with("VBackground")));
}

#[test]
fn network_image_nodes_center_their_geometry_and_labels() {
    let package = Package::open(example("drawings/network/computer-network.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let page = &document.pages[0];
    let icon = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("2"))
        .expect("image node");
    assert!(!icon.parts.is_empty());
    let path = &icon.parts[0].d;
    assert!(
        !path.contains("-32.5"),
        "centre-based geometry was not offset: {path}"
    );
    let label = page
        .shapes
        .iter()
        .find(|shape| shape.visio_id.as_deref() == Some("21"))
        .expect("default label");
    assert_eq!(label.label, "oschi");
    assert_eq!(label.fill.as_deref(), Some("none"));
    assert!(label.parts.is_empty());
}

/// A message connector whose text is a field takes the result stored in its own Field row for its label, and the label sits beside the line
/// (not on it): Visio draws "Sequence: Message" above the arrow.
#[test]
fn a_connector_whose_text_is_a_field_keeps_its_label() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus/ucmnme-masters.vsdx");
    let document = import_document(&Package::open(&source).unwrap()).unwrap();
    let connector = &document.pages[2].connectors[0];
    assert_eq!(connector.label, "Sequence: Message");
    let point = connector.label_point.as_ref().expect("a place for the label");
    let (from_y, label_y) = (connector.from.point.as_ref().unwrap()["y"].as_f64().unwrap(), point["y"].as_f64().unwrap());
    assert!(label_y < from_y, "the label is above the line: {label_y} against {from_y}");
}

/// A line a converter wrote (Lucidchart) stores its path and leaves BeginX/EndX at another place: Visio draws the stored path. The first
/// line of the patient check-in drawing is the vertical line from the first box down to the first decision, not an elbow from the box's side.
#[test]
fn a_connector_with_a_stored_path_and_stale_ends_is_drawn_along_the_path() {
    let package = Package::open(example("drawings/process/patient-check-in.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    let connector = document.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some("11")).expect("the first line");
    let x = |end: &layoutcraft_model::Endpoint| end.point.as_ref().unwrap()["x"].as_f64().unwrap();
    assert!((x(&connector.from) - x(&connector.to)).abs() < 1.0, "vertical: {} against {}", x(&connector.from), x(&connector.to));
    assert_eq!(connector.route, "straight");
}

/// The title block of the background page (a group of a master) paints its title in its body, with the page's text: the member that holds
/// the same text is flagged, so the scene does not draw it a second time, and it keeps its text in the model. The page number follows the page.
#[test]
fn a_title_block_on_a_background_page_paints_its_title_once_and_numbers_the_page() {
    let package = Package::open(example("drawings/network/Network Diagram_start.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    for (index, page) in document.pages.iter().enumerate() {
        let titles: Vec<_> = page.shapes.iter().filter(|shape| shape.label.trim() == "Contoso, Ltd").collect();
        assert!(!titles.is_empty(), "page {index}: the title is still in the model");
        assert!(titles.iter().all(|shape| shape.text_in_body), "page {index}: the member's copy is painted by the body");
        let number = (index + 1).to_string();
        let numbered = page.shapes.iter().flat_map(|shape| shape.sub_texts.iter()).any(|sub| sub.text.trim() == number);
        assert!(numbered || page.shapes.iter().any(|shape| shape.label.trim() == number), "page {index}: the page number is there");
    }
}

/// A space whose text is made of several fields (its use, a blank line, its area) shows each field's result from the instance in the body; the
/// label gathered from the fields stays in the model but is not drawn a second time.
#[test]
fn a_multi_field_member_text_is_painted_once_with_every_field() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus/bpres-masters.vsdx");
    let document = import_document(&Package::open(&source).unwrap()).unwrap();
    let shape = &document.pages[0].shapes[0];
    assert!(shape.label.contains("Office"), "the label stays: {:?}", shape.label);
    assert!(shape.text_in_body, "the body already draws the text");
    let drawn = shape.sub_texts.iter().find(|sub| sub.text.contains("Office")).expect("the body's text");
    assert!(drawn.text.contains("100 sq ft"), "{:?}", drawn.text);
    assert!(drawn.text.find("Office").unwrap() < drawn.text.find("100 sq ft").unwrap(), "the use comes before the area in {:?}", drawn.text);
}

/// A UML "Dynamic connector" is a group whose members are straight lines: Visio draws it straight between its ends, not as an elbow.
#[test]
fn a_group_connector_is_drawn_straight() {
    let path = example("drawings/software/Basic UML deployment.vsdx");
    if !path.exists() {
        return;
    }
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    let connectors = &document.pages[0].connectors;
    assert!(!connectors.is_empty());
    assert!(connectors.iter().all(|connector| connector.route == "straight"), "{:?}", connectors.iter().map(|c| c.route.clone()).collect::<Vec<_>>());
}

/// The text of a master member takes its underline from the Character style: UML artifact names are underlined, their
/// stereotype lines are not.
#[test]
fn a_member_text_is_underlined_by_its_character_style() {
    let path = example("drawings/software/Basic UML deployment.vsdx");
    if !path.exists() {
        return;
    }
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    let texts: Vec<_> = document.pages[0].shapes.iter().flat_map(|shape| shape.sub_texts.iter()).collect();
    let underlined = |needle: &str| texts.iter().filter(|text| text.text.contains(needle)).map(|text| text.underline).collect::<Vec<_>>();
    assert!(underlined("Number Cruncher").iter().all(|flag| *flag) && !underlined("Number Cruncher").is_empty());
    assert!(underlined("CommandAndControl").iter().all(|flag| *flag) && !underlined("CommandAndControl").is_empty());
    assert!(underlined("Artifact").iter().all(|flag| !*flag) && !underlined("Artifact").is_empty(), "a stereotype line is not underlined");
}

/// A connector whose line is thinner than a pixel keeps that weight (bstorm's association line is a third of a pixel), and one whose end is
/// the dot kind keeps it as a line end (dbidef1x relationships start with a dot): neither is rounded up to a plain one pixel arrow line.
#[test]
fn a_connector_keeps_a_thin_weight_and_a_dot_end() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus");
    let (thin, dot) = (corpus.join("bstorm-masters.vsdx"), corpus.join("dbidef1x-masters.vsdx"));
    if !thin.exists() || !dot.exists() {
        return;
    }
    let document = import_document(&Package::open(thin).unwrap()).unwrap();
    assert!(document.pages[4].connectors.iter().all(|connector| connector.stroke_width.is_some_and(|width| width < 1.0)));
    let document = import_document(&Package::open(dot).unwrap()).unwrap();
    assert!(document.pages[4].connectors.iter().any(|connector| connector.begin_line_end.is_some_and(|end| end.kind == 42)));
}

/// The labels of a connector whose own theme differs from its stencil's are drawn in the colour of that theme (the interface connectors of
/// Basic UML component are Linear, blue), while a message that keeps its master's theme stays black (ucmnme-masters: Visio-checked).
#[test]
fn a_connector_label_takes_the_colour_of_its_own_theme() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus");
    let component = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/software/Basic UML component.vsdx");
    let masters = corpus.join("ucmnme-masters.vsdx");
    if !component.exists() || !masters.exists() {
        return;
    }
    let document = import_document(&Package::open(component).unwrap()).unwrap();
    let labels: Vec<_> = document.pages[0].shapes.iter().filter(|shape| shape.label == "Customer look up").collect();
    assert!(!labels.is_empty() && labels.iter().all(|shape| shape.text_color.as_deref() == Some("#1ba1e2")));
    let document = import_document(&Package::open(masters).unwrap()).unwrap();
    let colours: Vec<_> = document.pages[2].connectors.iter().filter_map(|connector| connector.label_style.as_ref().map(|style| style.color.clone())).collect();
    assert!(colours.iter().all(|colour| colour == "#000000"), "{colours:?}");
}

/// A text angle whose formula the evaluator cannot compute (GRAVITY, on the Required Interface label) keeps the value Visio stored: both
/// "Prodcut accessor" labels of Basic UML component are turned to read upward, not just the one that has a plain value.
#[test]
fn a_text_angle_formula_that_cannot_be_computed_keeps_the_stored_value() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/software/Basic UML component.vsdx");
    if !path.exists() {
        return;
    }
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    let labels: Vec<_> = document.pages[0].shapes.iter().filter(|shape| shape.label == "Prodcut accessor").collect();
    assert_eq!(labels.len(), 2);
    assert!(labels.iter().all(|shape| shape.text_rot.is_some_and(|angle| angle.abs() > 0.1)), "{:?}", labels.iter().map(|s| s.text_rot).collect::<Vec<_>>());
}

/// The component icon of a Component box (a group of three rectangles that is a sub-shape of the master, not a master of its own) is drawn from
/// those rectangles, as parts of its own shape.
#[test]
fn a_member_group_of_a_container_is_drawn_from_its_master_shapes() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/software/Basic UML component.vsdx");
    if !path.exists() {
        return;
    }
    let document = import_document(&Package::open(path).unwrap()).unwrap();
    for icon in ["27", "56", "64"] {
        let shape = document.pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(icon)).unwrap_or_else(|| panic!("no shape {icon}"));
        assert!(shape.parts.len() >= 3, "the icon {icon} draws {} parts", shape.parts.len());
    }
}

/// A master has the name Visio shows (`Name`) next to its universal name (`NameU`): the document's shapes group lists "Provided Interface",
/// not the internal "Required Interface.43" (Basic UML component).
#[test]
fn a_master_keeps_the_name_visio_shows() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/software/Basic UML component.vsdx");
    if !path.exists() {
        return;
    }
    let package = Package::open(path).unwrap();
    let catalog = layoutcraft_vsdx::MasterCatalog::load(&package).unwrap();
    let provided = catalog.masters.values().find(|master| master.name == "Required Interface.43").expect("the master");
    assert_eq!(provided.display_name, "Provided Interface");
}

/// A dropped line master whose height follows its ends (the Dependency of Basic UML component runs from its top left to its bottom right,
/// an L) keeps the vector between its own ends and is centred on the drop point; a level line master stays level.
#[test]
fn a_dropped_line_master_keeps_the_vector_between_its_ends() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/drawings/software/Basic UML component.vsdx");
    if !path.exists() {
        return;
    }
    let package = Package::open(path).unwrap();
    let (bytes, id) = layoutcraft_vsdx::writer::add_master_instance(&package, 0, "11", 4.0, 4.0).unwrap();
    let dropped = Package::from_bytes(&bytes).unwrap();
    let xml = dropped.text("visio/pages/page1.xml").unwrap();
    let at = xml.find(&format!("<Shape ID='{id}'")).expect("the new shape");
    let shape = &xml[at..at + xml[at..].find("</Shape>").unwrap()];
    let cell = |name: &str| -> f64 {
        let key = format!("<Cell N='{name}' V='");
        let start = shape.find(&key).unwrap_or_else(|| panic!("no {name}")) + key.len();
        shape[start..start + shape[start..].find('\'').unwrap()].parse().unwrap()
    };
    let (dx, dy) = (cell("EndX") - cell("BeginX"), cell("EndY") - cell("BeginY"));
    assert!(dx > 0.5 && dy < -0.5, "from the top left down to the right: {dx} {dy}");
    assert!(((cell("BeginX") + cell("EndX")) / 2.0 - 4.0).abs() < 1e-6 && ((cell("BeginY") + cell("EndY")) / 2.0 - 4.0).abs() < 1e-6, "centred on the drop point");
}

#[test]
fn a_themed_swimlane_casts_the_soft_theme_shadow_not_a_hard_one() {
    // the lanes save ShdwPattern as `Inh` with the value 1; their master guards it to 0 when the theme draws the shadow
    let package = Package::open(example("drawings/process/Salesforce.Release.Deployment.Process.in.Agile.diagram.vsdx")).unwrap();
    let document = import_document(&package).unwrap();
    for shape in &document.pages[0].shapes {
        if let Some(shadow) = &shape.shadow {
            assert!(shadow.blur > 0.0, "a hard shadow on a {}x{} shape", shape.w, shape.h);
        }
    }
}
