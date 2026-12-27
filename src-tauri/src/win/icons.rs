use std::ffi::c_void;
use std::mem::{size_of, zeroed};

use base64::Engine as _;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetObjectW, PatBlt, SelectObject,
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLACKNESS, DIB_RGB_COLORS, WHITENESS,
};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, GetIconInfo, ICONINFO, DI_NORMAL,
};

use super::util::to_wide;

/// Extracts the large shell icon of a file and returns it as a PNG data URL.
pub fn icon_data_url(path: &str) -> Option<String> {
    let png = extract_png(path)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Some(format!("data:image/png;base64,{}", b64))
}

fn extract_png(path: &str) -> Option<Vec<u8>> {
    unsafe {
        let wide = to_wide(path);
        let mut shfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            FILE_ATTRIBUTE_NORMAL,
            &mut shfi,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || shfi.hIcon == 0 {
            return None;
        }
        let result = hicon_to_png(shfi.hIcon);
        DestroyIcon(shfi.hIcon);
        result
    }
}

unsafe fn hicon_to_png(hicon: isize) -> Option<Vec<u8>> {
    let mut ii: ICONINFO = zeroed();
    if GetIconInfo(hicon, &mut ii) == 0 {
        return None;
    }
    let mut bm: BITMAP = zeroed();
    let mut width: i32 = 32;
    let mut height: i32 = 32;
    if ii.hbmColor != 0
        && GetObjectW(
            ii.hbmColor,
            size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut c_void,
        ) != 0
        && bm.bmWidth > 0
        && bm.bmHeight > 0
    {
        width = bm.bmWidth;
        height = bm.bmHeight;
    }
    let w = width as usize;
    let h = height as usize;

    let hdc = CreateCompatibleDC(0);
    if hdc == 0 {
        cleanup_bitmaps(ii.hbmColor, ii.hbmMask);
        return None;
    }

    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height, // top-down
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
    if dib == 0 || bits.is_null() {
        DeleteDC(hdc);
        cleanup_bitmaps(ii.hbmColor, ii.hbmMask);
        return None;
    }
    let old = SelectObject(hdc, dib);

    // Pass 1: draw over black.
    PatBlt(hdc, 0, 0, width, height, BLACKNESS);
    DrawIconEx(hdc, 0, 0, hicon, width, height, 0, 0, DI_NORMAL);
    let black: Vec<u8> = std::slice::from_raw_parts(bits as *const u8, w * h * 4).to_vec();

    // Pass 2: draw over white.
    PatBlt(hdc, 0, 0, width, height, WHITENESS);
    DrawIconEx(hdc, 0, 0, hicon, width, height, 0, 0, DI_NORMAL);
    let white: Vec<u8> = std::slice::from_raw_parts(bits as *const u8, w * h * 4).to_vec();

    SelectObject(hdc, old);
    DeleteObject(dib);
    DeleteDC(hdc);
    cleanup_bitmaps(ii.hbmColor, ii.hbmMask);

    let mut rgba: Vec<u8> = vec![0; w * h * 4];
    for i in 0..w * h {
        let o = i * 4;
        // BGRA layout in DIB
        let b_b = black[o] as i32;
        let b_g = black[o + 1] as i32;
        let b_r = black[o + 2] as i32;
        let w_b = white[o] as i32;
        let w_g = white[o + 1] as i32;
        let w_r = white[o + 2] as i32;
        let diff = ((w_r - b_r) + (w_g - b_g) + (w_b - b_b)) / 3;
        let alpha = (255 - diff).clamp(0, 255);
        if alpha == 0 {
            continue;
        }
        let un = |v: i32| -> u8 { ((v * 255 + alpha / 2) / alpha).clamp(0, 255) as u8 };
        rgba[o] = un(b_r);
        rgba[o + 1] = un(b_g);
        rgba[o + 2] = un(b_b);
        rgba[o + 3] = alpha as u8;
    }

    let mut out: Vec<u8> = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
        writer.finish().ok()?;
    }
    Some(out)
}

unsafe fn cleanup_bitmaps(color: isize, mask: isize) {
    if color != 0 {
        DeleteObject(color);
    }
    if mask != 0 {
        DeleteObject(mask);
    }
}
