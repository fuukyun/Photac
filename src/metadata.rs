use exif::{In, Tag};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Default)]
pub struct ExifInfo {
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub focal_length: Option<String>,
    pub aperture: Option<String>,
    pub shutter_speed: Option<String>,
    pub iso: Option<String>,
    pub date_taken: Option<String>,
    pub exposure_bias: Option<String>,
    pub orientation: u32,
}

impl ExifInfo {
    pub fn has_visible_fields(&self) -> bool {
        self.camera_make.is_some()
            || self.camera_model.is_some()
            || self.lens_model.is_some()
            || self.focal_length.is_some()
            || self.aperture.is_some()
            || self.shutter_speed.is_some()
            || self.iso.is_some()
            || self.date_taken.is_some()
            || self.exposure_bias.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct ImageMetadata {
    pub filename: String,
    pub full_path: PathBuf,
    pub folder: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub modified_timestamp: Option<u64>,
    pub frame_count: usize,
    pub exif: Option<ExifInfo>,
}

impl ImageMetadata {
    pub fn from_path(
        path: &Path,
        format: String,
        width: u32,
        height: u32,
        frame_count: usize,
        exif: Option<ExifInfo>,
    ) -> Self {
        let filename = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let folder = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let (file_size_bytes, modified_timestamp) = match std::fs::metadata(path) {
            Ok(meta) => {
                let ts = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs());
                (meta.len(), ts)
            }
            Err(_) => (0, None),
        };

        Self {
            filename,
            full_path: path.to_path_buf(),
            folder,
            format,
            width,
            height,
            file_size_bytes,
            modified_timestamp,
            frame_count,
            exif,
        }
    }

    pub fn megapixels(&self) -> f64 {
        (self.width as f64 * self.height as f64) / 1_000_000.0
    }

    pub fn formatted_size(&self) -> String {
        format_file_size(self.file_size_bytes)
    }

    pub fn formatted_modified(&self) -> String {
        let Some(secs) = self.modified_timestamp else {
            return "Unknown".to_owned();
        };
        format_unix_timestamp(secs)
    }
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Pure-stdlib UTC date formatter (YYYY-MM-DD HH:MM) to avoid pulling in chrono.
pub fn format_unix_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;

    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{min:02} UTC")
}

pub fn read_exif(path: &Path) -> Option<ExifInfo> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;

    let get_str = |tag: Tag| -> Option<String> {
        let field = exif.get_field(tag, In::PRIMARY)?;
        let val = field.display_value().with_unit(&exif).to_string();
        let trimmed = val.trim().trim_matches('"').trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    };

    let orientation = exif
        .get_field(Tag::Orientation, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(1);

    let info = ExifInfo {
        camera_make: get_str(Tag::Make),
        camera_model: get_str(Tag::Model),
        lens_model: get_str(Tag::LensModel),
        focal_length: get_str(Tag::FocalLength),
        aperture: get_str(Tag::FNumber),
        shutter_speed: get_str(Tag::ExposureTime),
        iso: get_str(Tag::PhotographicSensitivity),
        date_taken: get_str(Tag::DateTimeOriginal).or_else(|| get_str(Tag::DateTime)),
        exposure_bias: get_str(Tag::ExposureBiasValue),
        orientation,
    };

    if info.has_visible_fields() || info.orientation != 1 {
        Some(info)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_file_size() {
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2.0 KB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.00 MB");
    }

    #[test]
    fn test_format_unix_timestamp_epoch() {
        assert_eq!(format_unix_timestamp(0), "1970-01-01 00:00 UTC");
    }

    #[test]
    fn test_read_exif_missing_file_returns_none() {
        assert!(read_exif(Path::new("nonexistent_photac_file.jpg")).is_none());
    }
}
