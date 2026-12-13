use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SetDIBitsToDevice,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn point_in_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[inline]
fn rounded_rect_sdf(x: f32, y: f32, cx: f32, cy: f32, half_w: f32, half_h: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - (half_w - r);
    let dy = (y - cy).abs() - (half_h - r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn glyph_coverage_256(nx: f32, ny: f32, is_vi: bool) -> bool {
    if is_vi {
        const V_POLY: [(f32, f32); 7] = [
            (68.0, 68.0),
            (100.0, 68.0),
            (128.0, 144.0),
            (156.0, 68.0),
            (188.0, 68.0),
            (136.0, 192.0),
            (120.0, 192.0),
        ];
        point_in_poly(nx, ny, &V_POLY)
    } else {
        // Bold geometric E centered in 256x256
        let d_spine = rounded_rect_sdf(nx, ny, 95.0, 128.0, 15.0, 66.0, 3.0);
        let d_top = rounded_rect_sdf(nx, ny, 129.0, 75.0, 49.0, 13.0, 3.0);
        let d_mid = rounded_rect_sdf(nx, ny, 122.0, 128.0, 42.0, 13.0, 3.0);
        let d_bot = rounded_rect_sdf(nx, ny, 129.0, 181.0, 49.0, 13.0, 3.0);
        d_spine.min(d_top).min(d_mid).min(d_bot) <= 0.0
    }
}

/// Renders a crisp flat-color rounded squircle buffer of `size x size` BGRA pixels.
/// Vietnamese (`is_vi = true`) uses solid `#DC2626`; English (`is_vi = false`) uses solid `#2563EB`.
fn render_squircle_pixels(size: i32, is_vi: bool, bg_composite: Option<u32>) -> Vec<u32> {
    let w = size as f32;
    let half = (w - 1.0) * 0.5;
    let box_half = w * (116.0 / 256.0);
    let radius = w * (54.0 / 256.0);

    let (base_r, base_g, base_b) = if is_vi {
        (0xDC as f32, 0x26 as f32, 0x26 as f32)
    } else {
        (0x25 as f32, 0x63 as f32, 0xEB as f32)
    };

    let bg_r = bg_composite.map(|c| ((c >> 16) & 0xFF) as f32).unwrap_or(0.0);
    let bg_g = bg_composite.map(|c| ((c >> 8) & 0xFF) as f32).unwrap_or(0.0);
    let bg_b = bg_composite.map(|c| (c & 0xFF) as f32).unwrap_or(0.0);

    const SS: usize = 4;
    const OFFSETS: [f32; SS] = [-0.375, -0.125, 0.125, 0.375];
    let inv_samples = 1.0 / ((SS * SS) as f32);

    let mut out = vec![0u32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let xf = x as f32;
            let yf = y as f32;

            let dist = rounded_rect_sdf(xf, yf, half, half, box_half, box_half, radius);
            let shape_alpha = (0.5 - dist).clamp(0.0, 1.0);
            if shape_alpha <= 0.0 {
                if let Some(bg) = bg_composite {
                    out[(y * size + x) as usize] = bg;
                }
                continue;
            }

            let mut hits = 0.0_f32;
            let scale256 = 256.0 / w;
            for &oy in &OFFSETS {
                let sy = (yf + 0.5 + oy) * scale256;
                for &ox in &OFFSETS {
                    let sx = (xf + 0.5 + ox) * scale256;
                    if glyph_coverage_256(sx, sy, is_vi) {
                        hits += 1.0;
                    }
                }
            }
            let glyph_alpha = (hits * inv_samples).clamp(0.0, 1.0);

            let fg_r = lerp(base_r, 255.0, glyph_alpha);
            let fg_g = lerp(base_g, 255.0, glyph_alpha);
            let fg_b = lerp(base_b, 255.0, glyph_alpha);

            if bg_composite.is_some() {
                let out_r = lerp(bg_r, fg_r, shape_alpha).round().clamp(0.0, 255.0) as u32;
                let out_g = lerp(bg_g, fg_g, shape_alpha).round().clamp(0.0, 255.0) as u32;
                let out_b = lerp(bg_b, fg_b, shape_alpha).round().clamp(0.0, 255.0) as u32;
                out[(y * size + x) as usize] = (out_r << 16) | (out_g << 8) | out_b;
            } else {
                let out_r = (fg_r * shape_alpha).round().clamp(0.0, 255.0) as u32;
                let out_g = (fg_g * shape_alpha).round().clamp(0.0, 255.0) as u32;
                let out_b = (fg_b * shape_alpha).round().clamp(0.0, 255.0) as u32;
                let out_a = (shape_alpha * 255.0).round().clamp(0.0, 255.0) as u32;
                out[(y * size + x) as usize] =
                    (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
            }
        }
    }
    out
}

/// Creates a crisp 32x32 flat-color squircle tray icon for Vietnamese (V) or English (E).
pub fn create_gradient_tray_icon(is_vi: bool) -> HICON {
    const SIZE: i32 = 32;
    let rendered = render_squircle_pixels(SIZE, is_vi, None);

    unsafe {
        let hdc_screen = windows_sys::Win32::Graphics::Gdi::GetDC(ptr::null_mut());
        let hdc_mem = CreateCompatibleDC(hdc_screen);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed()],
        };

        let mut bits_ptr: *mut core::ffi::c_void = ptr::null_mut();
        let hbm_color = CreateDIBSection(
            hdc_mem,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            ptr::null_mut(),
            0,
        );

        if hbm_color.is_null() || bits_ptr.is_null() {
            if !hdc_mem.is_null() {
                DeleteDC(hdc_mem);
            }
            windows_sys::Win32::Graphics::Gdi::ReleaseDC(ptr::null_mut(), hdc_screen);
            return ptr::null_mut();
        }

        let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u32, rendered.len());
        pixels.copy_from_slice(&rendered);

        let hbm_mask = CreateBitmap(SIZE, SIZE, 1, 1, ptr::null());
        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&icon_info);

        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DeleteObject(hbm_color);
        DeleteDC(hdc_mem);
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(ptr::null_mut(), hdc_screen);

        hicon
    }
}

/// Creates a crisp 32x32 ARGB tray badge icon matching the flat-color squircle design.
pub fn create_badge_icon(letter: char, _bg_rgb: u32) -> HICON {
    create_gradient_tray_icon(letter.eq_ignore_ascii_case(&'V'))
}

/// Paints the anti-aliased flat-color squircle logo badge directly onto `hdc` at `(x, y)`
/// composited over `bg_rgb` (`0xRRGGBB`).
pub fn paint_logo_badge(hdc: HDC, x: i32, y: i32, size: i32, is_vi: bool, bg_rgb: u32) {
    if size <= 0 || hdc.is_null() {
        return;
    }
    let pixels = render_squircle_pixels(size, is_vi, Some(bg_rgb));
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed()],
        };
        SetDIBitsToDevice(
            hdc,
            x,
            y,
            size as u32,
            size as u32,
            0,
            0,
            0,
            size as u32,
            pixels.as_ptr() as *const core::ffi::c_void,
            &bmi,
            DIB_RGB_COLORS,
        );
    }
}
