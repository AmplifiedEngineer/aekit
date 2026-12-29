// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The images of a conversation, drawn with what the terminal supports: the
//! Kitty, iTerm2 or Sixel protocol, else half blocks.

use base64::Engine;
use image::{DynamicImage, ImageReader, Limits};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::widgets::Widget;
use ratatui_image::sliced::{SlicedImage, SlicedProtocol};
use std::collections::HashMap;
use std::io::Cursor;

/// The most rows and columns an image takes, so the text around it stays in reach.
const MAX_ROWS: u16 = 10;
const MAX_COLUMNS: u16 = 60;
/// The widest and the tallest image that is decoded, in pixels.
const MAX_PIXELS: u32 = 8192;
/// The most memory one decode may take.
const MAX_DECODE_BYTES: u64 = 128 * 1024 * 1024;

/// What the terminal can draw: a graphics protocol, else half blocks.
#[derive(Clone)]
pub struct Picker(ratatui_image::picker::Picker);

impl Picker {
    /// Asks the terminal what it can draw, and falls back to half blocks when
    /// it does not answer. It reads the answer from the input, so it must run
    /// in raw mode and before the event loop.
    #[must_use]
    pub fn query() -> Picker {
        Picker(
            ratatui_image::picker::Picker::from_query_stdio()
                .unwrap_or_else(|_| ratatui_image::picker::Picker::halfblocks()),
        )
    }

    /// A picker that draws with half blocks and never queries the terminal.
    #[must_use]
    pub fn halfblocks() -> Picker {
        Picker(ratatui_image::picker::Picker::halfblocks())
    }
}

/// An image prepared for the terminal, drawn at a place that may lie partly
/// outside the area.
pub struct Picture(SlicedProtocol);

impl Picture {
    /// Draws the picture into `area` with its top left corner at (`x`, `y`)
    /// from the area's own top left. A negative `y` cuts the rows above the
    /// area. The picture is only cut at the top and bottom, so a negative `x`
    /// draws it from the left edge.
    pub fn render_at(&self, area: Rect, buf: &mut Buffer, x: i16, y: i16) {
        SlicedImage::new(&self.0, (x, y).into()).render(area, buf);
    }
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PIXELS);
    limits.max_image_height = Some(MAX_PIXELS);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    limits
}

fn reader(data: &str) -> Option<ImageReader<Cursor<Vec<u8>>>> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    reader.limits(limits());
    Some(reader)
}

fn decode(data: &str) -> Option<DynamicImage> {
    reader(data)?.decode().ok()
}

/// The cells of an image of `pixels` in `columns`: its own size, or smaller to
/// fit, with its shape kept.
fn cells(pixels: (u32, u32), cell: (u16, u16), columns: u16) -> Size {
    let (width, height) = (f64::from(pixels.0.max(1)), f64::from(pixels.1.max(1)));
    let (cell_w, cell_h) = (f64::from(cell.0.max(1)), f64::from(cell.1.max(1)));
    let columns = columns.min(MAX_COLUMNS);
    let scale = (f64::from(columns) * cell_w / width)
        .min(f64::from(MAX_ROWS) * cell_h / height)
        .min(1.0);
    let in_cells = |pixels: f64, cell: f64, most: u16| {
        ((pixels * scale / cell).ceil() as u16).clamp(1, most.max(1))
    };
    Size::new(
        in_cells(width, cell_w, columns),
        in_cells(height, cell_h, MAX_ROWS),
    )
}

/// `size` held to the display bounds, at least one cell each way.
fn clamp(size: Size) -> Size {
    Size::new(
        size.width.clamp(1, MAX_COLUMNS),
        size.height.clamp(1, MAX_ROWS),
    )
}

/// The images of one window, each prepared when it first comes into view.
pub struct ImageCache {
    picker: Picker,
    ready: HashMap<usize, Option<Picture>>,
}

impl ImageCache {
    /// An empty cache that prepares images for `picker`.
    #[must_use]
    pub fn new(picker: Picker) -> ImageCache {
        ImageCache {
            picker,
            ready: HashMap::new(),
        }
    }

    /// The cells the image in the base64 `data` takes in `columns`, `None` for
    /// data that is no image or has a side over 8192 px. The 128 MB decode
    /// limit is not checked here, so `prepare` may still make no picture.
    #[must_use]
    pub fn size(&self, data: &str, columns: u16) -> Option<Size> {
        let pixels = reader(data)?.into_dimensions().ok()?;
        if pixels.0 > MAX_PIXELS || pixels.1 > MAX_PIXELS {
            return None;
        }
        let font = self.picker.0.font_size();
        Some(cells(pixels, (font.width, font.height), columns))
    }

    /// Forgets what was prepared, for another width.
    pub fn clear(&mut self) {
        self.ready.clear();
    }

    /// Prepares image `id` from the base64 `data` at `size`, once. This decodes
    /// and encodes the image, so it is slow for a large one.
    pub fn prepare(&mut self, id: usize, data: &str, size: Size) {
        let picker = &self.picker.0;
        let size = clamp(size);
        self.ready.entry(id).or_insert_with(|| {
            SlicedProtocol::new(picker, decode(data)?, Some(size))
                .ok()
                .map(Picture)
        });
    }

    /// The picture prepared for image `id`, if it has one.
    #[must_use]
    pub fn get(&self, id: usize) -> Option<&Picture> {
        self.ready.get(&id)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use image::{ImageBuffer, ImageFormat, Rgba};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::Color;

    const MEGABYTE: u64 = 1024 * 1024;

    fn png(width: u32, height: u32) -> String {
        let pixels =
            ImageBuffer::<Rgba<u8>, _>::from_pixel(width, height, Rgba([200, 30, 30, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut bytes, ImageFormat::Png).unwrap();
        base64::engine::general_purpose::STANDARD.encode(bytes.into_inner())
    }

    fn cache() -> ImageCache {
        ImageCache::new(Picker::halfblocks())
    }

    #[test]
    fn given_a_large_image_when_sized_then_it_shrinks_to_fit_and_a_small_one_keeps_its_size() {
        // Arrange
        let cell = (10, 20);

        // Act
        let sizes = [
            cells((2000, 1000), cell, 100),
            cells((2000, 200), cell, 100),
            cells((30, 40), cell, 100),
            cells((0, 0), cell, 0),
        ];

        // Assert
        assert_eq!(
            sizes,
            [
                Size::new(40, 10),
                Size::new(60, 3),
                Size::new(3, 2),
                Size::new(1, 1)
            ]
        );
    }

    #[test]
    fn given_data_that_is_no_image_when_sized_then_none() {
        // Arrange
        let images = cache();

        // Act
        let (not_base64, not_an_image) =
            (images.size("not base64!", 40), images.size("aGVsbG8=", 40));

        // Assert
        assert_eq!((not_base64, not_an_image), (None, None));
    }

    #[test]
    fn given_an_image_8192_px_wide_when_decoded_then_it_decodes() {
        // Arrange
        let data = png(8192, 1);

        // Act
        let decoded = decode(&data);

        // Assert
        assert_eq!(decoded.map(|image| image.width()), Some(8192));
    }

    #[test]
    fn given_an_image_8192_px_high_when_decoded_then_it_decodes() {
        // Arrange
        let data = png(1, 8192);

        // Act
        let decoded = decode(&data);

        // Assert
        assert_eq!(decoded.map(|image| image.height()), Some(8192));
    }

    #[test]
    fn given_an_image_8193_px_wide_when_decoded_then_none() {
        // Arrange
        let data = png(8193, 1);

        // Act
        let decoded = decode(&data);

        // Assert
        assert!(decoded.is_none());
    }

    #[test]
    fn given_an_image_8193_px_high_when_decoded_then_none() {
        // Arrange
        let data = png(1, 8193);

        // Act
        let decoded = decode(&data);

        // Assert
        assert!(decoded.is_none());
    }

    #[test]
    fn given_invalid_base64_when_decoded_then_none() {
        // Arrange
        let data = "not base64!";

        // Act
        let decoded = decode(data);

        // Assert
        assert!(decoded.is_none());
    }

    #[test]
    fn given_bytes_that_are_no_image_when_decoded_then_none() {
        // Arrange
        let data = base64::engine::general_purpose::STANDARD.encode(b"hello");

        // Act
        let decoded = decode(&data);

        // Assert
        assert!(decoded.is_none());
    }

    #[test]
    fn given_a_decode_past_128_mb_when_decoded_then_none() {
        // Arrange
        let data = png(8192, 4100);

        // Act
        let decoded = decode(&data);

        // Assert
        assert!(decoded.is_none());
    }

    #[test]
    fn given_the_decode_limits_then_the_width_is_8192_px() {
        // Arrange / Act
        let limits = limits();

        // Assert
        assert_eq!(limits.max_image_width, Some(8192));
    }

    #[test]
    fn given_the_decode_limits_then_the_height_is_8192_px() {
        // Arrange / Act
        let limits = limits();

        // Assert
        assert_eq!(limits.max_image_height, Some(8192));
    }

    #[test]
    fn given_the_decode_limits_then_the_allocation_is_128_mb() {
        // Arrange / Act
        let limits = limits();

        // Assert
        assert_eq!(limits.max_alloc, Some(128 * MEGABYTE));
    }

    #[test]
    fn given_a_png_when_sized_then_the_cells_follow_the_font_size() {
        // Arrange
        let images = cache();
        let data = png(100, 100);

        // Act
        let size = images.size(&data, 40);

        // Assert
        assert_eq!(size, Some(Size::new(10, 5)));
    }

    #[test]
    fn given_a_png_when_prepared_then_it_is_got_until_cleared() {
        // Arrange
        let mut images = cache();
        let data = png(20, 40);

        // Act
        images.prepare(7, &data, Size::new(2, 2));
        let prepared = images.get(7).is_some();
        let other = images.get(8).is_some();
        images.clear();
        let cleared = images.get(7).is_some();

        // Assert
        assert_eq!((prepared, other, cleared), (true, false, false));
    }

    #[test]
    fn given_data_that_is_no_image_when_prepared_then_there_is_no_picture() {
        // Arrange
        let mut images = cache();

        // Act
        images.prepare(1, "not base64!", Size::new(2, 2));

        // Assert
        assert!(images.get(1).is_none());
    }

    #[test]
    fn given_a_picture_when_rendered_then_it_fills_its_cells() {
        // Arrange
        let mut images = cache();
        images.prepare(1, &png(20, 40), Size::new(2, 2));
        let picture = images.get(1).unwrap();
        let area = Rect::new(0, 0, 4, 4);
        let mut buf = Buffer::empty(area);

        // Act
        picture.render_at(area, &mut buf, 1, 1);

        // Assert
        let red = Some(Color::Rgb(200, 30, 30));
        let drawn = |x, y| Some(buf[(x, y)].bg).filter(|bg| Some(*bg) == red);
        assert_eq!(
            [drawn(0, 0), drawn(1, 1), drawn(2, 2), drawn(3, 3)],
            [None, red, red, None]
        );
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn forged_png(width: u32, height: u32) -> String {
        let mut ihdr = b"IHDR".to_vec();
        ihdr.extend(width.to_be_bytes());
        ihdr.extend(height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend(13u32.to_be_bytes());
        bytes.extend(&ihdr);
        bytes.extend(crc32(&ihdr).to_be_bytes());
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn gif(width: u16, height: u16) -> String {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend(width.to_le_bytes());
        bytes.extend(height.to_le_bytes());
        bytes.extend([0, 0, 0, 0x3B]);
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn given_a_forged_png_declaring_100000_px_square_when_used_then_none() {
        // Arrange
        let data = forged_png(100_000, 100_000);
        let mut images = cache();

        // Act
        let decoded = decode(&data);
        let size = images.size(&data, 40);
        images.prepare(1, &data, Size::new(2, 2));

        // Assert
        assert_eq!(
            (decoded.is_none(), size, images.get(1).is_none()),
            (true, None, true)
        );
    }

    #[test]
    fn given_a_gif_8193_px_wide_when_used_then_none() {
        // Arrange
        let data = gif(8193, 1);
        let mut images = cache();

        // Act
        let decoded = decode(&data);
        let size = images.size(&data, 40);
        images.prepare(1, &data, Size::new(2, 2));

        // Assert
        assert_eq!(
            (decoded.is_none(), size, images.get(1).is_none()),
            (true, None, true)
        );
    }

    #[test]
    fn given_a_size_past_the_display_bounds_when_clamped_then_it_fits_them() {
        // Arrange
        let sizes = [
            Size::new(u16::MAX, u16::MAX),
            Size::new(0, 0),
            Size::new(5, 3),
        ];

        // Act
        let clamped = sizes.map(clamp);

        // Assert
        assert_eq!(
            clamped,
            [Size::new(60, 10), Size::new(1, 1), Size::new(5, 3)]
        );
    }

    #[test]
    fn given_a_huge_size_when_prepared_then_the_picture_has_the_clamped_size() {
        // Arrange
        let mut images = cache();
        let data = png(2000, 2000);

        // Act
        images.prepare(1, &data, Size::new(u16::MAX, u16::MAX));

        // Assert
        let size = images.get(1).map(|picture| picture.0.size());
        assert_eq!(size, Some(Size::new(20, 10)));
    }

    #[test]
    fn given_a_picture_at_a_negative_offset_when_rendered_then_only_the_top_rows_are_cut() {
        // Arrange
        let mut images = cache();
        images.prepare(1, &png(20, 40), Size::new(2, 2));
        let picture = images.get(1).unwrap();
        let area = Rect::new(0, 0, 3, 3);
        let mut buf = Buffer::empty(area);

        // Act
        picture.render_at(area, &mut buf, -1, -1);

        // Assert
        let red = Some(Color::Rgb(200, 30, 30));
        let drawn = |x, y| Some(buf[(x, y)].bg).filter(|bg| Some(*bg) == red);
        let cells: Vec<_> = (0..3)
            .flat_map(|y| (0..3).map(move |x| (x, y)))
            .map(|(x, y)| drawn(x, y))
            .collect();
        assert_eq!(cells, [red, red, None, None, None, None, None, None, None]);
    }
}
