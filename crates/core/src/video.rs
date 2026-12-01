//! Video pixel format conversion.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Format0RGB1555 = 0,
    FormatXRGB8888 = 1,
    FormatRGB565 = 2,
}

#[derive(Clone)]
pub struct VideoFrame {
    pub width: usize,
    pub height: usize,
    pub rgba_data: Vec<u8>,
}

impl VideoFrame {
    /// Convenience wrapper around [`Self::from_raw_into`] for callers
    /// that do not have a recycled buffer on hand. Allocates a fresh
    /// `Vec<u8>` sized for the frame. The production path in
    /// `callbacks.rs` uses `from_raw_into` with a pooled buffer
    /// instead.
    ///
    /// # Safety
    /// `data` must be null or point to a valid pixel buffer of at least
    /// `height * pitch` bytes.
    pub unsafe fn from_raw(
        data: *const std::ffi::c_void,
        width: u32,
        height: u32,
        pitch: usize,
        format: PixelFormat,
    ) -> Option<Self> {
        // SAFETY: Caller contract matches from_raw_into.
        unsafe { Self::from_raw_into(data, width, height, pitch, format, Vec::new()) }
    }

    /// Convert a raw core pixel buffer into RGBA8, using `rgba_data` as
    /// the destination `Vec<u8>`. The buffer is cleared and reused on
    /// entry; if its capacity is smaller than the new frame, `reserve`
    /// grows it (at most one reallocation on resolution increase). The
    /// returned `VideoFrame` owns the buffer, so the caller can later
    /// drop it, store it, or return it to a pool.
    ///
    /// # Safety
    /// `data` must be null or point to a valid pixel buffer of at least
    /// `height * pitch` bytes.
    pub unsafe fn from_raw_into(
        data: *const std::ffi::c_void,
        width: u32,
        height: u32,
        pitch: usize,
        format: PixelFormat,
        mut rgba_data: Vec<u8>,
    ) -> Option<Self> {
        if data.is_null() || width == 0 || height == 0 {
            return None;
        }

        let width = width as usize;
        let height = height as usize;
        let needed = width * height * 4;
        rgba_data.clear();
        rgba_data.reserve(needed);

        match format {
            PixelFormat::FormatRGB565 => {
                for y in 0..height {
                    // SAFETY: `data` is valid for `height * pitch` bytes.
                    let row_ptr = unsafe { (data as *const u16).add(y * (pitch / 2)) };
                    for x in 0..width {
                        // SAFETY: within row bounds.
                        let pixel = unsafe { *row_ptr.add(x) };
                        let r = ((pixel >> 11) & 0x1F) as u8;
                        let g = ((pixel >> 5) & 0x3F) as u8;
                        let b = (pixel & 0x1F) as u8;

                        rgba_data.push((r << 3) | (r >> 2));
                        rgba_data.push((g << 2) | (g >> 4));
                        rgba_data.push((b << 3) | (b >> 2));
                        rgba_data.push(255);
                    }
                }
            }
            PixelFormat::Format0RGB1555 => {
                for y in 0..height {
                    // SAFETY: Same reasoning as RGB565.
                    let row_ptr = unsafe { (data as *const u16).add(y * (pitch / 2)) };
                    for x in 0..width {
                        // SAFETY: Same reasoning.
                        let pixel = unsafe { *row_ptr.add(x) };
                        let r = ((pixel >> 10) & 0x1F) as u8;
                        let g = ((pixel >> 5) & 0x1F) as u8;
                        let b = (pixel & 0x1F) as u8;

                        rgba_data.push((r << 3) | (r >> 2));
                        rgba_data.push((g << 3) | (g >> 2));
                        rgba_data.push((b << 3) | (b >> 2));
                        rgba_data.push(255);
                    }
                }
            }
            PixelFormat::FormatXRGB8888 => {
                for y in 0..height {
                    // SAFETY: Same reasoning, but 4 bytes per pixel.
                    let row_ptr = unsafe { (data as *const u32).add(y * (pitch / 4)) };
                    for x in 0..width {
                        // SAFETY: Same reasoning.
                        // libretro XRGB8888 is 0xXXRRGGBB (low byte B, 16-23 R).
                        let pixel = unsafe { *row_ptr.add(x) };
                        rgba_data.push(((pixel >> 16) & 0xFF) as u8); // R
                        rgba_data.push(((pixel >> 8) & 0xFF) as u8); // G
                        rgba_data.push((pixel & 0xFF) as u8); // B
                        rgba_data.push(255); // A
                    }
                }
            }
        }

        Some(Self {
            width,
            height,
            rgba_data,
        })
    }
}

/// A downscaled screenshot kept in `SharedState` for save-state cards.
#[derive(Clone, Debug)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba_data: Vec<u8>,
}

/// Save-state screenshots are capped at 480p height, preserving aspect.
pub const MAX_THUMBNAIL_HEIGHT: u32 = 480;

/// Downscale a rendered frame. Frames at or below 480p are copied as-is.
pub fn make_save_thumbnail(frame: &VideoFrame) -> Option<Thumbnail> {
    let width = u32::try_from(frame.width).ok()?;
    let height = u32::try_from(frame.height).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let src = image::RgbaImage::from_raw(width, height, frame.rgba_data.clone())?;
    if height <= MAX_THUMBNAIL_HEIGHT {
        return Some(Thumbnail {
            width,
            height,
            rgba_data: src.into_raw(),
        });
    }

    let scale = MAX_THUMBNAIL_HEIGHT as f32 / height as f32;
    let new_width = ((width as f32 * scale).round() as u32).max(1);
    let resized = image::imageops::resize(
        &src,
        new_width,
        MAX_THUMBNAIL_HEIGHT,
        image::imageops::FilterType::Triangle,
    );
    Some(Thumbnail {
        width: new_width,
        height: MAX_THUMBNAIL_HEIGHT,
        rgba_data: resized.into_raw(),
    })
}

/// Encode a thumbnail as PNG. Screenshots are optional: callers skip the
/// field when this returns `None`.
pub fn encode_save_thumbnail(thumb: &Thumbnail) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            &thumb.rgba_data,
            thumb.width,
            thumb.height,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod thumbnail_tests {
    use super::*;

    fn frame(width: usize, height: usize) -> VideoFrame {
        VideoFrame {
            width,
            height,
            rgba_data: vec![0x7F; width * height * 4],
        }
    }

    #[test]
    fn keeps_frames_at_or_below_480p() {
        let thumb = make_save_thumbnail(&frame(640, 480)).unwrap();
        assert_eq!((thumb.width, thumb.height), (640, 480));
        assert_eq!(thumb.rgba_data.len(), 640 * 480 * 4);
    }

    #[test]
    fn scales_height_to_480_preserving_aspect() {
        let thumb = make_save_thumbnail(&frame(1280, 720)).unwrap();
        assert_eq!(thumb.height, 480);
        assert_eq!(thumb.width, 853);
        assert_eq!(thumb.rgba_data.len(), 853 * 480 * 4);
    }

    #[test]
    fn encodes_valid_png() {
        let thumb = make_save_thumbnail(&frame(320, 240)).unwrap();
        let png = encode_save_thumbnail(&thumb).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (320, 240));
    }
}
