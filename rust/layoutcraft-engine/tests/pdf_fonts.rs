//! The vector PDF embeds TrueType subsets when the host gives fonts, and writes the standard fonts when it does not. Uses our own public sample drawing
//! (`fixtures/public`) and the open-licence fonts of the web shell (`web/fonts`); a checkout without the fonts skips the test.
use std::collections::HashMap;

use layoutcraft_engine::pdf::HostPicture;
use layoutcraft_engine::ttf::PdfFonts;
use layoutcraft_engine::Engine;

fn fonts() -> Option<PdfFonts> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/fonts");
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{dir}/manifest.json")).ok()?).ok()?;
    let mut files = HashMap::new();
    for entry in manifest["fonts"].as_array()? {
        for file in entry["files"].as_object()?.values().filter_map(|f| f.as_str()) {
            files.insert(file.to_string(), std::fs::read(format!("{dir}/{file}")).ok()?);
        }
    }
    PdfFonts::from_manifest(&manifest, &files)
}

fn sample() -> Engine {
    let mut engine = Engine::new();
    engine.open(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/sources/public-text-and-data.vsdx")).expect("public sample")).expect("opens");
    engine
}

fn count(haystack: &[u8], needle: &str) -> usize {
    haystack.windows(needle.len()).filter(|w| *w == needle.as_bytes()).count()
}

#[test]
fn text_in_a_listed_family_is_embedded_as_a_subset_and_without_fonts_it_is_not() {
    let Some(fonts) = fonts() else { return };
    let engine = sample();
    let plain = engine.export_pdf_with(2.0, "#ffffff", None).expect("pdf");
    let embedded = engine.export_pdf_with(2.0, "#ffffff", Some(fonts)).expect("pdf");
    assert_eq!(plain.embedded_fonts, 0);
    assert_eq!(count(&plain.bytes, "/FontFile2"), 0);
    assert!(embedded.embedded_fonts >= 1, "the sample has text in a family the manifest lists");
    assert_eq!(count(&embedded.bytes, "/FontFile2"), embedded.embedded_fonts, "one font file per embedded font");
    assert_eq!(count(&embedded.bytes, "/Subtype /Type0"), embedded.embedded_fonts);
    assert_eq!(count(&embedded.bytes, "/ToUnicode"), embedded.embedded_fonts, "the text can be copied out of the PDF");
    assert_eq!(embedded.pages, plain.pages);
    // a subset is a few glyphs, not the font: the file stays small
    assert!(embedded.bytes.len() < plain.bytes.len() + 200_000, "{} against {}", embedded.bytes.len(), plain.bytes.len());
}

#[test]
fn an_export_starts_without_the_glyphs_of_the_one_before() {
    let Some(fonts) = fonts() else { return };
    let engine = sample();
    let first = engine.export_pdf_with(2.0, "#ffffff", Some(fonts.clone())).expect("pdf");
    let second = engine.export_pdf_with(2.0, "#ffffff", Some(fonts)).expect("pdf");
    assert_eq!(first.bytes, second.bytes, "the same drawing gives the same file again");
}

#[test]
fn the_paper_colour_is_the_one_given() {
    let engine = sample();
    let white = engine.export_pdf_with(2.0, "#ffffff", None).expect("pdf");
    let yellow = engine.export_pdf_with(2.0, "#ffff00", None).expect("pdf");
    assert!(count(&white.bytes, "q 1 1 1 rg 0 0 ") >= 1 || white.vector_pages == 0);
    assert!(count(&yellow.bytes, "q 1 1 0 rg 0 0 ") >= 1 || yellow.vector_pages == 0);
    assert_ne!(white.bytes, yellow.bytes);
}

#[test]
fn a_page_the_host_pictured_goes_in_as_its_jpeg() {
    // a pattern fill is something the vector converter does not draw
    let mut engine = Engine::new();
    engine.open(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/sources/public-picture.vsdx")).expect("public sample")).expect("opens");
    let own = engine.export_pdf_with(2.0, "#ffffff", None).expect("pdf");
    assert_eq!(own.drawn_pictures, [0], "the sample's page becomes a picture: {:?}", own.fallbacks);
    let jpeg = vec![0xff, 0xd8, 0x12, 0x34, 0x56, 0xff, 0xd9];
    let pictures = HashMap::from([(0, HostPicture { jpeg: jpeg.clone(), pixel_width: 40, pixel_height: 20 })]);
    let given = engine.export_pdf_pictures(2.0, "#ffffff", None, &pictures).expect("pdf");
    assert!(given.drawn_pictures.is_empty());
    assert_eq!(count(&given.bytes, "/Filter /DCTDecode"), 1);
    assert!(given.bytes.windows(jpeg.len()).any(|w| w == jpeg.as_slice()), "the host's JPEG is in the file unchanged");
    let junk = HashMap::from([(0, HostPicture { jpeg: b"not a picture".to_vec(), pixel_width: 40, pixel_height: 20 })]);
    assert!(engine.export_pdf_pictures(2.0, "#ffffff", None, &junk).is_err());
}
