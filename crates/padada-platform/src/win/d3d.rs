//! D3D11 设备创建：录屏（WGC）与抓屏（桌面复制）共用这一份。
//!
//! 两个后端都要一个 `ID3D11Device` + `ID3D11DeviceContext`，且都必须带
//! `BGRA_SUPPORT`。这段创建代码写两遍就是"同一功能第二份实现"（铁律二），
//! 所以抽到这里，两边只调用。

use anyhow::{Context, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};

/// 建一个硬件设备；失败时把 HRESULT 原样带出来，由调用方决定是否回退。
pub(crate) fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    // SAFETY: 只申请设备，不持有外部指针；失败返回 Err 而不是 panic。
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
    Ok((
        device.context("Direct3D device unavailable")?,
        context.context("Direct3D context unavailable")?,
    ))
}
