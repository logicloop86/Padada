//! 工具样式：按工具记住颜色/线宽/字号/填充等，并回写到选中标注。

use padada_core::Tool;
use padada_ui::theme;

use crate::app::App;

impl App {
    /// 样式条当前对应的工具：选择工具时跟随选中标注，否则就是正在使用的工具。
    pub(super) fn style_tool(&self) -> Tool {
        if self.hand_tool {
            return Tool::Select;
        }
        if self.tool != Tool::Select {
            return self.tool;
        }
        self.selected
            .and_then(|id| self.doc.as_ref().and_then(|doc| doc.get(id)))
            .and_then(|a| a.kind.tool())
            .unwrap_or(Tool::Select)
    }

    /// 取某工具记住的样式（颜色 + 线宽 + 填充 + 字号）；从未单独调过就回落到默认样式。
    pub(crate) fn tool_style(&self, tool: Tool) -> padada_core::settings::ToolStyle {
        self.tool_styles
            .get(&tool)
            .copied()
            .unwrap_or_else(|| padada_core::settings::ToolStyle::fallback(&self.settings))
    }

    /// 把当前样式记到某工具名下。选择工具本身没有样式，跳过。
    pub(super) fn remember_tool_style(&mut self, tool: Tool) {
        if tool != Tool::Select {
            self.tool_styles.insert(
                tool,
                padada_core::settings::ToolStyle {
                    color: theme::to_rgba(self.color),
                    width: self.width,
                    filled: self.filled,
                    font_size: self.font_size,
                    dash: self.dash,
                    bold: self.bold,
                    rounded: self.rounded,
                    outline: self.outline,
                    sketch: self.sketch,
                    block: self.block,
                    zoom: self.magnifier_zoom,
                },
            );
        }
    }

    /// 记住某个开关的新值：只改这一项，不覆盖同工具的颜色/线宽/字号。
    /// 值没变就不落盘（开关每帧都可能被回调）。
    pub(super) fn remember_style_toggle(
        &mut self,
        tool: Tool,
        set: impl FnOnce(&mut padada_core::settings::ToolStyle),
    ) {
        if tool == Tool::Select {
            return;
        }
        let before = self.tool_style(tool);
        let mut after = before;
        set(&mut after);
        if after != before {
            self.tool_styles.insert(tool, after);
            self.persist_settings();
        }
    }

    /// 对当前所有选中标注应用一次样式修改（唯一的样式回写入口）。
    pub(super) fn restyle_selected(&mut self, f: impl Fn(&mut padada_core::Annotation)) {
        let ids: Vec<u64> = if self.multi.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.multi.iter().copied().collect()
        };
        if ids.is_empty() {
            return;
        }
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.snapshot();
        let mut changed = false;
        for id in ids {
            if let Some(a) = doc.get_mut(id) {
                f(a);
                changed = true;
            }
        }
        if changed {
            self.preview_dirty = true;
        }
    }
}
