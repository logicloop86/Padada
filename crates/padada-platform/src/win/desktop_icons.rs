//! Resolve only the desktop list view, never file explorer windows.
use crate::api::WindowInfo;
use padada_core::Rect;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::{
    Foundation::HWND,
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
        Variant::VARIANT,
    },
    UI::{
        Accessibility::{AccessibleObjectFromWindow, IAccessible},
        WindowsAndMessaging::{FindWindowExW, IsWindowVisible, OBJID_CLIENT},
    },
};

fn icon_view() -> Option<HWND> {
    // Explorer hosts SHELLDLL_DefView under Progman or a WorkerW.
    for class in [w!("Progman"), w!("WorkerW")] {
        let mut after = None;
        // SAFETY: constant class names, handles returned by the window manager.
        unsafe {
            while let Ok(parent) = FindWindowExW(None, after, class, PCWSTR::null()) {
                after = Some(parent);
                let Ok(view) =
                    FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null())
                else {
                    continue;
                };
                if let Ok(list) =
                    FindWindowExW(Some(view), None, w!("SysListView32"), PCWSTR::null())
                {
                    if IsWindowVisible(list).as_bool() {
                        return Some(list);
                    }
                }
            }
        }
    }
    None
}

fn icon_rect(screen: Rect, scale: f32, [x, y, w, h]: [i32; 4]) -> Option<Rect> {
    if w <= 0 || h <= 0 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let rect = Rect::new(
        x as f32 / scale,
        y as f32 / scale,
        w as f32 / scale,
        h as f32 / scale,
    )
    .intersect(screen);
    (rect.w > 0.0 && rect.h > 0.0).then_some(rect)
}

// Request only item bounds and labels in one UI Automation call. This also
// works with desktop views that expose virtual children instead of MSAA IDs.
fn automation_items(
    hwnd: HWND,
    screen: Rect,
    scale: f32,
) -> windows::core::Result<Vec<WindowInfo>> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_BoundingRectanglePropertyId,
        UIA_ControlTypePropertyId, UIA_ListItemControlTypeId, UIA_NamePropertyId,
    };
    // SAFETY: caller initialized COM on this worker. Read cached values locally.
    unsafe {
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let view = api.ElementFromHandle(hwnd)?;
        let cache = api.CreateCacheRequest()?;
        cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
        cache.AddProperty(UIA_NamePropertyId)?;
        cache.AddProperty(UIA_ControlTypePropertyId)?;
        let items =
            view.FindAllBuildCache(TreeScope_Descendants, &api.CreateTrueCondition()?, &cache)?;
        let mut rows = Vec::new();
        for i in 0..items.Length()? {
            let Ok(item) = items.GetElement(i) else {
                continue;
            };
            if item.CachedControlType().ok() != Some(UIA_ListItemControlTypeId) {
                continue;
            }
            let Ok(r) = item.CachedBoundingRectangle() else {
                continue;
            };
            let bounds = [r.left, r.top, r.right - r.left, r.bottom - r.top];
            if let Some(rect) = icon_rect(screen, scale, bounds) {
                rows.push(WindowInfo {
                    rect,
                    title: item.CachedName().map(|s| s.to_string()).unwrap_or_default(),
                    app: "Desktop".into(),
                });
            }
        }
        Ok(rows)
    }
}

/// Called once per screenshot on the window enumeration worker. No COM
/// objects cross threads and the pointer-move path only reads rectangles.
pub fn desktop_icons(screen: Rect, scale: f32) -> Vec<WindowInfo> {
    let Some(hwnd) = icon_view() else {
        return Vec::new();
    };
    list_items(hwnd, screen, scale)
}

fn list_items(hwnd: HWND, screen: Rect, scale: f32) -> Vec<WindowInfo> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: balanced on the same thread after releasing IAccessible.
            unsafe { CoUninitialize() };
        }
    }
    let mut rows = Vec::new();
    // SAFETY: the interface ID matches the returned owned pointer. MSAA
    // uses one-based child IDs for list view items and screen pixel bounds.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return rows;
        }
        let _apartment = Apartment;
        let icons = automation_items(hwnd, screen, scale);
        if let Ok(icons) = icons {
            if !icons.is_empty() {
                return icons;
            }
        }
        let mut raw = std::ptr::null_mut();
        let res =
            AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw);
        if res.is_err() || raw.is_null() {
            return rows;
        }
        let list = IAccessible::from_raw(raw);
        let count = list.accChildCount().unwrap_or(0);
        for id in 1..=count {
            let mut bounds = [0; 4];
            let [x, y, width, height] = &mut bounds;
            let child = VARIANT::from(id);
            if list.accLocation(x, y, width, height, &child).is_err() {
                continue;
            }
            if let Some(rect) = icon_rect(screen, scale, bounds) {
                rows.push(WindowInfo {
                    rect,
                    title: list
                        .get_accName(&child)
                        .map(|s| s.to_string())
                        .unwrap_or_default(),
                    app: "Desktop".into(),
                });
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::window_at;
    use padada_core::Pt;

    #[test]
    fn icon_coordinates_and_occlusion() {
        let screen = Rect::new(-960., 0., 960., 540.);
        let rect = icon_rect(screen, 2., [-1900, 40, 100, 120]).unwrap();
        assert_eq!(rect, Rect::new(-950., 20., 50., 60.));
        assert!(icon_rect(screen, 2., [20, 40, 100, 100]).is_none());
        let rows = [
            WindowInfo {
                rect: Rect::new(-930., 0., 400., 300.),
                title: "window".into(),
                app: String::new(),
            },
            WindowInfo {
                rect,
                title: "icon".into(),
                app: String::new(),
            },
        ];
        assert_eq!(window_at(&rows, Pt::new(-940., 40.)).unwrap().title, "icon");
        assert_eq!(
            window_at(&rows, Pt::new(-920., 40.)).unwrap().title,
            "window"
        );
        assert!(window_at(&rows, Pt::new(-955., 40.)).is_none());
    }

    #[test]
    #[ignore = "requires a Windows desktop session"]
    fn native_list_view() {
        use std::ptr::null_mut;
        use windows_sys::Win32::UI::{Controls::*, WindowsAndMessaging::*};
        // A private list view on this thread exercises the same accessibility
        // providers without depending on the user's wallpaper or desktop files.
        unsafe {
            InitCommonControls();
            let list = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("SysListView32").0,
                w!("Padada icon test").0,
                WS_POPUP | LVS_ICON,
                -3000,
                -3000,
                600,
                400,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!list.is_null());
            for (i, name) in ["Alpha", "Beta"].iter().enumerate() {
                let mut text: Vec<_> = name.encode_utf16().chain(Some(0)).collect();
                let item = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: i as i32,
                    pszText: text.as_mut_ptr(),
                    ..Default::default()
                };
                assert_eq!(
                    SendMessageW(list, LVM_INSERTITEMW, 0, &item as *const _ as isize),
                    i as isize
                );
            }
            ShowWindow(list, SW_SHOWNOACTIVATE);
            let handle = list as usize;
            let worker = std::thread::spawn(move || {
                list_items(
                    HWND(handle as _),
                    Rect::new(-5000., -5000., 10000., 10000.),
                    1.,
                )
            });
            let start = std::time::Instant::now();
            while !worker.is_finished() && start.elapsed().as_secs() < 8 {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            DestroyWindow(list);
            assert!(worker.is_finished());
            let rows = worker.join().unwrap();
            assert_eq!(rows.len(), 2);
            assert_ne!(rows[0].rect, rows[1].rect);
            assert_eq!(rows[0].title, "Alpha");
            assert_eq!(rows[1].title, "Beta");
        }
    }

    #[test]
    #[ignore = "requires a Windows desktop with visible icons"]
    fn live_desktop() {
        let rows = desktop_icons(Rect::new(-20000., -20000., 40000., 40000.), 1.);
        eprintln!("desktop icon count: {}", rows.len());
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.rect.w > 0. && r.rect.h > 0.));
    }
}
