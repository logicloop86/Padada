//! padada（拍嗒）核心层。
//!
//! 依赖方向严格单向：`padada-core`（纯逻辑）← `padada-platform`（系统能力）← `padada-ui`（界面）← `padada-app`（组装）。
//! 核心层不认识 egui、不认识 Win32，因此可以被单测直接驱动。

pub mod alignment;
pub mod annotation;
pub mod beautify;
pub mod update;
pub mod gif_encode;
pub mod brand;
pub mod aspect;
pub mod document;
pub mod encode;
pub mod export;
pub mod geometry;
pub mod history;
pub mod merge;
pub mod qrcode;
pub mod imagehost;
pub mod i18n;
pub mod ocr;
pub mod translate;
pub mod naming;
pub mod perf;
pub mod permission;
pub mod settings;
pub mod sensitive;
pub mod shortcut;
pub mod stitch;
pub mod toolbar;
pub mod upload_queue;
pub mod watermark;
pub mod window_effect;

pub use annotation::{Annotation, AnnotationKind, Tool, SPOTLIGHT_DIM_ALPHA};
pub use document::{crop_to_doc, Doc};
pub use geometry::{Pt, Rect};
pub use history::HistoryEntry;
pub use i18n::Lang;
pub use permission::{PermissionKind, PermissionState};
pub use settings::{Settings, ThemePref};