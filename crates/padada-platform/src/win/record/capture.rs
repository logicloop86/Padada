//! Windows Graphics Capture isolated from the still-image capture backend.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use windows::core::{factory, Interface};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat};
use windows::Win32::Foundation::{E_POINTER, HMODULE, POINT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

use crate::api::RecordRegion;

pub(super) struct Frame {
    pub(super) bgra: Vec<u8>,
    pub(super) timestamp: Duration,
}

pub(super) struct Capture {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    arrived: Receiver<()>,
    context: ID3D11DeviceContext,
    staging: ID3D11Texture2D,
    area: D3D11_BOX,
}

impl Capture {
    pub(super) fn open(selection: Option<RecordRegion>) -> Result<Self> {
        let (point, flags) = match selection {
            Some(r) => (POINT { x: r.x, y: r.y }, MONITOR_DEFAULTTONULL),
            None => (POINT::default(), MONITOR_DEFAULTTOPRIMARY),
        };
        let monitor = unsafe { MonitorFromPoint(point, flags) };
        ensure!(!monitor.is_invalid(), "recording display unavailable");
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe { GetMonitorInfoW(monitor, &mut info).ok()? };
        let bounds = info.rcMonitor;
        let factory = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { factory.CreateForMonitor(monitor)? };
        let size = item.Size()?;
        let monitor_width = u32::try_from(size.Width)?;
        let monitor_height = u32::try_from(size.Height)?;
        let (left, top, width, height) = match selection {
            Some(r) => (
                u32::try_from(i64::from(r.x) - i64::from(bounds.left))?,
                u32::try_from(i64::from(r.y) - i64::from(bounds.top))?,
                r.width,
                r.height,
            ),
            None => (0, 0, monitor_width, monitor_height),
        };
        let width = width.min(monitor_width.saturating_sub(left)) & !1;
        let height = height.min(monitor_height.saturating_sub(top)) & !1;
        ensure!(
            width >= 2 && height >= 2,
            "recording selection is outside the display"
        );
        let area = D3D11_BOX {
            left,
            top,
            front: 0,
            right: left + width,
            bottom: top + height,
            back: 1,
        };
        let mut device = None;
        let mut context = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let device = device.context("Direct3D device unavailable")?;
        let context = context.context("Direct3D context unavailable")?;
        let dxgi_device: IDXGIDevice = device.cast()?;
        let runtime_device: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device)? }.cast()?;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut staging = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging))? };
        let staging = staging.context("Direct3D staging texture unavailable")?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &runtime_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;
        let (notify, arrived) = mpsc::sync_channel(1);
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = notify.try_send(());
            Ok(())
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        // 默认不采集光标。旧系统拒绝这个开关时，仍然录画面。
        let _ = session.SetIsCursorCaptureEnabled(true);
        let capture = Self {
            session,
            pool,
            arrived,
            context,
            staging,
            area,
        };
        capture.session.StartCapture()?;
        Ok(capture)
    }

    pub(super) fn size(&self) -> (u32, u32) {
        (
            self.area.right - self.area.left,
            self.area.bottom - self.area.top,
        )
    }

    pub(super) fn wait_frame(&self, timeout: Duration) -> Result<Option<Frame>> {
        match self.arrived.recv_timeout(timeout) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let frame = match self.pool.TryGetNextFrame() {
            Ok(frame) => frame,
            Err(error) if error.code() == E_POINTER => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let result = self.read_frame(&frame);
        let closed = frame.Close();
        let frame = result?;
        closed?;
        Ok(Some(frame))
    }

    fn read_frame(&self, frame: &Direct3D11CaptureFrame) -> Result<Frame> {
        let size = frame.ContentSize()?;
        ensure!(
            u32::try_from(size.Width)? >= self.area.right
                && u32::try_from(size.Height)? >= self.area.bottom,
            "capture dimensions changed"
        );
        let surface = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?;
        let texture = unsafe { surface.GetInterface::<ID3D11Texture2D>()? };
        let timestamp =
            Duration::from_nanos(u64::try_from(frame.SystemRelativeTime()?.Duration)? * 100);
        let (width, height) = self.size();
        let row_len = width as usize * 4;
        let height = height as usize;
        let mut bgra = Vec::with_capacity(row_len * height);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context.CopySubresourceRegion(
                &self.staging,
                0,
                0,
                0,
                0,
                &texture,
                0,
                Some(&self.area),
            );
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for row in 0..height {
                let bytes = (mapped.pData as *const u8).add(row * mapped.RowPitch as usize);
                bgra.extend_from_slice(std::slice::from_raw_parts(bytes, row_len));
            }
            self.context.Unmap(&self.staging, 0);
        }
        Ok(Frame { bgra, timestamp })
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
