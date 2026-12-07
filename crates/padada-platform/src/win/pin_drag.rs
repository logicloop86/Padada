//! 贴图拖出（Windows）：临时 PNG + Shell SHDoDragDrop。
//!
//! 手工实现一个最小 IDropSource（只处理左键释放/Esc），避免依赖
//! windows crate 的 COM 宏版本。临时文件拖放后保留 60 秒再清理。

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::RgbaImage;
use windows::core::{BOOL, GUID, HRESULT, HSTRING, Interface};
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, E_NOINTERFACE, S_OK,
};
use windows::Win32::System::Com::{CoInitializeEx, IDataObject, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Ole::{
    IDropSource, OleInitialize, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{
    SHCreateItemFromParsingName, SHDoDragDrop, BHID_DataObject, IShellItem,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::api::{DragBackend, PlatformError};

#[repr(C)]
struct DropSourceVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_continue_drag:
        unsafe extern "system" fn(*mut c_void, BOOL, MODIFIERKEYS_FLAGS) -> HRESULT,
    give_feedback: unsafe extern "system" fn(*mut c_void, DROPEFFECT) -> HRESULT,
}

#[repr(C)]
struct DropSourceObj {
    vtbl: *const DropSourceVtbl,
    refs: AtomicU32,
}

unsafe extern "system" fn query_interface(
    this: *mut c_void,
    iid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if iid.is_null() || ppv.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IDropSource::IID || *iid == windows::core::IUnknown::IID {
        *ppv = this;
        add_ref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    let obj = &*(this as *const DropSourceObj);
    obj.refs.fetch_add(1, Ordering::AcqRel) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let obj = &*(this as *const DropSourceObj);
    if obj.refs.fetch_sub(1, Ordering::AcqRel) == 1 {
        drop(Box::from_raw(this as *mut DropSourceObj));
        0
    } else {
        obj.refs.load(Ordering::Acquire)
    }
}

unsafe extern "system" fn query_continue_drag(
    _this: *mut c_void,
    escape: BOOL,
    _keys: MODIFIERKEYS_FLAGS,
) -> HRESULT {
    if escape.as_bool() {
        DRAGDROP_S_CANCEL
    } else {
        let down = unsafe { (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 };
        if down {
            S_OK
        } else {
            DRAGDROP_S_DROP
        }
    }
}

unsafe extern "system" fn give_feedback(_this: *mut c_void, _effect: DROPEFFECT) -> HRESULT {
    S_OK
}

static DROP_SOURCE_VTBL: DropSourceVtbl = DropSourceVtbl {
    query_interface,
    add_ref,
    release,
    query_continue_drag,
    give_feedback,
};

fn drop_source() -> IDropSource {
    let obj = Box::new(DropSourceObj {
        vtbl: &DROP_SOURCE_VTBL,
        refs: AtomicU32::new(1),
    });
    unsafe { IDropSource::from_raw(Box::into_raw(obj) as *mut c_void) }
}

pub struct WinDrag;

impl DragBackend for WinDrag {
    fn supported(&self) -> bool {
        true
    }

    fn drag_out(&self, _title: &str, image: &RgbaImage) -> Result<(), PlatformError> {

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "padada-drag-{}-{stamp}.png",
            std::process::id()
        ));
        image
            .save(&path)
            .map_err(|e| PlatformError::Failed(anyhow::Error::msg(format!("写临时图片失败：{e}"))))?;

        let path_for_cleanup = path.clone();
        let path_h = HSTRING::from(path.to_string_lossy().as_ref());
        let effect = unsafe {
            let _ = OleInitialize(None);
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

            let class = HSTRING::from("STATIC");
            let win_title = HSTRING::from("padada-drag-source");
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                &class,
                &win_title,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .map_err(|e| {
                PlatformError::Failed(anyhow::Error::msg(format!("创建拖放窗口失败：{e}")))
            })?;

            let item: IShellItem = SHCreateItemFromParsingName(&path_h, None).map_err(|e| {
                PlatformError::Failed(anyhow::Error::msg(format!("创建拖放项失败：{e}")))
            })?;
            let data: IDataObject = item.BindToHandler(None, &BHID_DataObject).map_err(|e| {
                PlatformError::Failed(anyhow::Error::msg(format!("取拖放数据失败：{e}")))
            })?;
            let source = drop_source();
            let effect =
                SHDoDragDrop(Some(hwnd), &data, &source, DROPEFFECT_COPY).map_err(|e| {
                    PlatformError::Failed(anyhow::Error::msg(format!("拖放失败：{e}")))
                });
            let _ = DestroyWindow(hwnd);
            effect?
        };

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            let _ = std::fs::remove_file(path_for_cleanup);
        });

        if effect == DROPEFFECT_NONE {
            Err(PlatformError::Failed(anyhow::Error::msg(
                "拖放没有落到接收方",
            )))
        } else {
            Ok(())
        }
    }
}