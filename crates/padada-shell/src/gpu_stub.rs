//! 非 Windows 构建的 GPU 占位：发布目标是 Windows，其他平台走纯 CPU。
use egui::{epaint::ClippedPrimitive, Color32, TexturesDelta};
use padada_render::TextureStore;
use std::sync::Arc;
use winit::window::Window;

pub(super) struct Backend;

impl Backend {
    pub fn new() -> Self { Self }
    pub fn active(&self) -> bool { false }
    pub fn prepare(&mut self, _active: bool, _window: &Arc<Window>, _store: &TextureStore) {}
    pub fn update(&mut self, _delta: &TexturesDelta) {}
    pub fn free(&mut self, _delta: &TexturesDelta) {}
    pub fn present(&mut self, _screen: (), _jobs: &[ClippedPrimitive], _clear: Color32) -> bool { false }
}
