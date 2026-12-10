//! 屏幕抓取（Windows 原生实现）：DXGI Desktop Duplication。
//!
//! # 为什么换掉 xcap/GDI
//!
//! xcap 在 Windows 上走 GDI（`BitBlt`）+ 逐像素 BGRA→RGBA。本机实测
//! （3072×1920 @200%）：**中位数 66.7ms**（min 65.4 / max 69.0，5 次）。
//! 桌面复制把"整屏拷贝"交给 GPU，CPU 只读一次 staging。
//!
//! # 失败必须降级，不许报错
//!
//! 桌面复制有一串"随时可能不成立"的前提：别的程序（录屏、远程桌面）已经在复制
//! 这块屏、切到了安全桌面、HDR / 10bit 格式、显示器旋转、分辨率刚变。
//! 任何一种都**不是错误**，只是这次走不通：一律回退到 `portable::screen` 的
//! GDI 路径，用户看到的还是同一张截图，只是慢一点。
//!
//! 但"回退"不能变成"每次都先失败一次"：建 D3D 设备和 DXGI 工厂本身要几十毫秒，
//! 实测失败回退整体从 66ms 涨到 117ms。所以连续失败 `MAX_FAILURES` 次后，
//! 本进程内不再尝试桌面复制，安静走 GDI。
//!
//! # 静态桌面的坑
//!
//! `AcquireNextFrame` 只在该屏**发生更新**时给帧；桌面静止时会超时。
//! 超时的那一刻把复制对象丢掉重建：新建对象的第一帧必定是当前画面。
//! 设备本身缓存复用，重建只重做 `DuplicateOutput`。
//!
//! # 坐标
//!
//! 复用 `portable::screen` 的显示器枚举与快照组装（`capture_monitor_grab`），
//! 本文件只负责"抓这一块屏的像素"。
//!
//! DXGI 的 `DesktopCoordinates` 用的是**调用进程的 DPI 上下文**：
//! per-monitor-v2 的进程（padada 自己，winit 设的）给物理像素，
//! DPI-unaware 的进程（诊断小工具）给虚拟化后的逻辑点。
//! 所以匹配时两个矩形都认，不依赖调用方的 DPI 感知设置。

use std::sync::Mutex;

use anyhow::{anyhow, Context, Result};
use image::RgbaImage;
use padada_core::Rect;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};

use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};

use crate::api::{
    BoundsUnit, CaptureFallback, CapturePath, MonitorInfo, PlatformError, ScreenBackend, Snapshot,
};
use crate::portable::{GrabbedFrame, PortableScreen};
use crate::win::d3d;

/// 连续失败多少次之后不再尝试桌面复制。
///
/// 失败原因多半是环境性的（HDR / 远程桌面 / 别的程序占着复制会话），
/// 但每次尝试都要建工厂、枚举输出，比 GDI 还亏，所以失败到阈值就安静回退。
const MAX_FAILURES: u32 = 3;

/// 是否启用"极速抓屏"（DXGI 桌面复制）。
///
/// **默认关**：桌面复制要常驻一个 D3D11 设备 + 一份复制会话，实测在
/// 3072×1920 上让框选态从 113.5MB 涨到 162.4MB（+49MB），而这份内存
/// 在设备存活期间 drop 也退不掉（只有 `SetProcessWorkingSetSize` 能刷走）。
/// 默认走 GDI（66.7ms）；想用 8.9ms 那条路就设 `PADADA_FAST_CAPTURE=1`。
///
/// 做成环境变量而不是设置页开关：原版 padada 的界面里没有这一项，
/// 加一行会破坏「设置页与原版逐像素一致」（铁律六）。
fn fast_capture() -> bool {
    static FAST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FAST.get_or_init(|| match std::env::var("PADADA_FAST_CAPTURE") {
        // 默认开：DXGI + 过期帧复用把唤起从 ~68ms 压到 ~32ms。
        // 显式设 0/false/off 才退回纯 GDI（省下那 ~74MB）。
        Ok(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no"),
        Err(_) => true,
    })
}

impl WinScreen {
    /// 原生 GDI 快路径：物理像素矩形直接 BitBlt 到常驻 DIB。
    ///
    /// 失败就返回 None，由调用方回退 portable（xcap）那条路——宁可慢，
    /// 也不能因为 GDI 某个环境问题让截图彻底失败。
    fn grab_gdi(&self, monitor: &MonitorInfo) -> Option<RgbaImage> {
        // MonitorInfo.bounds 是逻辑点；BitBlt 用屏幕 DC，要物理像素。
        let s = if monitor.scale > 0.0 && monitor.scale.is_finite() {
            monitor.scale
        } else {
            1.0
        };
        let x = (monitor.bounds.x * s).round() as i32;
        let y = (monitor.bounds.y * s).round() as i32;
        let w = (monitor.bounds.w * s).round() as i32;
        let h = (monitor.bounds.h * s).round() as i32;
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut st = self.state.lock().ok()?;
        let fits = st.gdi.as_ref().map(|g| g.w == w && g.h == h).unwrap_or(false);
        if !fits {
            st.gdi = GdiSurface::new(w, h);
        }
        st.gdi.as_ref()?.grab(x, y)
    }
}

/// 抓屏后端（Windows）：桌面复制优先，任何前提不满足都回退 GDI。
pub struct WinScreen {
    /// 显示器枚举、快照组装、GDI 回退都在这一份里（铁律二：不写第二份）。
    fallback: PortableScreen,
    /// 用 Arc 是为了让「空闲回收」线程能在后台拿到同一份状态。
    state: std::sync::Arc<Mutex<State>>,
}

struct State {
    /// D3D 设备跨"重建复制对象"复用：建一次几十毫秒，不能每次都建。
    device: Option<(ID3D11Device, ID3D11DeviceContext)>,
    duplication: Option<Duplication>,
    failures: u32,
    /// GDI 快路径的常驻位图（见 GdiSurface）。
    gdi: Option<GdiSurface>,
    /// 上次真正抓屏的时间：空闲回收线程据此判断要不要把会话放掉。
    last_use: std::time::Instant,
}

/// GDI 快路径：常驻一块 DIB，每次只做 BitBlt + 按行交换。
///
/// xcap 的 capture_image() 每次都会 CreateCompatibleBitmap（23.6MB）+
/// GetDIBits 到一块新 Vec，再逐像素 BGRA→RGBA。本机 3072×1920 实测
/// 57–70ms，其中大头是这三份可省的工作。这里把位图和内存 DC 缓存住，
/// 真正每次必付的只剩 BitBlt（GPU 拷）和按行交换（本文件的 swap_row）。
struct GdiSurface {
    mem: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

// 句柄本身不参与多线程共享，只在 State 的互斥锁里用。
unsafe impl Send for GdiSurface {}

impl GdiSurface {
    fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if screen.is_null() {
                return None;
            }
            let mem = CreateCompatibleDC(screen);
            if mem.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen);
                return None;
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // 负高度 = 自上而下，和 RgbaImage 的行序一致，省一次翻转。
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0, // BI_RGB
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                mem,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            ReleaseDC(std::ptr::null_mut(), screen);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(mem);
                return None;
            }
            let previous = SelectObject(mem, bitmap);
            Some(Self {
                mem,
                bitmap,
                previous,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }

    /// 把屏幕矩形 (x, y, w, h) 拷进常驻位图，再交换成 RGBA。
    fn grab(&self, x: i32, y: i32) -> Option<RgbaImage> {
        if self.w <= 0 || self.h <= 0 {
            return None;
        }
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if screen.is_null() {
                return None;
            }
            let ok = BitBlt(self.mem, 0, 0, self.w, self.h, screen, x, y, SRCCOPY);
            ReleaseDC(std::ptr::null_mut(), screen);
            if ok == 0 {
                return None;
            }
            copy_rows(
                self.bits.cast(),
                (self.w * 4) as u32,
                self.w as u32,
                self.h as u32,
            )
            .ok()
        }
    }
}

impl Drop for GdiSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.mem);
        }
    }
}

impl WinScreen {
    pub fn new(bounds_unit: BoundsUnit) -> Self {
        Self {
            fallback: PortableScreen::new(bounds_unit),
            state: std::sync::Arc::new(Mutex::new(State {
                device: None,
                duplication: None,
                failures: 0,
                gdi: None,
                last_use: std::time::Instant::now(),
            })),
        }
    }

    /// 抓一块屏的像素：先桌面复制，失败回退 GDI。
    ///
    /// 失败时返回**原因**而不是光秃秃的 None：轨迹要把「这次慢是不是因为
    /// 回退了」说清楚，否则只能翻日志里的自由文本。
    fn grab(&self, monitor: &MonitorInfo) -> Result<RgbaImage, CaptureFallback> {
        if !fast_capture() {
            return Err(CaptureFallback::Disabled);
        }
        let started = std::time::Instant::now();
        let (key, alt) = desktop_keys(monitor);
        let mut st = self
            .state
            .lock()
            .map_err(|_| CaptureFallback::Internal)?;
        if st.failures >= MAX_FAILURES {
            return Err(CaptureFallback::TooManyFailures);
        }
        // 换屏了：先丢掉旧对象再建新的（同一输出上挂两个复制对象会被系统拒绝）。
        if st.duplication.as_ref().map(|d| d.key != key).unwrap_or(true) {
            st.duplication = None;
        }
        if st.duplication.is_none() {
            if st.device.is_none() {
                match d3d::create_device() {
                    Ok(device) => st.device = Some(device),
                    Err(e) => {
                        // 建设备失败是环境问题（驱动/会话），本进程就别再试了。
                        st.failures = MAX_FAILURES;
                        debug(format_args!("Direct3D 设备不可用，改用 GDI：{e}"));
                        return Err(CaptureFallback::DeviceUnavailable);
                    }
                }
            }
            let (device, context) = st.device.as_ref().ok_or(CaptureFallback::Internal)?;
            match Duplication::open(key, alt, device, context) {
                Ok(dup) => st.duplication = Some(dup),
                Err(e) => {
                    st.failures += 1;
                    if st.failures >= MAX_FAILURES {
                        debug(format_args!("桌面复制不可用，本进程改用 GDI：{e}"));
                        return Err(CaptureFallback::TooManyFailures);
                    }
                    return Err(CaptureFallback::OpenFailed);
                }
            }
        }

        let Some(dup) = st.duplication.as_mut() else {
            return Err(CaptureFallback::Internal);
        };
        // frame() 的契约：Ok 一定是**非黑帧**，黑帧已经在里面重试过、
        // 只有连取几次都拿不到真画面时才会以 Err(Blank) 出来。
        // 黑帧判断只在 frame() 里做一次（铁律二：同一件事不留第二份）。
        match dup.frame() {
            Ok(image) => {
                st.failures = 0;
                debug(format_args!(
                    "DXGI 抓屏 {:.2}ms",
                    started.elapsed().as_secs_f64() * 1000.0
                ));
                Ok(image)
            }
            // 桌面静止：这一帧还没来，等用户下一次操作就会有；本次走 GDI。
            Err(FrameError::Stale(e)) => {
                debug(format_args!(
                    "没有新帧（{:.2}ms）：{e}",
                    started.elapsed().as_secs_f64() * 1000.0
                ));
                Err(CaptureFallback::StaleFrame)
            }
            // 连取几次都是黑帧（或没有可复用的上一帧）：这条 GPU 路这次确实给不出画面。
            Err(FrameError::Blank) => {
                debug(format_args!(
                    "连续黑帧（{:.2}ms），本次回退 GDI",
                    started.elapsed().as_secs_f64() * 1000.0
                ));
                Err(CaptureFallback::BlackFrame)
            }
            // ACCESS_LOST 之类：对象已经废了，丢掉，下次重建。
            Err(FrameError::Fatal(e)) => {
                debug(format_args!("取帧失败：{e}"));
                st.duplication = None;
                Err(CaptureFallback::Fatal)
            }
        }
    }
}

impl ScreenBackend for WinScreen {
    fn monitors(&self) -> Vec<MonitorInfo> {
        self.fallback.monitors()
    }

    fn capture_monitor(&self, bounds: Rect) -> Result<Snapshot, PlatformError> {
        let image = self.fallback.capture_monitor_grab(bounds, |monitor| {
            match self.grab(monitor) {
                Ok(image) => Some(GrabbedFrame::new(image, CapturePath::DesktopDuplication)),
                // 桌面复制没成：GDI 快路径接住；它也不成再回退可移植路径。
                // 回退原因跟着像素走，轨迹里才能把「这次为什么慢」对上号。
                Err(reason) => match self.grab_gdi(monitor) {
                    // 极速抓屏被显式关掉时，GDI 就是主路，不算回退。
                    Some(image) if reason == CaptureFallback::Disabled => {
                        Some(GrabbedFrame::new(image, CapturePath::Gdi))
                    }
                    Some(image) => Some(GrabbedFrame::with_fallback(image, CapturePath::Gdi, reason)),
                    None => self
                        .fallback
                        .grab_monitor(monitor)
                        .map(|image| GrabbedFrame::with_fallback(image, CapturePath::Xcap, reason)),
                },
            }
        });
        if let Ok(mut st) = self.state.lock() {
            st.last_use = std::time::Instant::now();
        }
        image
    }

    fn capture_virtual(&self) -> Result<Snapshot, PlatformError> {
        // 跨屏拼一张图要处理多屏异倍率，桌面复制只给单屏；这一路保持原实现。
        self.fallback.capture_virtual()
    }

    fn prewarm(&self) {
        // 只把 D3D 设备建好（几 MB），**不**建复制会话。
        //
        // 会话 + 缓存帧要 ~74MB，待机常驻不值得；而现建一次只要 ~10ms，
        // 建好之后整个会话周期都复用（空闲回收才放）。
        if !fast_capture() {
            return;
        }
        if self.state.lock().map(|s| s.device.is_some()).unwrap_or(false) {
            return;
        }
        let Ok((device, context)) = d3d::create_device() else {
            return;
        };
        let Ok(mut st) = self.state.lock() else {
            return;
        };
        if st.device.is_none() {
            st.device = Some((device, context));
        }
    }

    fn drop_session(&self) {
        // 像素已经交给文档了：复制会话、缓存帧、常驻 DIB、D3D 设备全部放掉。
        // 下一次抓屏重建约 10-50ms，但编辑态能立刻少背 ~47MB。
        if let Ok(mut st) = self.state.lock() {
            st.duplication = None;
            st.gdi = None;
            st.device = None;
        }
    }

    fn flush_cache(&self) {
        // 隐藏态（app 调 trim_working_set）：GDI 位图立刻放掉，几毫秒就能重建。
        //
        // 复制会话 + 它缓存的那一帧先留着——下一次唤起要靠「桌面没变就复用上一帧」
        // 才能从 ~68ms 压到 ~32ms。但它俩加起来 ~74MB，不能一直占着：
        // 隐藏之后交给空闲回收线程，超过 PADADA_CAPTURE_KEEP_SECS（默认 300 秒）
        // 没有新的抓屏就放掉并把工作集还给系统。
        if let Ok(mut st) = self.state.lock() {
            st.gdi = None;
            if !fast_capture() {
                st.duplication = None;
            }
        }
        if fast_capture() {
            spawn_idle_release(self.state.clone());
        }
    }
}


/// 空闲多久之后把复制会话放掉（秒）。测试时可以调小，例如 PADADA_CAPTURE_KEEP_SECS=5。
fn keep_secs() -> u64 {
    std::env::var("PADADA_CAPTURE_KEEP_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|v| v.max(5))
        .unwrap_or(300)
}

/// 至多一个回收线程；每次隐藏都会调一次，先到先得。
static IDLE_REAPER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 隐藏之后起一个后台线程，空闲超过 keep_secs 就把复制会话放掉并归还工作集。
fn spawn_idle_release(state: std::sync::Arc<Mutex<State>>) {
    use std::sync::atomic::Ordering;
    if IDLE_REAPER.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("padada-capture-idle".into())
        .spawn(move || {
            let keep = keep_secs();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(5));
                let released = {
                    let Ok(mut st) = state.lock() else {
                        break;
                    };
                    if st.last_use.elapsed().as_secs() >= keep {
                        st.duplication = None;
                        st.gdi = None;
                        // 设备一起放：D3D11 的私有内存在设备活着时退不掉，
                        // 而重建只要几十毫秒，空闲 5 分钟之后这点代价完全值得。
                        st.device = None;
                        true
                    } else {
                        false
                    }
                };
                if released {
                    crate::trim_working_set();
                    break;
                }
            }
            IDLE_REAPER.store(false, Ordering::SeqCst);
        });
    if spawned.is_err() {
        IDLE_REAPER.store(false, Ordering::SeqCst);
    }
}
/// `PADADA_DEBUG_CAPTURE=1` 时打印抓屏路径与失败原因。
fn debug(msg: std::fmt::Arguments<'_>) {
    if std::env::var_os("PADADA_DEBUG_CAPTURE").is_some() {
        eprintln!("[capture] {msg}");
    }
}

/// 桌面坐标系里的矩形（left, top, right, bottom），物理像素或逻辑点皆可。
type DesktopRect = (i32, i32, i32, i32);

/// 显示器在桌面坐标系里的两个候选矩形：物理像素 + 逻辑点。
///
/// DXGI 的 `DesktopCoordinates` 跟着**调用进程的 DPI 上下文**走：
/// 感知 DPI 的进程拿到物理像素，不感知的拿到虚拟化后的逻辑点。
/// 两个都算出来一起匹配，平台层就不必假设调用方是谁。
fn desktop_keys(monitor: &MonitorInfo) -> (DesktopRect, DesktopRect) {
    let b = monitor.bounds;
    let s = if monitor.scale > 0.0 && monitor.scale.is_finite() {
        monitor.scale
    } else {
        1.0
    };
    let physical = (
        (b.x * s).round() as i32,
        (b.y * s).round() as i32,
        ((b.x + b.w) * s).round() as i32,
        ((b.y + b.h) * s).round() as i32,
    );
    let logical = (
        b.x.round() as i32,
        b.y.round() as i32,
        (b.x + b.w).round() as i32,
        (b.y + b.h).round() as i32,
    );
    (physical, logical)
}

/// 取帧失败的三种性质：等不到新帧（可以复用上一帧）vs 拿到黑帧（值得再等一帧）
/// vs 对象已废（必须重建）。
enum FrameError {
    Stale(anyhow::Error),
    /// 连续取到的帧都没有合成内容（全黑）。不能交出去，也不该立刻回退 GDI。
    Blank,
    Fatal(anyhow::Error),
}

/// 一块屏的复制对象，外加「最近交付的那一帧」。
///
/// 缓存帧存在的理由：桌面静止时 AcquireNextFrame 只会超时，但**桌面没变**，
/// 上一帧就是当前画面。以前这里把超时当失败、回退 GDI（再多付 40ms），
/// 于是「开了快抓屏反而更慢」。只有**同一个复制会话**里的缓存才可信——
/// 会话重建过就说明中间可能换过画面，那时宁可回退 GDI。
struct Duplication {
    key: DesktopRect,
    duplication: IDXGIOutputDuplication,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    last: Option<RgbaImage>,
}

impl Duplication {
    fn open(
        key: DesktopRect,
        alt: DesktopRect,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
    ) -> Result<Self> {
        // SAFETY: 只枚举输出并建立复制会话；对象由本结构体持有到 drop。
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().context("DXGI factory")?;
            let mut adapter_index = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_index) {
                adapter_index += 1;
                let mut output_index = 0u32;
                while let Ok(output) = adapter.EnumOutputs(output_index) {
                    output_index += 1;
                    let Ok(desc) = output.GetDesc() else {
                        continue;
                    };
                    let r = desc.DesktopCoordinates;
                    let rect = (r.left, r.top, r.right, r.bottom);
                    if rect != key && rect != alt {
                        continue;
                    }
                    let output1: IDXGIOutput1 = output.cast().context("IDXGIOutput1")?;
                    let duplication =
                        output1.DuplicateOutput(device).context("DuplicateOutput")?;
                    // 新建会话的第一帧可能还没有合成内容（全黑）。这条日志用来
                    // 把"全黑帧"与"会话刚重建"对上号，见 FEATURES 的唤起基线。
                    debug(format_args!("重建复制会话 {:?}", key));
                    return Ok(Self {
                        key,
                        duplication,
                        device: device.clone(),
                        context: context.clone(),
                        last: None,
                    });
                }
            }
        }
        Err(anyhow!("没有与目标矩形匹配的 DXGI 输出"))
    }

    /// 取一帧并转成 RGBA。失败统一当成"这次不可用"：调用方重建、回退 GDI。
    ///
    /// # 为什么要连着取几次
    ///
    /// 桌面复制在两种时刻会先给一张**全黑帧**：刚建会话（桌面还没合成进来）、
    /// 以及桌面刚整屏切换（我们的框选窗刚收起）。实测 100 次里有 2 次，每次都让
    /// 旧逻辑回退 GDI，白付 60–120ms。
    ///
    /// 现在的处理：黑帧不算结果，接着等下一帧（8ms 超时）；
    /// 等到超时说明桌面真的静止，那时本会话的上一帧**就是**当前画面，直接复用；
    /// 连取 3 次都是黑帧（或没有可复用的上一帧）才回退 GDI。
    fn frame(&mut self) -> Result<RgbaImage, FrameError> {
        // 见过黑帧之后就不能再拿「上一帧」冒充了：那说明画面正在切换，
        // 上一帧很可能是切换前的（比如还盖着我们的框选窗）。
        let mut saw_blank = false;
        for _ in 0..3 {
            match self.acquire_once() {
                Ok(image) if !blank_frame(&image) => {
                    // 留一份给「下一个静止帧」用；克隆 24MB 约 2–3ms，
                    // 比回退 GDI 便宜一个数量级。
                    self.last = Some(image.clone());
                    return Ok(image);
                }
                // 黑帧：不能交出去（框选背景会全黑），也不进缓存（下次静止会把它当桌面）。
                Ok(_) => {
                    saw_blank = true;
                }
                Err(FrameError::Stale(e)) if !saw_blank => {
                    // 桌面静止：本会话上一帧就是当前画面，直接复用。
                    return match self.last.as_ref() {
                        Some(image) => Ok(image.clone()),
                        None => Err(FrameError::Stale(e)),
                    };
                }
                // 见过黑帧、现在又没新帧：画面还在切换中，多等一帧。
                Err(FrameError::Stale(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Err(FrameError::Blank)
    }

    /// 取一次帧（含类型转换与释放帧），不做黑帧判断与缓存。
    fn acquire_once(&mut self) -> Result<RgbaImage, FrameError> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        // SAFETY: 帧必须在 ReleaseFrame 之前用完；下面保证任何路径都会释放。
        unsafe {
            match self
                .duplication
                .AcquireNextFrame(8, &mut info, &mut resource)
            {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                    return Err(FrameError::Stale(anyhow!("桌面静止，且还没取到帧")));
                }
                Err(e) => return Err(FrameError::Fatal(anyhow!("AcquireNextFrame: {e}"))),
            }
        }
        let result = self.copy_resource(&resource);
        // SAFETY: 与上面的 AcquireNextFrame 成对；重复释放只会返回错误，不影响结果。
        unsafe {
            let _ = self.duplication.ReleaseFrame();
        }
        result.map_err(FrameError::Fatal)
    }

    fn copy_resource(&mut self, resource: &Option<IDXGIResource>) -> Result<RgbaImage> {
        let resource = resource.as_ref().ok_or_else(|| anyhow!("没有拿到桌面帧"))?;
        let texture: ID3D11Texture2D = resource.cast().context("ID3D11Texture2D")?;
        // SAFETY: 只读一次纹理描述；staging 由本函数创建并持有到拷贝完成。
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                // HDR / 10bit 桌面：格式不是 8bit BGRA，交给 GDI 处理，别硬转。
                return Err(anyhow!("不支持的桌面格式 {:?}", desc.Format));
            }
            let (w, h) = (desc.Width, desc.Height);
            if w == 0 || h == 0 {
                return Err(anyhow!("桌面帧尺寸为 0"));
            }

            // staging **用完即弃**：4K 下一张就是 22MB，缓存着会让框选/编辑态
            // 常驻多 22MB。代价是每次重建约 4ms（8.9ms → 13ms 量级），
            // 换来的是「只有抓屏那一瞬间占内存」。
            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut created: Option<ID3D11Texture2D> = None;
            self.device
                .CreateTexture2D(&staging_desc, None, Some(&mut created))
                .context("staging texture")?;
            let staging = created.context("staging texture")?;

            self.context.CopyResource(&staging, &texture);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .context("Map staging")?;
            let image = copy_rows(mapped.pData, mapped.RowPitch, w, h);
            self.context.Unmap(&staging, 0);
            image
        }
    }
}

/// BGRA（桌面像素）→ RGBA。
///
/// 逐行 `chunks_exact` 而不是逐点算索引：让编译器把四个字节的搬移合并成一次
/// 32 位读写，5.9M 像素（3072×1920）只要几毫秒，这是整条链路的主要 CPU 开销。
///
/// # Safety
///
/// `ptr` 必须指向至少 `pitch × height` 字节的可读映射内存（来自 `Map`）。
unsafe fn copy_rows(ptr: *const core::ffi::c_void, pitch: u32, w: u32, h: u32) -> Result<RgbaImage> {
    let row_bytes = w as usize * 4;
    let mut buf = vec![0u8; row_bytes * h as usize];
    let base = ptr as *const u8;
    for y in 0..h as usize {
        // SAFETY: 调用方保证映射长度覆盖 pitch×height；这里只读到本行末尾，
        // 目标缓冲由上面按同一行宽分配。
        unsafe {
            swap_row(base.add(y * pitch as usize), buf.as_mut_ptr().add(y * row_bytes), row_bytes);
        }
    }
    RgbaImage::from_raw(w, h, buf).ok_or_else(|| anyhow!("帧缓冲尺寸不符"))
}

/// 一行 BGRA → RGBA：一次处理 64 位（两个像素）。
///
/// 逐字节赋值实测 5.9M 像素要 8ms；改成 64 位读改写后是个位数倍数的下降，
/// 而且不依赖编译器自动向量化（SSE2 基线里没有 byte shuffle，向量化不了）。
///
/// # Safety
///
/// 两个指针各自可读/可写 ~bytes~ 字节，且允许未对齐访问。
unsafe fn swap_row(src: *const u8, dst: *mut u8, bytes: usize) {
    let mut i = 0usize;
    while i + 8 <= bytes {
        // SAFETY: 由调用方保证区间有效；u64 只做位运算，不涉及对齐要求。
        let x = unsafe { (src.add(i) as *const u64).read_unaligned() };
        unsafe { (dst.add(i) as *mut u64).write_unaligned(swap_bgra_word(x)) };
        i += 8;
    }
    while i + 4 <= bytes {
        let x = unsafe { (src.add(i) as *const u32).read_unaligned() };
        let y = (x & 0x0000_FF00)
            | ((x & 0x0000_00FF) << 16)
            | ((x & 0x00FF_0000) >> 16)
            | 0xFF00_0000;
        unsafe { (dst.add(i) as *mut u32).write_unaligned(y) };
        i += 4;
    }
}

/// 两个像素（8 字节）的 BGRA→RGBA：每组把 byte0 与 byte2 对调，并把 alpha 置 255。
///
/// 桌面复制的 alpha 恒为 0（不是"透明"的意思），截图语义上就是不透明。
fn swap_bgra_word(x: u64) -> u64 {
    let lo = (x & 0x0000_0000_0000_FF00)
        | ((x & 0x0000_0000_0000_00FF) << 16)
        | ((x & 0x0000_0000_00FF_0000) >> 16)
        | 0x0000_0000_FF00_0000;
    let hi = (x & 0x0000_FF00_0000_0000)
        | ((x & 0x0000_00FF_0000_0000) << 16)
        | ((x & 0x00FF_0000_0000_0000) >> 16)
        | 0xFF00_0000_0000_0000;
    lo | hi
}

/// 整帧是否基本全黑（采样即可，不逐像素）。
///
/// 桌面复制刚建立时可能交付一张还没合成内容的黑帧，用它当截图会让整个框选背景变黑。
/// 采样 32×32 点，全部接近纯黑就判定为黑帧。
fn blank_frame(image: &RgbaImage) -> bool {
    let (w, h) = (image.width(), image.height());
    if w == 0 || h == 0 {
        return true;
    }
    let mut lit = 0usize;
    for iy in 0..32u32 {
        for ix in 0..32u32 {
            let x = (ix * w / 32).min(w - 1);
            let y = (iy * h / 32).min(h - 1);
            let p = image.get_pixel(x, y);
            if p[0] as u32 + p[1] as u32 + p[2] as u32 > 6 {
                lit += 1;
            }
        }
    }
    lit * 100 < 1024 * 2 // 少于 2% 的点有亮度 → 当作黑帧
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(bounds: Rect, scale: f32) -> MonitorInfo {
        MonitorInfo {
            bounds,
            scale,
            primary: true,
            name: "test".into(),
        }
    }

    /// 逻辑点 × scale → 物理像素矩形；两个候选都要给对，DXGI 才匹配得上。
    #[test]
    fn desktop_keys_cover_physical_and_logical() {
        let (physical, logical) =
            desktop_keys(&monitor(Rect::new(0.0, 0.0, 1536.0, 960.0), 2.0));
        assert_eq!(physical, (0, 0, 3072, 1920));
        assert_eq!(logical, (0, 0, 1536, 960));

        // 副屏在主屏左侧时原点是负的，DXGI 也给负坐标。
        let (physical, _) = desktop_keys(&monitor(Rect::new(-1440.0, 0.0, 1440.0, 900.0), 1.0));
        assert_eq!(physical, (-1440, 0, 0, 900));
    }

    /// 125% 缩放：768×480 逻辑 → 960×600 物理。
    #[test]
    fn desktop_keys_handle_fractional_scale() {
        let (physical, _) = desktop_keys(&monitor(Rect::new(0.0, 0.0, 768.0, 480.0), 1.25));
        assert_eq!(physical, (0, 0, 960, 600));
    }

    /// 黑帧判定：纯黑整帧必须被识别（桌面复制冷启动会交付这种帧）。
    #[test]
    fn blank_frame_detects_black_capture() {
        let black = RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
        assert!(blank_frame(&black));
        let white = RgbaImage::from_pixel(64, 64, image::Rgba([250, 250, 250, 255]));
        assert!(!blank_frame(&white));
        // 极暗但确有内容的帧不能误判（比如深色壁纸 + 几个小亮点）
        let mut dark = RgbaImage::from_pixel(64, 64, image::Rgba([2, 3, 4, 255]));
        for x in 0..20 {
            dark.put_pixel(x, 5, image::Rgba([120, 120, 120, 255]));
        }
        assert!(!blank_frame(&dark), "有点亮的像素就不是黑帧");

        // 阈值边界（32×32 采样、2% = 20 点）：
        // 一个亮点远远不够 → 仍是黑帧；一条落在采样列上的 1px 亮边（32 点）→ 不是黑帧。
        let mut dot = black.clone();
        dot.put_pixel(31, 31, image::Rgba([255, 255, 255, 255]));
        assert!(blank_frame(&dot), "单个亮点不该把黑帧救回来");
        let mut edge = black.clone();
        for y in 0..64 {
            edge.put_pixel(0, y, image::Rgba([255, 255, 255, 255]));
        }
        assert!(!blank_frame(&edge), "一条亮边已经超过 2% 的采样点");
    }

    /// 8 字节（两个像素）的 BGRA→RGBA：字节 0/2 对调、alpha 置 255。
    #[test]
    fn bgra_word_swaps_channels_and_sets_alpha() {
        // 两个像素：B=1,G=2,R=3,A=4 / B=5,G=6,R=7,A=8
        let x = u64::from_le_bytes([1, 2, 3, 4, 5, 6, 7, 8]);
        let y = swap_bgra_word(x);
        assert_eq!(y.to_le_bytes(), [3, 2, 1, 255, 7, 6, 5, 255]);
    }

    /// scale 异常时按 1.0 处理，不能给出 NaN / 0 宽高。
    #[test]
    fn desktop_keys_survive_bad_scale() {
        for bad in [0.0, -2.0, f32::NAN] {
            let (physical, logical) = desktop_keys(&monitor(Rect::new(0.0, 0.0, 100.0, 50.0), bad));
            assert_eq!(physical, (0, 0, 100, 50));
            assert_eq!(logical, (0, 0, 100, 50));
        }
    }
}