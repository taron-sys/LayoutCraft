//! A TIFF picture in a drawing is previewed: the renderers get it as PNG, with the size its header gives. A TIFF that cannot be decoded
//! stays marked unsupported. The drawings here are made by this crate: a blank drawing with a PNG inserted, whose picture part is then
//! swapped for a TIFF (the way a drawing that carries a `.tif` part refers to it).
use std::io::{Cursor, Read, Write};

use layoutcraft_vsdx::draw::insert_picture;
use layoutcraft_vsdx::{import_document, media_bytes, write_blank_document, BlankOptions, Package};

/// A 3 x 2 picture with a different colour in every pixel.
fn picture() -> image::RgbaImage {
    image::RgbaImage::from_fn(3, 2, |x, y| image::Rgba([(x * 80) as u8, (y * 120) as u8, 200, 255]))
}

fn encoded(image: &image::RgbaImage, format: image::ImageFormat) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone()).write_to(&mut Cursor::new(&mut out), format).unwrap();
    out
}

/// A drawing whose one picture is the part `visio/media/<name>.tif` holding `tiff`.
fn drawing_with_tiff(tiff: &[u8]) -> Package {
    let options = BlankOptions { width_in: 2.0, height_in: 2.0, metric: false, name: "Page-1".into() };
    let blank = Package::from_reader(Cursor::new(write_blank_document(&options).unwrap())).unwrap();
    let (bytes, _) = insert_picture(&blank, 0, &encoded(&picture(), image::ImageFormat::Png), 0.5, 0.5, 1.0, 1.0).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut swapped = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut name = entry.name().unwrap().to_string();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name.starts_with("visio/media/") && name.ends_with(".png") {
            name = name.replace(".png", ".tif");
            data = tiff.to_vec();
            swapped += 1;
        } else if name.ends_with(".rels") {
            // the target attribute may be quoted either way
            data = String::from_utf8(data).unwrap().replace(".png'", ".tif'").replace(".png\"", ".tif\"").into_bytes();
        } else if name.starts_with("visio/pages/page") {
            data = String::from_utf8(data).unwrap().replace("CompressionType='PNG'", "CompressionType='TIFF'").into_bytes();
        } else if name == "[Content_Types].xml" {
            let text = String::from_utf8(data).unwrap();
            data = text.replacen("<Default ", "<Default Extension=\"tif\" ContentType=\"image/tiff\"/><Default ", 1).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    assert_eq!(swapped, 1, "the inserted picture is one part");
    Package::from_reader(Cursor::new(out.finish().unwrap().into_inner())).unwrap()
}

#[test]
fn a_tiff_picture_is_served_as_png_with_its_size_and_pixels() {
    let package = drawing_with_tiff(&encoded(&picture(), image::ImageFormat::Tiff));
    let document = import_document(&package).unwrap();
    let record = document.media.values().next().expect("a media record");
    assert_eq!(record.ext.as_deref(), Some("tif"));
    assert_eq!(record.unsupported, Some(false), "a TIFF that decodes is previewed");
    assert_eq!((record.width, record.height), (Some(3), Some(2)), "the size from the header");
    let served = media_bytes(&package, record).expect("picture bytes");
    assert!(served.starts_with(b"\x89PNG"), "renderers get PNG, which they can draw");
    assert_eq!(image::load_from_memory(&served).unwrap().to_rgba8(), picture(), "the same pixels");
}

#[test]
fn a_tiff_that_cannot_be_decoded_stays_unsupported() {
    let mut broken = encoded(&picture(), image::ImageFormat::Tiff);
    broken.truncate(12);
    let package = drawing_with_tiff(&broken);
    let document = import_document(&package).unwrap();
    let record = document.media.values().next().expect("a media record");
    assert_eq!(record.unsupported, Some(true), "the renderers show the unsupported placeholder");
}

