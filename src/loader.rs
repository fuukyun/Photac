use crate::metadata::{read_exif, ImageMetadata};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, ImageFormat, ImageReader};
use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico", "gif",
];

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

/// Windows Explorer-style natural filename comparison (e.g. `img2.png` < `img10.png`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    while let (Some(&ac), Some(&bc)) = (ai.peek(), bi.peek()) {
        if ac.is_ascii_digit() && bc.is_ascii_digit() {
            let mut a_num = String::new();
            while let Some(&c) = ai.peek() {
                if c.is_ascii_digit() {
                    a_num.push(c);
                    ai.next();
                } else {
                    break;
                }
            }
            let mut b_num = String::new();
            while let Some(&c) = bi.peek() {
                if c.is_ascii_digit() {
                    b_num.push(c);
                    bi.next();
                } else {
                    break;
                }
            }

            let a_trimmed = a_num.trim_start_matches('0');
            let b_trimmed = b_num.trim_start_matches('0');

            let ord = a_trimmed
                .len()
                .cmp(&b_trimmed.len())
                .then_with(|| a_trimmed.cmp(b_trimmed))
                .then_with(|| a_num.len().cmp(&b_num.len()));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let al = ac.to_lowercase().next().unwrap_or(ac);
            let bl = bc.to_lowercase().next().unwrap_or(bc);
            let ord = al.cmp(&bl);
            if ord != Ordering::Equal {
                return ord;
            }
            ai.next();
            bi.next();
        }
    }

    ai.peek()
        .is_some()
        .cmp(&bi.peek().is_some())
        .then_with(|| a.cmp(b))
}

#[derive(Debug, Clone, Default)]
pub struct FolderIndex {
    pub files: Vec<PathBuf>,
    pub current: Option<usize>,
}

impl FolderIndex {
    pub fn from_path(target: &Path) -> Self {
        let (dir, selected_file) = if target.is_dir() {
            (target.to_path_buf(), None)
        } else {
            let parent = target
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            (parent, Some(target.to_path_buf()))
        };

        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && is_supported_image(path))
            .collect();

        files.sort_by(|a, b| {
            let an = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
            natural_cmp(an, bn)
        });

        let current = if let Some(ref sel) = selected_file {
            let canon_sel = std::fs::canonicalize(sel).unwrap_or_else(|_| sel.clone());
            files
                .iter()
                .position(|p| {
                    p == sel
                        || std::fs::canonicalize(p)
                            .map(|c| c == canon_sel)
                            .unwrap_or(false)
                })
                .or_else(|| {
                    if sel.is_file() {
                        // Even if extension wasn't in folder scan, add it directly
                        files.push(sel.clone());
                        Some(files.len() - 1)
                    } else if !files.is_empty() {
                        Some(0)
                    } else {
                        None
                    }
                })
        } else if !files.is_empty() {
            Some(0)
        } else {
            None
        };

        Self { files, current }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.current
            .and_then(|idx| self.files.get(idx))
            .map(PathBuf::as_path)
    }

    pub fn next(&mut self) -> Option<&Path> {
        if self.files.is_empty() {
            return None;
        }
        let next_idx = match self.current {
            Some(i) => (i + 1) % self.files.len(),
            None => 0,
        };
        self.current = Some(next_idx);
        self.current_path()
    }

    pub fn prev(&mut self) -> Option<&Path> {
        if self.files.is_empty() {
            return None;
        }
        let prev_idx = match self.current {
            Some(0) | None => self.files.len() - 1,
            Some(i) => i - 1,
        };
        self.current = Some(prev_idx);
        self.current_path()
    }

    pub fn first(&mut self) -> Option<&Path> {
        if self.files.is_empty() {
            return None;
        }
        self.current = Some(0);
        self.current_path()
    }

    pub fn last(&mut self) -> Option<&Path> {
        if self.files.is_empty() {
            return None;
        }
        self.current = Some(self.files.len() - 1);
        self.current_path()
    }

    pub fn jump_to(&mut self, index: usize) -> Option<&Path> {
        if index < self.files.len() {
            self.current = Some(index);
            self.current_path()
        } else {
            None
        }
    }

    /// Removes the current file from the index and immediately advances to the next image
    /// (or the previous image if the removed file was the last one).
    pub fn remove_current(&mut self) -> Option<PathBuf> {
        let idx = self.current?;
        if idx >= self.files.len() {
            return None;
        }
        let removed = self.files.remove(idx);
        if self.files.is_empty() {
            self.current = None;
        } else if idx >= self.files.len() {
            self.current = Some(self.files.len() - 1);
        } else {
            self.current = Some(idx);
        }
        Some(removed)
    }

    /// Updates the current path after an inline rename and re-sorts naturally.
    pub fn update_current_path(&mut self, new_path: PathBuf) {
        if let Some(idx) = self.current {
            if idx < self.files.len() {
                self.files[idx] = new_path.clone();
                self.files.sort_by(|a, b| {
                    let an = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    natural_cmp(an, bn)
                });
                self.current = self.files.iter().position(|p| p == &new_path);
            }
        }
    }

    /// Returns the next path to preload (single lookahead to keep RAM ~20-30 MB).
    pub fn neighbor_paths(&self) -> Vec<PathBuf> {
        let Some(cur) = self.current else {
            return Vec::new();
        };
        let len = self.files.len();
        if len <= 1 {
            return Vec::new();
        }
        let next_idx = (cur + 1) % len;
        if next_idx != cur {
            vec![self.files[next_idx].clone()]
        } else {
            Vec::new()
        }
    }
}

#[derive(Clone)]
pub struct AnimationFrame {
    pub image: egui::ColorImage,
    pub delay: Duration,
}

#[derive(Clone)]
pub struct LoadedImage {
    pub path: PathBuf,
    pub frames: Vec<AnimationFrame>,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    pub metadata: ImageMetadata,
}

/// Maximum longest edge for viewer display textures (keeps RAM ~20-30 MB even on 4K/8K photos).
/// Full original resolution is always loaded on demand for Copy, Edit, Resize, and Save.
const MAX_DISPLAY_EDGE: u32 = 2048;

pub fn decode_image_file(path: &Path) -> Result<LoadedImage, String> {
    decode_image_internal(path, Some(MAX_DISPLAY_EDGE))
}

pub fn decode_image_full_res(path: &Path) -> Result<LoadedImage, String> {
    decode_image_internal(path, None)
}

fn decode_image_internal(path: &Path, max_edge: Option<u32>) -> Result<LoadedImage, String> {
    let exif = read_exif(path);
    let orientation = exif.as_ref().map(|e| e.orientation).unwrap_or(1);

    let reader = ImageReader::open(path)
        .map_err(|e| format!("Failed to open file: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Failed to detect image format: {e}"))?;

    let format = reader.format();
    let format_name = format
        .map(|f| format!("{f:?}").to_uppercase())
        .unwrap_or_else(|| "IMAGE".to_owned());

    if format == Some(ImageFormat::Gif) {
        let file = File::open(path).map_err(|e| format!("Failed to open GIF: {e}"))?;
        let decoder = GifDecoder::new(BufReader::new(file))
            .map_err(|e| format!("Failed to decode GIF: {e}"))?;
        let raw_frames = decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| format!("Failed to decode GIF frames: {e}"))?;

        if raw_frames.is_empty() {
            return Err("GIF contains no frames".to_owned());
        }

        let mut frames = Vec::with_capacity(raw_frames.len());
        let mut width = 0;
        let mut height = 0;
        let mut has_alpha = false;

        for frame in raw_frames {
            let (numer, denom) = frame.delay().numer_denom_ms();
            let mut delay_ms = if denom == 0 {
                100
            } else {
                (numer as u64) / (denom as u64).max(1)
            };
            if delay_ms <= 10 {
                delay_ms = 100;
            }
            let buf = frame.into_buffer();
            width = buf.width();
            height = buf.height();
            if !has_alpha {
                has_alpha = buf.pixels().any(|p| p.0[3] < 255);
            }
            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                [width as usize, height as usize],
                buf.as_raw(),
            );
            frames.push(AnimationFrame {
                image: color_image,
                delay: Duration::from_millis(delay_ms),
            });
        }

        let metadata =
            ImageMetadata::from_path(path, format_name, width, height, frames.len(), exif);
        return Ok(LoadedImage {
            path: path.to_path_buf(),
            frames,
            width,
            height,
            has_alpha,
            metadata,
        });
    }

    let decoded = reader
        .decode()
        .map_err(|e| format!("Failed to decode image: {e}"))?;
    let oriented = apply_exif_orientation(decoded, orientation);
    let orig_width = oriented.width();
    let orig_height = oriented.height();

    let display_img = if let Some(limit) = max_edge {
        if orig_width.max(orig_height) > limit {
            oriented.resize(limit, limit, image::imageops::FilterType::Triangle)
        } else {
            oriented
        }
    } else {
        oriented
    };

    let rgba = display_img.to_rgba8();
    let disp_w = rgba.width();
    let disp_h = rgba.height();
    let has_alpha = rgba.pixels().any(|p| p.0[3] < 255);
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([disp_w as usize, disp_h as usize], rgba.as_raw());

    let metadata = ImageMetadata::from_path(path, format_name, orig_width, orig_height, 1, exif);
    Ok(LoadedImage {
        path: path.to_path_buf(),
        frames: vec![AnimationFrame {
            image: color_image,
            delay: Duration::from_millis(100),
        }],
        width: orig_width,
        height: orig_height,
        has_alpha,
        metadata,
    })
}

fn apply_exif_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

pub fn decode_thumbnail(path: &Path, max_dim: u32) -> Result<egui::ColorImage, String> {
    let reader = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let img = reader.decode().map_err(|e| e.to_string())?;
    let thumb = img.thumbnail(max_dim, max_dim).to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [thumb.width() as usize, thumb.height() as usize],
        thumb.as_raw(),
    ))
}

pub struct LoadResult {
    pub path: PathBuf,
    pub result: Result<Arc<LoadedImage>, String>,
}

pub struct ThumbResult {
    pub path: PathBuf,
    pub image: egui::ColorImage,
}

enum DecodeCommand {
    Load { path: PathBuf, priority: bool },
}

const CACHE_CAPACITY: usize = 1;

pub struct ImageLoader {
    cmd_tx: Sender<DecodeCommand>,
    res_rx: Receiver<LoadResult>,
    thumb_tx: Sender<PathBuf>,
    thumb_rx: Receiver<ThumbResult>,
    cache: HashMap<PathBuf, Arc<LoadedImage>>,
    cache_order: VecDeque<PathBuf>,
    in_flight: Vec<PathBuf>,
    thumb_in_flight: Vec<PathBuf>,
}

impl ImageLoader {
    pub fn new(ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<DecodeCommand>();
        let (res_tx, res_rx) = mpsc::channel::<LoadResult>();
        let (thumb_tx, thumb_rx_worker) = mpsc::channel::<PathBuf>();
        let (thumb_res_tx, thumb_rx) = mpsc::channel::<ThumbResult>();

        let ctx_img = ctx.clone();
        thread::Builder::new()
            .name("photac-image-loader".into())
            .spawn(move || {
                let mut queue: VecDeque<PathBuf> = VecDeque::new();
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        DecodeCommand::Load { path, priority } => {
                            queue.retain(|p| p != &path);
                            if priority {
                                queue.push_front(path);
                            } else {
                                queue.push_back(path);
                            }
                        }
                    }

                    // Drain any pending commands so priority requests jump the queue
                    while let Ok(next_cmd) = cmd_rx.try_recv() {
                        match next_cmd {
                            DecodeCommand::Load { path, priority } => {
                                queue.retain(|p| p != &path);
                                if priority {
                                    queue.push_front(path);
                                } else {
                                    queue.push_back(path);
                                }
                            }
                        }
                    }

                    while let Some(path) = queue.pop_front() {
                        let result = decode_image_file(&path).map(Arc::new);
                        let _ = res_tx.send(LoadResult { path, result });
                        ctx_img.request_repaint();

                        // Check if a newer priority command arrived
                        while let Ok(next_cmd) = cmd_rx.try_recv() {
                            match next_cmd {
                                DecodeCommand::Load { path, priority } => {
                                    queue.retain(|p| p != &path);
                                    if priority {
                                        queue.push_front(path);
                                    } else {
                                        queue.push_back(path);
                                    }
                                }
                            }
                        }
                    }
                }
            })
            .expect("failed to spawn image loader thread");

        thread::Builder::new()
            .name("photac-thumb-loader".into())
            .spawn(move || {
                while let Ok(path) = thumb_rx_worker.recv() {
                    if let Ok(image) = decode_thumbnail(&path, 128) {
                        let _ = thumb_res_tx.send(ThumbResult { path, image });
                        ctx.request_repaint();
                    }
                }
            })
            .expect("failed to spawn thumbnail loader thread");

        Self {
            cmd_tx,
            res_rx,
            thumb_tx,
            thumb_rx,
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            in_flight: Vec::new(),
            thumb_in_flight: Vec::new(),
        }
    }

    pub fn get_cached(&self, path: &Path) -> Option<Arc<LoadedImage>> {
        self.cache.get(path).cloned()
    }

    pub fn request_image(&mut self, path: &Path, priority: bool) {
        if self.cache.contains_key(path) {
            return;
        }
        if !priority && self.in_flight.iter().any(|p| p == path) {
            return;
        }
        if !self.in_flight.iter().any(|p| p == path) {
            self.in_flight.push(path.to_path_buf());
        }
        let _ = self.cmd_tx.send(DecodeCommand::Load {
            path: path.to_path_buf(),
            priority,
        });
    }

    pub fn request_thumbnail(&mut self, path: &Path) {
        if self.thumb_in_flight.iter().any(|p| p == path) {
            return;
        }
        self.thumb_in_flight.push(path.to_path_buf());
        let _ = self.thumb_tx.send(path.to_path_buf());
    }

    pub fn evict(&mut self, path: &Path) {
        self.cache.remove(path);
        self.cache_order.retain(|p| p != path);
        self.in_flight.retain(|p| p != path);
        self.thumb_in_flight.retain(|p| p != path);
    }

    pub fn poll_images(&mut self) -> Vec<LoadResult> {
        let mut results = Vec::new();
        while let Ok(item) = self.res_rx.try_recv() {
            self.in_flight.retain(|p| p != &item.path);
            if let Ok(ref img) = item.result {
                self.insert_cache(item.path.clone(), Arc::clone(img));
            }
            results.push(item);
        }
        results
    }

    pub fn poll_thumbnails(&mut self) -> Vec<ThumbResult> {
        let mut results = Vec::new();
        while let Ok(item) = self.thumb_rx.try_recv() {
            self.thumb_in_flight.retain(|p| p != &item.path);
            results.push(item);
        }
        results
    }

    fn insert_cache(&mut self, path: PathBuf, img: Arc<LoadedImage>) {
        if self.cache.contains_key(&path) {
            self.cache_order.retain(|p| p != &path);
        } else if self.cache.len() >= CACHE_CAPACITY {
            if let Some(oldest) = self.cache_order.pop_front() {
                self.cache.remove(&oldest);
            }
        }
        self.cache.insert(path.clone(), img);
        self.cache_order.push_back(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use std::fs;

    #[test]
    fn test_natural_sorting_windows_style() {
        let mut names = vec![
            "img10.png",
            "img2.png",
            "img1.png",
            "img20.png",
            "Img3.png",
            "cat_100.jpg",
            "cat_20.jpg",
            "cat_2.jpg",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec![
                "cat_2.jpg",
                "cat_20.jpg",
                "cat_100.jpg",
                "img1.png",
                "img2.png",
                "Img3.png",
                "img10.png",
                "img20.png",
            ]
        );
    }

    #[test]
    fn test_folder_index_navigation_and_remove() {
        let mut index = FolderIndex {
            files: vec![
                PathBuf::from("a.png"),
                PathBuf::from("b.png"),
                PathBuf::from("c.png"),
            ],
            current: Some(0),
        };
        assert_eq!(index.current_path(), Some(Path::new("a.png")));
        assert_eq!(index.next(), Some(Path::new("b.png")));
        assert_eq!(index.last(), Some(Path::new("c.png")));
        assert_eq!(index.next(), Some(Path::new("a.png"))); // wrap around
        assert_eq!(index.prev(), Some(Path::new("c.png"))); // wrap back
        assert_eq!(index.first(), Some(Path::new("a.png")));

        // Remove first -> advances to b.png
        assert_eq!(index.remove_current(), Some(PathBuf::from("a.png")));
        assert_eq!(index.current_path(), Some(Path::new("b.png")));

        // Remove last -> moves to previous (b.png)
        index.last();
        assert_eq!(index.remove_current(), Some(PathBuf::from("c.png")));
        assert_eq!(index.current_path(), Some(Path::new("b.png")));

        // Remove final -> empty
        assert_eq!(index.remove_current(), Some(PathBuf::from("b.png")));
        assert!(index.is_empty());
        assert_eq!(index.current_path(), None);
    }

    #[test]
    fn test_empty_folder_and_corrupt_file() {
        let tmp = std::env::temp_dir().join("photac_test_edge_cases");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let empty_idx = FolderIndex::from_path(&tmp);
        assert!(empty_idx.is_empty());
        assert_eq!(empty_idx.current_path(), None);

        let corrupt_path = tmp.join("corrupt.png");
        fs::write(&corrupt_path, b"not a valid png file").unwrap();
        let err = decode_image_file(&corrupt_path);
        assert!(err.is_err());

        // Valid PNG decode
        let valid_path = tmp.join("valid.png");
        let img = ImageBuffer::from_pixel(4, 3, Rgba([252u8, 197, 41, 255]));
        img.save(&valid_path).unwrap();
        let loaded = decode_image_file(&valid_path).unwrap();
        assert_eq!(loaded.width, 4);
        assert_eq!(loaded.height, 3);
        assert!(loaded.frames.len() <= 1);
        assert!(!loaded.has_alpha);

        // Valid animated GIF decode (2 frames)
        let gif_path = tmp.join("anim.gif");
        {
            use image::codecs::gif::GifEncoder;
            use image::Frame;
            let file = File::create(&gif_path).unwrap();
            let mut encoder = GifEncoder::new(file);
            let f1 = Frame::new(ImageBuffer::from_pixel(4, 4, Rgba([255, 0, 0, 255])));
            let f2 = Frame::new(ImageBuffer::from_pixel(4, 4, Rgba([0, 0, 255, 255])));
            encoder.encode_frames(vec![f1, f2]).unwrap();
        }
        let loaded_gif = decode_image_file(&gif_path).unwrap();
        assert_eq!(loaded_gif.frames.len(), 2);
        assert!(loaded_gif.frames.len() > 1);

        let _ = fs::remove_dir_all(&tmp);
    }
}
