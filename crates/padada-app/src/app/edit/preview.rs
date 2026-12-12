//! 预览烘焙判定与矢量叠加层选择。

use padada_core::Annotation;

/// 矢量叠加层要画哪些标注。
///
/// 两类：一是还没烘进纹理的**后缀**（新画的标注），二是正在拖动、
/// 被烘焙纹理**排除**的那一组（它们不在后缀里，必须按 id 并入）。
/// 顺序保持文档顺序 —— 叠加层的层叠关系不能和成品不一致。
pub(super) fn overlay_annotations<'a>(doc: &'a padada_core::Doc, baked: usize, live: &[u64]) -> Vec<&'a Annotation> {
    let start = baked.min(doc.annotations.len());
    doc.annotations
        .iter()
        .enumerate()
        .filter(|(i, a)| *i >= start || live.contains(&a.id))
        .map(|(_, a)| a)
        .collect()
}

/// 预览纹理这一帧该怎么处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PreviewBake {
    /// 什么都不做（拖动中，或本来就不脏）。
    Skip,
    /// 现在整图重烘。
    Now,
    /// 有未烘焙的标注：先由矢量叠加显示，等手势结束/空闲再烘。
    Defer,
}

/// 预览烘焙的唯一判定。
///
/// 参数里的 idle = 「距上次烘焙不足 150ms」。拖动中的标注已经由矢量叠加
/// 实时绘制，这时 preview_dirty 每帧都为真，但**一次都不能烘** ——
/// 一帧整图光栅 + 重采样 + 上传就是百毫秒级，拖动必然卡死。
pub(super) fn plan_preview_bake(
    preview_dirty: bool,
    live: bool,
    live_bake_pending: bool,
    has_pending: bool,
    pending_effect: bool,
    busy: bool,
    idle: bool,
) -> PreviewBake {
    if live {
        // 拖动中只在这一组「从纹理里进出」时烘一次。
        return if live_bake_pending {
            PreviewBake::Now
        } else {
            PreviewBake::Skip
        };
    }
    if live_bake_pending {
        // 手势刚结束：必须立刻烘回纹理，不能让标注停在旧位置。
        return PreviewBake::Now;
    }
    if !preview_dirty {
        return PreviewBake::Skip;
    }
    if has_pending && !pending_effect && (busy || idle) {
        PreviewBake::Defer
    } else {
        PreviewBake::Now
    }
}
