//! GPS parsing, image discovery and timestamp helpers.

use std::fs;
use std::path::{Path, PathBuf};

use crate::gexiv2::Metadata;

/// Converts an EXIF rational token (`"48/1"`, `"13.36"`) to a float.
pub fn rational_token_to_double(token: &str) -> Option<f64> {
    match token.find('/') {
        Some(slash) => {
            let numerator = token[..slash].trim().parse::<f64>().ok()?;
            let denominator = token[slash + 1..].trim().parse::<f64>().ok()?;
            if denominator == 0.0 {
                Some(0.0)
            } else {
                Some(numerator / denominator)
            }
        }
        None => token.trim().parse::<f64>().ok(),
    }
}

/// Converts an EXIF GPS value (degrees, minutes, seconds) to decimal degrees.
///
/// `reference` is the optional N/S/E/W reference tag.
pub fn parse_exif_gps_to_decimal(value: &str, reference: Option<&str>) -> Option<f64> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }

    let degrees = rational_token_to_double(parts[0])?;
    let minutes = parts
        .get(1)
        .and_then(|token| rational_token_to_double(token))
        .unwrap_or(0.0);
    let seconds = parts
        .get(2)
        .and_then(|token| rational_token_to_double(token))
        .unwrap_or(0.0);

    let mut decimal = degrees + minutes / 60.0 + seconds / 3600.0;

    if let Some(reference) = reference {
        if let Some(first) = reference.chars().next() {
            if first.eq_ignore_ascii_case(&'S') || first.eq_ignore_ascii_case(&'W') {
                decimal = -decimal;
            }
        }
    }

    Some(decimal)
}

/// Returns whether the path has a supported image extension.
pub fn is_image_file(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(
        extension.to_lowercase().as_str(),
        "jpg" | "jpeg" | "tif" | "tiff" | "png"
    )
}

/// Collects image files from a folder.
pub fn collect_images(folder: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if recursive {
        collect_recursive(folder, &mut files);
    } else if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && is_image_file(&path) {
                files.push(path);
            }
        }
    }
    files
}

fn collect_recursive(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(file_type) if file_type.is_dir() => collect_recursive(&path, files),
            Ok(file_type) if file_type.is_file() && is_image_file(&path) => files.push(path),
            _ => {}
        }
    }
}

/// Determines a rename timestamp from GPS date/time, EXIF date or file mtime.
pub fn get_image_timestamp(path: &Path, metadata: &Metadata) -> Result<String, String> {
    // 1. GPS date and time.
    if metadata.has_tag("Exif.GPSInfo.GPSDateStamp")
        && metadata.has_tag("Exif.GPSInfo.GPSTimeStamp")
    {
        let date = metadata
            .get_tag_string("Exif.GPSInfo.GPSDateStamp")
            .unwrap_or_default()
            .replace(':', "-");
        let time = metadata
            .get_tag_string("Exif.GPSInfo.GPSTimeStamp")
            .unwrap_or_default();

        let parts: Vec<&str> = time.split_whitespace().collect();
        if parts.len() >= 3 {
            let hours = rational_token_to_double(parts[0]).unwrap_or(0.0) as i64;
            let minutes = rational_token_to_double(parts[1]).unwrap_or(0.0) as i64;
            let seconds = rational_token_to_double(parts[2]).unwrap_or(0.0) as i64;
            return Ok(format!("{date}_{hours:02}{minutes:02}{seconds:02}"));
        }
    }

    // 2. Exif.Photo.DateTimeOriginal.
    if let Ok(timestamp) = metadata.get_tag_string("Exif.Photo.DateTimeOriginal") {
        if let (Some(date), Some(hours), Some(minutes), Some(seconds)) = (
            timestamp.get(0..10),
            timestamp.get(11..13),
            timestamp.get(14..16),
            timestamp.get(17..19),
        ) {
            return Ok(format!(
                "{}_{}{}{}",
                date.replace(':', "-"),
                hours,
                minutes,
                seconds
            ));
        }
    }

    // 3. File modification time (UTC, like the original gmtime based code).
    let modified = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map_err(|error| error.to_string())?;
    let datetime: chrono::DateTime<chrono::Utc> = modified.into();
    Ok(datetime.format("%Y-%m-%d_%H%M%S").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rational_tokens() {
        assert_eq!(rational_token_to_double("48/1"), Some(48.0));
        assert_eq!(rational_token_to_double("1336/100"), Some(13.36));
        assert_eq!(rational_token_to_double("5"), Some(5.0));
        assert_eq!(rational_token_to_double("0/0"), Some(0.0));
        assert_eq!(rational_token_to_double("nope"), None);
    }

    #[test]
    fn parses_gps_coordinates() {
        let latitude = parse_exif_gps_to_decimal("48/1 8/1 1336/100", Some("N")).expect("latitude");
        assert!((latitude - 48.137_044_444_444_44).abs() < 1e-9);

        let south = parse_exif_gps_to_decimal("48/1 8/1 1336/100", Some("S")).expect("south");
        assert!(south < 0.0);

        let west = parse_exif_gps_to_decimal("11/1 34/1 3404/100", Some("W")).expect("west");
        assert!(west < 0.0);

        assert_eq!(parse_exif_gps_to_decimal("", None), None);
        assert_eq!(
            parse_exif_gps_to_decimal("48/1 8/1 1336/100", None),
            Some(48.137_044_444_444_44)
        );
    }

    #[test]
    fn detects_image_files() {
        assert!(is_image_file(Path::new("a.JPG")));
        assert!(is_image_file(Path::new("a.jpeg")));
        assert!(is_image_file(Path::new("a.TIFF")));
        assert!(is_image_file(Path::new("a.png")));
        assert!(!is_image_file(Path::new("a.txt")));
        assert!(!is_image_file(Path::new("a")));
    }

    #[test]
    fn collects_images_recursively() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(directory.path().join("a.jpg"), b"x").unwrap();
        std::fs::write(nested.join("b.png"), b"x").unwrap();
        std::fs::write(nested.join("c.txt"), b"x").unwrap();

        let flat = collect_images(directory.path(), false);
        assert_eq!(flat.len(), 1);

        let recursive = collect_images(directory.path(), true);
        assert_eq!(recursive.len(), 2);
    }
}
