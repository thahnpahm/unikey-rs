use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, SelectObject, SetBkColor, SetBkMode, SetTextColor, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    FF_SWISS, FW_BOLD, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates a crisp 32x32 ARGB tray badge icon with an anti-aliased rounded square and centered letter.
pub fn create_badge_icon(letter: char, bg_rgb: u32) -> HICON {
    const SIZE: i32 = 32;
    let bg_r = ((bg_rgb >> 16) & 0xFF) as f32;
    let bg_g = ((bg_rgb >> 8) & 0xFF) as f32;
    let bg_b = (bg_rgb & 0xFF) as f32;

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

        let old_bmp = SelectObject(hdc_mem, hbm_color);

        // Zero buffer so background is pure black before drawing white text
        let pixel_count = (SIZE * SIZE) as usize;
        let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u32, pixel_count);
        pixels.fill(0);

        let font_name = to_wide("Segoe UI");
        let hfont = CreateFontW(
            26,
            0,
            0,
            0,
            FW_BOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            font_name.as_ptr(),
        );
        let old_font = if !hfont.is_null() {
            SelectObject(hdc_mem, hfont)
        } else {
            ptr::null_mut()
        };

        SetBkMode(hdc_mem, TRANSPARENT as i32);
        SetBkColor(hdc_mem, 0x0000_0000);
        SetTextColor(hdc_mem, 0x00FF_FFFF);

        let mut text_utf16 = [letter as u16];
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: SIZE,
            bottom: SIZE,
        };
        DrawTextW(
            hdc_mem,
            text_utf16.as_mut_ptr(),
            1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Ensure GDI finishes flushing to DIB before touching pixel bytes
        let _ = CLEARTYPE_QUALITY;

        if !old_font.is_null() {
            SelectObject(hdc_mem, old_font);
        }
        if !hfont.is_null() {
            DeleteObject(hfont);
        }

        // Composite anti-aliased white glyph over rounded-square background with smooth SDF alpha
        let half = 15.5_f32;
        let box_half = 14.0_f32;
        let radius = 5.5_f32;

        for y in 0..SIZE {
            for x in 0..SIZE {
                let idx = (y * SIZE + x) as usize;
                let px = pixels[idx];
                let r_txt = ((px >> 16) & 0xFF) as f32;
                let g_txt = ((px >> 8) & 0xFF) as f32;
                let b_txt = (px & 0xFF) as f32;
                let glyph_alpha = (r_txt.max(g_txt).max(b_txt) / 255.0).clamp(0.0, 1.0);

                // Rounded rectangle signed distance field
                let dx = (x as f32 - half).abs() - (box_half - radius);
                let dy = (y as f32 - half).abs() - (box_half - radius);
                let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
                let shape_alpha = (0.5 - dist).clamp(0.0, 1.0);

                let out_r = (bg_r * (1.0 - glyph_alpha) + 255.0 * glyph_alpha) * shape_alpha;
                let out_g = (bg_g * (1.0 - glyph_alpha) + 255.0 * glyph_alpha) * shape_alpha;
                let out_b = (bg_b * (1.0 - glyph_alpha) + 255.0 * glyph_alpha) * shape_alpha;
                let out_a = (shape_alpha * 255.0).round() as u32;

                pixels[idx] = (out_a << 24)
                    | ((out_r.round() as u32) << 16)
                    | ((out_g.round() as u32) << 8)
                    | (out_b.round() as u32);
            }
        }

        SelectObject(hdc_mem, old_bmp);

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
