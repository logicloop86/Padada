//! 最小外壳：winit 窗口 + egui-winit 输入 + CPU 光栅 + softbuffer 呈现。
//!
//! 目的：替换 eframe 的 glow 渲染路径，同时保留 egui 的 UI 代码。
//! 现在只支持单窗口；贴图用的 deferred viewport（多窗口）是下一步。

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Color32, Context, ViewportId};
use padada_render::TextureStore;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// 单窗口外壳的初始形态。
#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub inner_size: (f32, f32),
    /// 逻辑点；None 交给系统默认位置。
    pub position: Option<(f32, f32)>,
    pub decorations: bool,
    pub resizable: bool,
    pub always_on_top: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "padada".to_owned(),
            inner_size: (1180.0, 680.0),
            position: None,
            decorations: true,
            resizable: true,
            always_on_top: false,
        }
    }
}

/// 当前外壳是否支持 deferred viewport（贴图多窗口）。
///
/// 单窗口版本先返回 false；padada 会据此把贴图入口降级成提示，而不是静默失败。
pub const fn multi_viewport_supported() -> bool {
    false
}

/// 应用逻辑：每帧拿到 egui 的根 Ui 画界面。
pub trait App {
    /// 窗口建好、第一帧之前调用一次（装字体/主题/样式）。
    fn setup(&mut self, _ctx: &Context) {}
    fn ui(&mut self, ui: &mut egui::Ui);
    fn clear_color(&self) -> Color32 {
        Color32::from_rgb(11, 11, 12)
    }
}

pub fn run<A: App + 'static>(app: A) -> Result<(), Box<dyn std::error::Error>> {
    run_with(Context::default(), app, WindowOptions::default())
}

pub fn run_with<A: App + 'static>(
    ctx: Context,
    app: A,
    options: WindowOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut shell = Shell::new(app, ctx, options);
    event_loop.run_app(&mut shell)?;
    Ok(())
}

struct Shell<A> {
    app: A,
    ctx: Context,
    state: Option<egui_winit::State>,
    window: Option<Arc<Window>>,
    soft_context: Option<softbuffer::Context<Arc<Window>>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    textures: TextureStore,
    pixels: Vec<Color32>,
    next_repaint: Option<Instant>,
    pending_close: bool,
    options: WindowOptions,
}

impl<A: App> Shell<A> {
    fn new(app: A, ctx: Context, options: WindowOptions) -> Self {
        Self {
            app,
            ctx,
            state: None,
            window: None,
            soft_context: None,
            surface: None,
            textures: TextureStore::new(),
            pixels: Vec::new(),
            next_repaint: None,
            pending_close: false,
            options,
        }
    }

    fn render(&mut self) {
        let (Some(window), Some(state)) = (self.window.clone(), self.state.as_mut()) else {
            return;
        };
        let raw = state.take_egui_input(&window);
        let ctx = self.ctx.clone();
        let app = &mut self.app;
        let mut full = ctx.run_ui(raw, |ui| app.ui(ui));
        state.handle_platform_output(&window, full.platform_output.clone());

        // egui 的窗口指令：padada 靠这些切「隐藏/全屏框选/设置窗」三种形态，
        // 所以尺寸、位置、层级、装饰、可缩放、焦点都要落到 winit 上。
        for out in full.viewport_output.values() {
            for cmd in &out.commands {
                match cmd {
                    egui::ViewportCommand::Close => self.pending_close = true,
                    egui::ViewportCommand::Title(t) => window.set_title(t),
                    egui::ViewportCommand::InnerSize(v) => {
                        let _ = window.request_inner_size(winit::dpi::LogicalSize::new(v.x, v.y));
                    }
                    egui::ViewportCommand::OuterPosition(p) => {
                        window.set_outer_position(winit::dpi::LogicalPosition::new(p.x, p.y));
                    }
                    egui::ViewportCommand::WindowLevel(level) => {
                        let level = match level {
                            egui::viewport::WindowLevel::AlwaysOnTop => winit::window::WindowLevel::AlwaysOnTop,
                            egui::viewport::WindowLevel::AlwaysOnBottom => winit::window::WindowLevel::AlwaysOnBottom,
                            _ => winit::window::WindowLevel::Normal,
                        };
                        window.set_window_level(level);
                    }
                    egui::ViewportCommand::Decorations(on) => window.set_decorations(*on),
                    egui::ViewportCommand::Resizable(on) => window.set_resizable(*on),
                    egui::ViewportCommand::ContentProtected(on) => {
                        let _ = window.set_content_protected(*on);
                    }
                    egui::ViewportCommand::Focus => window.focus_window(),
                    _ => {}
                }
            }
        }

        // TexturesDelta 的 Drop 会断言「所有增量都处理过」，apply 之后必须 clear。
        let mut delta = std::mem::take(&mut full.textures_delta);
        self.textures.apply(&delta);
        delta.clear();

        let ppp = self.ctx.pixels_per_point();
        let size = window.inner_size();
        let prims = self.ctx.tessellate(full.shapes, ppp);
        let need = (size.width * size.height) as usize;
        if self.pixels.len() != need {
            self.pixels.resize(need, Color32::TRANSPARENT);
        }
        let t_raster = Instant::now();
        let stats = padada_render::render(
            &prims,
            &self.textures,
            [size.width, size.height],
            ppp,
            self.app.clear_color(),
            &mut self.pixels,
        );
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!(
                "[shell] {}x{} tris={} px={} raster={:.2}ms",
                size.width,
                size.height,
                stats.triangles,
                stats.pixels,
                t_raster.elapsed().as_secs_f64() * 1000.0
            );
        }

        if let (Some(surface), Some(_)) = (self.surface.as_mut(), NonZeroU32::new(size.width)) {
            let (w, h) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height));
            if let (Some(w), Some(h)) = (w, h) {
                let _ = surface.resize(w, h);
                if let Ok(mut buffer) = surface.buffer_mut() {
                    for (dst, c) in buffer.iter_mut().zip(self.pixels.iter()) {
                        let [r, g, b, _] = c.to_srgba_unmultiplied();
                        *dst = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                    }
                    let _ = buffer.present();
                }
            }
        }

        let after = full
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::ZERO);
        if after.is_zero() {
            self.next_repaint = Some(Instant::now());
            window.request_redraw();
        } else if after < Duration::from_secs(3600) {
            // egui 在没有动画时会给出「很久以后」，直接加会溢出 Instant。
            self.next_repaint = Instant::now().checked_add(after);
        } else {
            self.next_repaint = None;
        }
        let _ = stats;
    }
}

impl<A: App> ApplicationHandler for Shell<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.options.inner_size.0,
                self.options.inner_size.1,
            ))
            .with_decorations(self.options.decorations)
            .with_resizable(self.options.resizable);
        if let Some((x, y)) = self.options.position {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(x, y));
        }
        if self.options.always_on_top {
            attrs = attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("create_window: {e}");
                event_loop.exit();
                return;
            }
        };
        let state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let soft_context = match softbuffer::Context::new(window.clone()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("softbuffer context: {e}");
                event_loop.exit();
                return;
            }
        };
        let surface = match softbuffer::Surface::new(&soft_context, window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("softbuffer surface: {e}");
                event_loop.exit();
                return;
            }
        };
        // 新窗口默认不抢前台：设置窗/框选窗都要立刻可见，这里主动要一次焦点。
        window.set_visible(true);
        window.focus_window();
        self.soft_context = Some(soft_context);
        self.surface = Some(surface);
        self.state = Some(state);
        self.window = Some(window);
        self.app.setup(&self.ctx);
        self.next_repaint = Some(Instant::now());
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if let Some(state) = self.state.as_mut() {
            let resp = state.on_window_event(&window, &event);
            if resp.repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.pending_close {
            event_loop.exit();
            return;
        }
        match self.next_repaint {
            Some(at) if at <= Instant::now() => {
                self.next_repaint = None;
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}