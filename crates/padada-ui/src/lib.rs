//! Padada 界面层。
//!
//! 只做「呈现 + 交互映射」：state 由 app 层持有，这里通过 view 结构体只读传入，
//! 通过 action 枚举把用户意图回传，UI 不直接改业务数据。

pub mod context_menu;
pub mod countdown;
pub mod slider;
pub mod editor;
pub mod gallery;
pub mod history_panel;
pub mod history_preview;
pub mod keymap;
pub mod layout;
pub mod map;
pub mod nav_icons;
pub mod overlay;
pub mod recording;
pub mod scroll;
pub mod settings_panel;
pub mod tex;
pub mod theme;
pub mod tool_grid;
pub mod tool_icons;
pub mod toolbar_preview;
pub mod widgets;

pub use editor::{EditorAction, EditorFrame, EditorView};
pub use map::ImageMap;
pub use overlay::OverlayView;
pub use settings_panel::{SettingsAction, SettingsTab, SettingsView};
