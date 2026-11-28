//! Opening a `.vsdx` reads a ZIP from anyone: a file that lies about its parts is refused. The archives here are built by the test (with
//! the `zip` crate, then patched by hand), not taken from a drawing.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::Package;

/// A ZIP of `parts`, each deflated.
fn archive(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in parts {
        out.start_file(*name, options).unwrap();
        out.write_all(data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The error of opening `zip`; a package that opens fails the test without printing its bytes.
fn refusal(zip: &[u8], why: &str) -> String {
    match Package::from_bytes(zip) {
        Ok(package) => panic!("{why}: the archive opened with {} part(s)", package.entry_count()),
        Err(error) => error.to_string(),
    }
}

/// Every position of `needle` in `bytes`.
fn positions(bytes: &[u8], needle: &[u8]) -> Vec<usize> {
    (0..=bytes.len().saturating_sub(needle.len())).filter(|&at| bytes[at..].starts_with(needle)).collect()
}

#[test]
fn a_plain_archive_opens() {
    let package = Package::from_bytes(&archive(&[("visio/document.xml", b"<VisioDocument/>"), ("[Content_Types].xml", b"<Types/>")])).unwrap();
    assert_eq!(package.entry_count(), 2);
}

// `zip` refused this before craft-zip too; the test keeps it refused, and the message now names the part.
#[test]
fn a_part_that_inflates_past_the_size_it_declares_is_refused() {
    let data = vec![b'x'; 64 * 1024];
    let mut zip = archive(&[("visio/document.xml", &data)]);
    // the uncompressed size sits 22 bytes into the local header (at the start) and 24 into the central one; declare 16 bytes in both
    let real = (data.len() as u32).to_le_bytes();
    let central = positions(&zip, b"PK\x01\x02");
    assert!(zip.starts_with(b"PK\x03\x04") && central.len() == 1, "one part");
    for at in [22, central[0] + 24] {
        assert_eq!(zip[at..at + 4], real, "the size field at {at}");
        zip[at..at + 4].copy_from_slice(&16u32.to_le_bytes());
    }
    let error = refusal(&zip, "the part says 16 bytes and holds 64 KiB");
    assert!(error.contains("visio/document.xml"), "the message names the part: {error}");
}

#[test]
fn two_parts_with_one_name_are_refused() {
    let mut zip = archive(&[("visio/a.xml", b"<one/>"), ("visio/b.xml", b"<two/>")]);
    // rename the second part to the first one's name, in its local and its central header
    let at = positions(&zip, b"visio/b.xml");
    assert_eq!(at.len(), 2);
    for at in at {
        zip[at..at + 11].copy_from_slice(b"visio/a.xml");
    }
    let error = refusal(&zip, "which of the two is the part is not knowable");
    assert!(error.contains("same name"), "{error}");
}

#[test]
fn an_archive_that_declares_millions_of_entries_is_refused_before_they_are_read() {
    // one empty part listed a million times: indexed as is, it would open as a package of one part
    let zip = craft_zip::zip64_entry_count_sample(1_000_000);
    let error = refusal(&zip, "far more entries than a drawing has");
    assert!(error.contains("entries"), "{error}");
}
