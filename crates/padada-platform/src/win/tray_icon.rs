//! 通知区图标的像素来源。品牌图优先，画不出来再退回 exe 资源和图标。

use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetSystemMetrics, LoadIconW, ICONINFO, SM_CXSMICON,
};

/// 品牌图优先；画不出来就用 exe 里的图标资源，再不行用系统应用程序图标。
/// 空句柄交给 `Shell_NotifyIcon` 会一直失败。
pub(super) unsafe fn load() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    // 优先用 exe 里由 RC 编译进去的图标：它是 Windows 自己生成的 HICON，
    // 尺寸/预乘/掩码都由资源编译器处理，不存在自绘 DIB 在通知区被画成
    // 透明块的风险。自绘品牌图只作为没有资源时的兜底。
    let module = GetModuleHandleW(std::ptr::null());
    let embedded = LoadIconW(module, 1 as *const u16);
    if !embedded.is_null() {
        return embedded;
    }
    let drawn = brand_icon();
    if !drawn.is_null() {
        return drawn;
    }
    system_icon()
}

/// 系统应用程序图标。自绘图标被通知区拒绝时用它再挂一次。
pub(super) unsafe fn system_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    // IDI_APPLICATION
    LoadIconW(std::ptr::null_mut(), 32512 as *const u16)
}

/// 托盘图标用关于页同一张品牌图，缩到系统小图标的像素尺寸。
///
/// 蒙版必须全 0。`CreateBitmap` 传空指针时位图内容是未初始化的，
/// 托盘会把那些随机位当成透明，图标就发花。
unsafe fn brand_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
    let Some(rgba) = brand_pixels(side) else {
        return std::ptr::null_mut();
    };
    icon_from_bgra(side, &rgba)
}

fn brand_pixels(side: u32) -> Option<Vec<u8>> {
    let src = image::load_from_memory(include_bytes!(
        "../../../padada-ui/assets/brand/app-icon.png"
    ))
    .ok()?;
    let fitted = src.resize_exact(side, side, image::imageops::FilterType::Lanczos3);
    let rgba = fitted.to_rgba8();
    let mut bgra = Vec::with_capacity((side * side * 4) as usize);
    for px in rgba.pixels() {
        let a = px[3] as u16;
        // 托盘要的是预乘 BGRA，否则圆角边缘会出一圈黑边。
        bgra.push((px[2] as u16 * a / 255) as u8);
        bgra.push((px[1] as u16 * a / 255) as u8);
        bgra.push((px[0] as u16 * a / 255) as u8);
        bgra.push(px[3]);
    }
    Some(bgra)
}

unsafe fn icon_from_bgra(
    side: u32,
    bgra: &[u8],
) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side as i32,
            biHeight: -(side as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        },
        ..std::mem::zeroed()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let color = CreateDIBSection(
        std::ptr::null_mut(),
        &mut info,
        DIB_RGB_COLORS,
        &mut bits,
        std::ptr::null_mut(),
        0,
    );
    if color.is_null() || bits.is_null() {
        return std::ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    let mask_stride = ((side as usize + 31) / 32) * 4;
    let mask_bits = vec![0u8; mask_stride * side as usize];
    let mask = CreateBitmap(side as i32, side as i32, 1, 1, mask_bits.as_ptr().cast());
    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    let icon = CreateIconIndirect(&icon_info);
    DeleteObject(color);
    DeleteObject(mask);
    icon
}
