//! Pick a WASAPI capture endpoint by the name shown in settings.
//!
//! Settings lists winmm device names, which stop at 31 characters. A WASAPI
//! friendly name matches when it is equal, or when one is a prefix of the other.

use anyhow::{anyhow, Context, Result};
use windows::core::GUID;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, IMMDevice, IMMDeviceEnumerator, DEVICE_STATE_ACTIVE, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};

const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0),
    pid: 14,
};

pub(super) fn capture_device(name: Option<&str>) -> Result<IMMDevice> {
    let wanted = name.map(str::trim).filter(|name| !name.is_empty());
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .context("audio device enumerator")?;
        let Some(wanted) = wanted else {
            return enumerator
                .GetDefaultAudioEndpoint(eCapture, eConsole)
                .context("default microphone");
        };
        let collection = enumerator
            .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)
            .context("capture endpoints")?;
        let count = collection.GetCount().context("capture endpoint count")?;
        let mut prefix: Option<IMMDevice> = None;
        for index in 0..count {
            let device = collection.Item(index)?;
            let Some(actual) = friendly_name(&device) else {
                continue;
            };
            if same_name(&actual, wanted) {
                return Ok(device);
            }
            if prefix.is_none() && shares_prefix(&actual, wanted) {
                prefix = Some(device);
            }
        }
        prefix.ok_or_else(|| anyhow!("microphone not found: {wanted}"))
    }
}

unsafe fn friendly_name(device: &IMMDevice) -> Option<String> {
    let store = device.OpenPropertyStore(STGM_READ).ok()?;
    let mut value = store.GetValue(&FRIENDLY_NAME).ok()?;
    let text = PropVariantToStringAlloc(&value);
    let _ = PropVariantClear(&mut value);
    let pw = text.ok()?;
    let name = if pw.is_null() {
        String::new()
    } else {
        let mut len = 0usize;
        while *pw.0.add(len) != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(pw.0, len));
        CoTaskMemFree(Some(pw.0.cast()));
        name
    };
    let trimmed = name.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn same_name(actual: &str, wanted: &str) -> bool {
    actual.eq_ignore_ascii_case(wanted)
}

fn shares_prefix(actual: &str, wanted: &str) -> bool {
    let actual = actual.trim();
    let wanted = wanted.trim();
    actual.len() >= 8
        && wanted.len() >= 8
        && (actual.to_lowercase().starts_with(&wanted.to_lowercase())
            || wanted.to_lowercase().starts_with(&actual.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_winmm_name_matches_the_longer_endpoint() {
        let full = "Microphone Array (Realtek High Definition Audio)";
        let truncated = &full[..31];
        assert!(shares_prefix(full, truncated));
        assert!(!same_name(full, truncated));
    }

    #[test]
    fn short_names_do_not_match_by_prefix() {
        assert!(!shares_prefix("Mic", "Microphone"));
    }
}
