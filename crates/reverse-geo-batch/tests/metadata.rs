//! Metadata round-trip tests for the gexiv2 wrapper.

use std::sync::Once;

use reverse_geo_batch::geo::get_image_timestamp;
use reverse_geo_batch::gexiv2::{self, Metadata};

// 1x1 PNG.
const MINIPNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0,
    0, 0, 58, 126, 155, 85, 0, 0, 0, 10, 73, 68, 65, 84, 8, 215, 99, 248, 15, 0, 1, 1, 1, 0, 27,
    182, 238, 86, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

static INIT: Once = Once::new();

fn initialize() {
    INIT.call_once(|| {
        let _ = gexiv2::initialize();
    });
}

#[test]
fn writes_and_reads_all_supported_metadata() {
    initialize();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("photo.png");
    std::fs::write(&path, MINIPNG).unwrap();

    {
        let metadata = Metadata::open(&path).unwrap();
        metadata
            .set_tag_string("Xmp.dc.title", "lang=\"x-default\" Hello World")
            .unwrap();

        for (tag, value) in [
            ("Xmp.dc.AddressEnglish", "Marienplatz"),
            ("Xmp.dc.AddressLocal", "Marienplatz"),
            ("Xmp.dc.CountryCode", "DE"),
            ("Xmp.photoshop.Country", "Germany"),
            ("Xmp.photoshop.CountryCode", "DE"),
            ("Xmp.photoshop.State", "Bavaria"),
            ("Xmp.photoshop.City", "Munich"),
            ("Xmp.photoshop.Cca2", "DE"),
            ("Xmp.photoshop.Cca3", "DEU"),
            ("Xmp.photoshop.Capital", "Berlin"),
            ("Xmp.photoshop.Continent", "Europe"),
            ("Xmp.photoshop.Timezone", "Europe/Berlin"),
            ("Xmp.plus.CopyrightOwner", "Robert"),
            ("Iptc.Application2.CountryName", "Germany"),
            ("Iptc.Application2.ProvinceState", "Bavaria"),
            ("Iptc.Application2.City", "Munich"),
            ("Iptc.Application2.CountryCode", "DE"),
            ("Iptc.Application2.Copyright", "Robert"),
            ("Exif.Image.Copyright", "Robert"),
            ("Exif.Photo.DateTimeOriginal", "2026:12:03 10:20:30"),
        ] {
            metadata
                .set_tag_string(tag, value)
                .unwrap_or_else(|error| panic!("setting {tag} failed: {error}"));
        }

        metadata.save_to_file(&path).unwrap();
    }

    let metadata = Metadata::open(&path).unwrap();

    assert_eq!(
        metadata.get_tag_string("Xmp.dc.AddressEnglish").unwrap(),
        "Marienplatz"
    );
    assert_eq!(
        metadata.get_tag_string("Xmp.photoshop.Country").unwrap(),
        "Germany"
    );
    assert_eq!(metadata.get_tag_string("Xmp.photoshop.Cca2").unwrap(), "DE");
    assert_eq!(
        metadata.get_tag_string("Xmp.photoshop.Timezone").unwrap(),
        "Europe/Berlin"
    );
    assert_eq!(
        metadata
            .get_tag_string("Iptc.Application2.CountryName")
            .unwrap(),
        "Germany"
    );
    assert_eq!(
        metadata
            .get_tag_string("Iptc.Application2.ProvinceState")
            .unwrap(),
        "Bavaria"
    );
    assert_eq!(
        metadata.get_tag_string("Iptc.Application2.City").unwrap(),
        "Munich"
    );
    assert_eq!(
        metadata.get_tag_string("Exif.Image.Copyright").unwrap(),
        "Robert"
    );
    assert!(metadata
        .get_tag_string("Xmp.dc.title")
        .unwrap()
        .contains("Hello World"));

    assert_eq!(
        get_image_timestamp(&path, &metadata).unwrap(),
        "2026-12-03_102030"
    );
}

#[test]
fn missing_tags_return_errors() {
    initialize();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("plain.png");
    std::fs::write(&path, MINIPNG).unwrap();

    let metadata = Metadata::open(&path).unwrap();
    assert!(!metadata.has_tag("Exif.GPSInfo.GPSLatitude"));
    assert!(metadata.get_tag_string("Exif.GPSInfo.GPSLatitude").is_err());
}
