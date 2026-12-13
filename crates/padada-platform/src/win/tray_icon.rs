//! 通知区图标的像素来源：按任务栏深浅选单色托盘图，失败再退回 exe 图标。

use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetSystemMetrics, LoadIconW, ICONINFO, SM_CXSMICON,
};

/// 单色品牌图优先；画不出来再用 exe 资源图标，最后退回系统应用程序图标。
/// 空句柄交给 `Shell_NotifyIcon` 会一直失败。
pub(super) unsafe fn load() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let themed = themed_icon();
    if !themed.is_null() {
        return themed;
    }
    let module = GetModuleHandleW(std::ptr::null());
    let embedded = LoadIconW(module, 1 as *const u16);
    if !embedded.is_null() {
        return embedded;
    }
    system_icon()
}

/// 系统应用程序图标。自绘图标被通知区拒绝时用它再挂一次。
pub(super) unsafe fn system_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    // IDI_APPLICATION
    LoadIconW(std::ptr::null_mut(), 32512 as *const u16)
}

/// 托盘单色图标：浅色任务栏用深色图形，深色任务栏用白色图形。
/// 资源优先于 exe 图标，避免彩色应用图标在通知区被系统压暗/裁切。
unsafe fn themed_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
    let Some(rgba) = tray_pixels(side) else {
        return std::ptr::null_mut();
    };
    icon_from_bgra(side, &rgba)
}

fn tray_pixels(side: u32) -> Option<Vec<u8>> {
    let light_taskbar = crate::win::theme::taskbar_uses_light_theme().unwrap_or(true);
    let bytes: &[u8] = if side <= 16 {
        if light_taskbar {
            include_bytes!("../../assets/tray/tray-light-16.png")
        } else {
            include_bytes!("../../assets/tray/tray-dark-16.png")
        }
    } else if light_taskbar {
        include_bytes!("../../assets/tray/tray-light-32.png")
    } else {
        include_bytes!("../../assets/tray/tray-dark-32.png")
    };
    let src = image::load_from_memory(bytes).ok()?;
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
