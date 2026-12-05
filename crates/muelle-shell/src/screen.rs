//! Copying a rectangle of the composed desktop, or one window.

use std::{ffi::c_void, mem::size_of};

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HDC, ReleaseDC, SRCCOPY,
        SelectObject,
    },
    Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    UI::WindowsAndMessaging::IsHungAppWindow,
};

use crate::icons::IconImage;

/// Captures `rect` (screen coordinates) as opaque BGRA pixels, top row first.
#[must_use]
pub fn capture(rect: RECT) -> Option<IconImage> {
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    // SAFETY: Both device contexts are live for the call.
    draw(width, height, |memory, screen| unsafe {
        BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            rect.left,
            rect.top,
            SRCCOPY | CAPTUREBLT,
        )
        .is_ok()
    })
}

/// Asks the window `hwnd`, which occupies `whole`, to paint itself, and keeps
/// the part inside `part` (both in screen coordinates). Works while other
/// windows cover it. It waits for the window's thread: call it on a worker.
#[must_use]
pub fn capture_window(hwnd: isize, whole: RECT, part: RECT) -> Option<IconImage> {
    /// `PW_RENDERFULLCONTENT`: includes what DirectX and browsers draw.
    const FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
    let window = HWND(hwnd as *mut _);
    // SAFETY: Read-only query on a window handle.
    if unsafe { IsHungAppWindow(window) }.as_bool() {
        return None;
    }
    // SAFETY: `memory` holds a bitmap of the window's size.
    let image = draw(
        whole.right - whole.left,
        whole.bottom - whole.top,
        |memory, _| unsafe { PrintWindow(window, memory, FULL_CONTENT) }.as_bool(),
    )?;
    crop(&image, part.left - whole.left, part.top - whole.top, part)
}

/// The pixels of `image` from (`left`, `top`) on, as large as `size`.
fn crop(image: &IconImage, left: i32, top: i32, size: RECT) -> Option<IconImage> {
    let (width, height) = (size.right - size.left, size.bottom - size.top);
    if left < 0
        || top < 0
        || width <= 0
        || height <= 0
        || left + width > image.width as i32
        || top + height > image.height as i32
    {
        return None;
    }
    let stride = image.width as usize * 4;
    let bgra = (top..top + height)
        .flat_map(|row| {
            let start = row as usize * stride + left as usize * 4;
            &image.bgra[start..start + width as usize * 4]
        })
        .copied()
        .collect();
    Some(IconImage {
        width: width as u32,
        height: height as u32,
        bgra,
    })
}

/// Opaque BGRA pixels of a `width` x `height` bitmap that `paint` fills, given
/// its device context and the screen's.
fn draw(width: i32, height: i32, paint: impl FnOnce(HDC, HDC) -> bool) -> Option<IconImage> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative height: top-down rows.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: Every GDI object created here is released before returning, and
    // `bits` points to `width * height * 4` bytes owned by the DIB section
    // while it is alive.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let image = match bitmap {
            Ok(bitmap) if !bits.is_null() => {
                let previous = SelectObject(memory, bitmap.into());
                let image = paint(memory, screen).then(|| {
                    let len = (width * height * 4) as usize;
                    let mut bgra = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                    // GDI leaves the alpha byte undefined.
                    bgra.as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .for_each(|pixel| pixel[3] = 255);
                    IconImage {
                        width: width as u32,
                        height: height as u32,
                        bgra,
                    }
                });
                SelectObject(memory, previous);
                let _ = DeleteObject(bitmap.into());
                image
            }
            _ => None,
        };
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_keeps_the_requested_pixels() {
        let image = IconImage {
            width: 3,
            height: 2,
            bgra: (0..24).collect(),
        };
        let size = RECT {
            left: 0,
            top: 0,
            right: 2,
            bottom: 1,
        };
        let part = crop(&image, 1, 1, size).map(|part| part.bgra);
        assert_eq!(part, Some((16..24).collect()));
        assert!(crop(&image, 2, 0, size).is_none());
    }
}
