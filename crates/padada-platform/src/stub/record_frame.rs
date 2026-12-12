//! 非 Windows 平台暂无原生透明覆盖窗：录制红框不可用。

use crate::api::RecordRegion;

pub struct RecordFrame;

pub fn show(_region: RecordRegion) -> Option<RecordFrame> {
    None
}
