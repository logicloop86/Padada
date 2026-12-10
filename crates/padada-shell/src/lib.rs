//! winit 窗口 + egui-winit 输入 + CPU 光栅 + softbuffer 呈现。
//!
//! 除根窗口外，还支持 egui 的 deferred viewport（贴图小窗）：每个 viewport 一个原生窗口、
//! 一个 softbuffer surface；纹理表全进程共享一份（字体图集只上传一次）。

use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Color32, Context, DeferredViewportUiCallback, ViewportBuilder, ViewportCommand, ViewportId,
    ViewportIdMap, ViewportInfo, ViewportOutput,
};
use padada_render::{FrameStats, Renderer, TextureStore};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub inner_size: (f32, f32),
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

/// deferred viewport（贴图小窗）基础设施已实现，但贴图窗口的尺寸/DPI 还有一轮要修；
/// 先对外报 false，padada 会把钉图降级成提示，避免出现尺寸错误的贴图窗。
pub const fn multi_viewport_supported() -> bool {
    true
}

pub trait App {
    fn setup(&mut self, _ctx: &Context) {}
    fn ui(&mut self, ui: &mut egui::Ui);
    fn clear_color(&self) -> Color32 {
        Color32::from_rgb(11, 11, 12)
    }
    /// 主窗口收到关闭请求（用户点 X、Alt+F4）。返回 true 退出进程；
    /// 常驻托盘的应用返回 false，并在实现里自己隐藏窗口。
    fn on_close(&mut self, _ctx: &Context) -> bool {
        true
    }

    /// 主窗口被激活（点任务栏按钮、Alt-Tab）。窗口在屏幕外时可以用它把 UI 拉回来。
    fn on_activate(&mut self, _ctx: &Context) {}
}

pub fn run<A: App + 'static>(app: A) -> Result<(), Box<dyn std::error::Error>> {
    run_with(Context::default(), app, WindowOptions::default())
}

/// 事件循环的用户事件：后台线程（热键/剪贴板/保存）调用 ctx.request_repaint()
/// 时，经 repaint 回调把事件循环叫醒，而不是等下一个定时器。
#[derive(Clone, Copy, Debug)]
pub enum UserEvent {
    /// egui 请求在 delay 之后重绘；0 表示尽快。
    Repaint { delay: Duration },
}

pub fn run_with<A: App + 'static>(
    ctx: Context,
    app: A,
    options: WindowOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    // 外壳支持多窗口：关掉 egui 的"把子视口嵌进父窗口"。
    ctx.set_embed_viewports(false);
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    ctx.set_request_repaint_callback(move |info| {
        let _ = proxy.send_event(UserEvent::Repaint {
            delay: info.delay,
        });
    });
    let mut shell = Shell::new(app, ctx, options);
    event_loop.run_app(&mut shell)?;
    Ok(())
}

struct Surface {
    window: Arc<Window>,
    _context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    renderer: Renderer,
    /// 上次呈现的尺寸与帧序号，用来跳过"内容没变"的整帧呈现。
    presented_size: Option<(u32, u32)>,
}

impl Surface {
    fn new(window: Arc<Window>) -> Result<Self, softbuffer::SoftBufferError> {
        let context = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&context, window.clone())?;
        Ok(Self {
            window,
            _context: context,
            surface,
            renderer: Renderer::new(),
            presented_size: None,
        })
    }
}

struct Viewport {
    surface: Surface,
    state: egui_winit::State,
    info: ViewportInfo,
    cb: Option<Arc<DeferredViewportUiCallback>>,
}

struct RootWindow {
    surface: Surface,
    state: egui_winit::State,
    info: ViewportInfo,
}

struct Shell<A> {
    app: A,
    ctx: Context,
    textures: TextureStore,
    root: Option<RootWindow>,
    viewports: HashMap<ViewportId, Viewport>,
    windows: HashMap<WindowId, ViewportId>,
    options: WindowOptions,
    next_repaint: Option<Instant>,
    vp_repaints: HashMap<ViewportId, Instant>,
    pending_commands: Vec<(ViewportId, ViewportCommand)>,
    pending_sync: Option<BTreeMap<ViewportId, ViewportOutput>>,
    pending_close: bool,
    /// 事件风暴（原生窗口拖动会每帧发很多 Moved/CursorMoved）时限流重绘。
    last_redraw: Instant,
}

fn present_surface(surface: &mut Surface, stats: FrameStats) {
    let size = surface.window.inner_size();
    let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
        return;
    };
    // 脏矩形命中、且没有新像素时，softbuffer 里的内容仍然有效，直接跳过整块拷贝。
    // 4K 下这一步是 7-14ms，窗口拖动/悬停时每帧都做一次非常浪费。
    let unchanged = stats.pixels == 0 && !stats.full;
    if unchanged && surface.presented_size == Some((w.get(), h.get())) {
        return;
    }
    if surface.presented_size != Some((w.get(), h.get())) {
        if surface.surface.resize(w, h).is_err() {
            return;
        }
    }
    let Ok(mut buffer) = surface.surface.buffer_mut() else {
        return;
    };
    let src = surface.renderer.pixels();
    // 整帧重画才整块拷。拖矩形时脏区只是几条边，按条拷，避免 4K 下每帧 7–14ms。
    if stats.full || stats.damage.is_empty() {
        buffer.copy_from_slice(src);
    } else {
        copy_damage(&mut buffer, src, w.get() as usize, &stats.damage);
    }
    let _ = buffer.present();
    surface.presented_size = Some((w.get(), h.get()));
}

fn copy_damage(buffer: &mut [u32], src: &[u32], width: usize, damage: &[[i32; 4]]) {
    if width == 0 {
        return;
    }
    let n = buffer.len().min(src.len());
    let height = n / width;
    for r in damage {
        let x0 = r[0].max(0) as usize;
        let y0 = r[1].max(0) as usize;
        let x1 = (r[2].max(0) as usize).min(width);
        let y1 = (r[3].max(0) as usize).min(height);
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        for y in y0..y1 {
            let row = y * width;
            if row + x1 > n {
                break;
            }
            buffer[row + x0..row + x1].copy_from_slice(&src[row + x0..row + x1]);
        }
    }
}

fn level_to_winit(level: egui::viewport::WindowLevel) -> winit::window::WindowLevel {
    match level {
        egui::viewport::WindowLevel::AlwaysOnTop => winit::window::WindowLevel::AlwaysOnTop,
        egui::viewport::WindowLevel::AlwaysOnBottom => winit::window::WindowLevel::AlwaysOnBottom,
        _ => winit::window::WindowLevel::Normal,
    }
}

impl<A: App> Shell<A> {
    fn new(app: A, ctx: Context, options: WindowOptions) -> Self {
        Self {
            app,
            ctx,
            textures: TextureStore::new(),
            root: None,
            viewports: HashMap::new(),
            windows: HashMap::new(),
            options,
            next_repaint: None,
            vp_repaints: HashMap::new(),
            pending_commands: Vec::new(),
            pending_sync: None,
            pending_close: false,
            last_redraw: Instant::now(),
        }
    }

    /// 事件驱动的重绘请求限流：两个重绘请求至少间隔 8ms（约 120fps 上限），
    /// 避免拖动窗口时 1000+ fps 把单核跑满；攒下的请求交给 about_to_wait。
    fn request_redraw(&mut self, window: &Arc<Window>) {
        let now = Instant::now();
        if now.saturating_duration_since(self.last_redraw) >= Duration::from_millis(8) {
            self.last_redraw = now;
            window.request_redraw();
        } else {
            let at = now + Duration::from_millis(8);
            self.next_repaint = Some(self.next_repaint.map_or(at, |n| n.min(at)));
        }
    }

    fn collect_infos(&self) -> ViewportIdMap<ViewportInfo> {
        let mut map = ViewportIdMap::default();
        if let Some(root) = &self.root {
            map.insert(ViewportId::ROOT, root.info.clone());
        }
        for (id, vp) in &self.viewports {
            map.insert(*id, vp.info.clone());
        }
        map
    }

    fn create_root(&mut self, event_loop: &ActiveEventLoop) {
        if self.root.is_some() {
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
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            // 托盘常驻应用：不在任务栏留按钮，避免“点任务栏没反应”的错觉。
            attrs = attrs.with_skip_taskbar(true);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("create_window: {e}");
                event_loop.exit();
                return;
            }
        };
        let mut state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        // egui 默认单边 2048。冻结帧是屏幕物理像素，这台机器是 3072，不放开框选一打开就退出。
        state.set_max_texture_side(8192);
        let surface = match Surface::new(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("softbuffer: {e}");
                event_loop.exit();
                return;
            }
        };
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        self.windows.insert(window.id(), ViewportId::ROOT);
        self.root = Some(RootWindow {
            surface,
            state,
            info,
        });
        window.set_visible(true);
        window.focus_window();
        self.app.setup(&self.ctx);
        self.next_repaint = Some(Instant::now());
    }

    fn create_viewport(
        &self,
        event_loop: &ActiveEventLoop,
        id: ViewportId,
        builder: &ViewportBuilder,
        cb: Arc<DeferredViewportUiCallback>,
    ) -> Option<Viewport> {
        let mut attrs = Window::default_attributes();
        if let Some(title) = &builder.title {
            attrs = attrs.with_title(title.clone());
        }
        if let Some(size) = builder.inner_size {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(size.x, size.y));
        }
        if let Some(pos) = builder.position {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(pos.x, pos.y));
        }
        if let Some(decorations) = builder.decorations {
            attrs = attrs.with_decorations(decorations);
        }
        if let Some(resizable) = builder.resizable {
            attrs = attrs.with_resizable(resizable);
        }
        if let Some(level) = builder.window_level {
            attrs = attrs.with_window_level(level_to_winit(level));
        }
        if let Some(visible) = builder.visible {
            attrs = attrs.with_visible(visible);
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("create viewport {:?}: {e}", id);
                return None;
            }
        };
        let mut state = egui_winit::State::new(
            self.ctx.clone(),
            id,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        state.set_max_texture_side(8192);
        let surface = Surface::new(window.clone()).ok()?;
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        window.set_visible(true);
        // 贴图/历史面板需要键盘（Esc、快捷键），创建后主动拿一次焦点；
        // 提示浮窗（builder.active = Some(false)）不该抢焦点。
        if builder.active.unwrap_or(true) {
            window.focus_window();
        }
        window.request_redraw();
        Some(Viewport {
            surface,
            state,
            info,
            cb: Some(cb),
        })
    }

    fn sync_viewports(
        &mut self,
        event_loop: &ActiveEventLoop,
        output: &BTreeMap<ViewportId, ViewportOutput>,
    ) {
        for (id, out) in output {
            if *id == ViewportId::ROOT {
                continue;
            }
            let Some(cb) = out.viewport_ui_cb.clone() else {
                continue;
            };
            if let Some(vp) = self.viewports.get_mut(id) {
                vp.cb = Some(cb);
            } else if let Some(vp) = self.create_viewport(event_loop, *id, &out.builder, cb) {
                self.windows.insert(vp.surface.window.id(), *id);
                self.viewports.insert(*id, vp);
            }
        }
        let dead: Vec<ViewportId> = self
            .viewports
            .keys()
            .copied()
            .filter(|id| !output.contains_key(id))
            .collect();
        for id in dead {
            if let Some(vp) = self.viewports.remove(&id) {
                self.windows.remove(&vp.surface.window.id());
            }
        }
    }

    fn apply_commands(&mut self, id: ViewportId, commands: &[ViewportCommand]) {
        let window = if id == ViewportId::ROOT {
            self.root.as_ref().map(|r| r.surface.window.clone())
        } else {
            self.viewports.get(&id).map(|v| v.surface.window.clone())
        };
        let Some(window) = window else {
            return;
        };
        for cmd in commands {
            if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
                eprintln!("[shell] cmd {:?} {:?}", id, cmd);
            }
            match cmd {
                ViewportCommand::Close => {
                    if id == ViewportId::ROOT {
                        if self.app.on_close(&self.ctx) {
                            self.pending_close = true;
                        } else if let Some(root) = &self.root {
                            // 让应用把“隐藏窗口”的视口命令排进下一帧并落地。
                            root.surface.window.request_redraw();
                        }
                    } else {
                        self.viewports.remove(&id);
                        self.windows.remove(&window.id());
                        return;
                    }
                }
                ViewportCommand::Title(t) => window.set_title(t),
                ViewportCommand::InnerSize(v) => {
                    let _ = window.request_inner_size(winit::dpi::LogicalSize::new(v.x, v.y));
                }
                ViewportCommand::OuterPosition(p) => {
                    window.set_outer_position(winit::dpi::LogicalPosition::new(p.x, p.y));
                }
                ViewportCommand::WindowLevel(level) => {
                    window.set_window_level(level_to_winit(*level));
                }
                ViewportCommand::Decorations(on) => window.set_decorations(*on),
                ViewportCommand::Resizable(on) => window.set_resizable(*on),
                ViewportCommand::ContentProtected(on) => {
                    let _ = window.set_content_protected(*on);
                }
                ViewportCommand::Focus => window.focus_window(),
                ViewportCommand::StartDrag => {
                    let _ = window.drag_window();
                }
                ViewportCommand::Minimized(on) => window.set_minimized(*on),
                _ => {}
            }
        }
    }

    fn render_root(&mut self) {
        let ctx = self.ctx.clone();
        let Some(root) = self.root.as_mut() else {
            return;
        };
        let clear = self.app.clear_color();
        egui_winit::update_viewport_info(&mut root.info, &ctx, &root.surface.window, false);
        let mut raw = root.state.take_egui_input(&root.surface.window);
        let mut infos = ViewportIdMap::default();
        infos.insert(ViewportId::ROOT, root.info.clone());
        for (id, vp) in &self.viewports {
            infos.insert(*id, vp.info.clone());
        }
        raw.viewports = infos;
        let mut full = ctx.run_ui(raw, |ui| self.app.ui(ui));
        root.state
            .handle_platform_output(&root.surface.window, full.platform_output.clone());

        let mut delta = std::mem::take(&mut full.textures_delta);
        root.surface.renderer.mark_textures_dirty(&delta);
        self.textures.apply(&delta);
        delta.clear();

        let ppp = full.pixels_per_point;
        let size = root.surface.window.inner_size();
        let t_tess = Instant::now();
        let prims = ctx.tessellate(full.shapes, ppp);
        let tess_ms = t_tess.elapsed().as_secs_f64() * 1000.0;
        let mut nprims = 0usize;
        let mut nverts = 0usize;
        let mut nidx = 0usize;
        let mut biggest = 0usize;
        for p in &prims {
            if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
                nprims += 1;
                nverts += m.vertices.len();
                nidx += m.indices.len();
                biggest = biggest.max(m.vertices.len());
            }
        }
        let t = Instant::now();
        let stats = root
            .surface
            .renderer
            .render(&self.textures, &prims, [size.width, size.height], ppp, clear);
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!(
                "[shell] root {}x{} tris={} meshes={} verts={} idx={} big={} px={} dirty={} full={} raster={:.2}ms",
                size.width,
                size.height,
                stats.triangles,
                nprims,
                nverts,
                nidx,
                biggest,
                stats.pixels,
                stats.dirty_area,
                stats.full,
                t.elapsed().as_secs_f64() * 1000.0
            );
        }
        let t_present = Instant::now();
        present_surface(&mut root.surface, stats);
        let present_ms = t_present.elapsed().as_secs_f64() * 1000.0;
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!("[shell] timing root tess={tess_ms:.2}ms present={present_ms:.2}ms");
        }

        let repaint = full
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::ZERO);
        if repaint.is_zero() {
            self.next_repaint = Some(Instant::now());
        } else if repaint < Duration::from_secs(3600) {
            self.next_repaint = Instant::now().checked_add(repaint);
        } else {
            self.next_repaint = None;
        }

        for (id, out) in &full.viewport_output {
            for cmd in &out.commands {
                self.pending_commands.push((*id, cmd.clone()));
            }
        }
        self.pending_sync = Some(full.viewport_output.clone());
    }

    fn render_viewport(&mut self, id: ViewportId) {
        let ctx = self.ctx.clone();
        {
            let Some(vp) = self.viewports.get_mut(&id) else {
                return;
            };
            egui_winit::update_viewport_info(&mut vp.info, &ctx, &vp.surface.window, false);
        }
        let infos = self.collect_infos();
        let clear = self.app.clear_color();
        let Some(vp) = self.viewports.get_mut(&id) else {
            return;
        };
        let mut raw = vp.state.take_egui_input(&vp.surface.window);
        raw.viewports = infos;
        let Some(cb) = vp.cb.clone() else {
            return;
        };
        let window = vp.surface.window.clone();
        let mut full = ctx.run_ui(raw, |ui| cb(ui));
        vp.state
            .handle_platform_output(&window, full.platform_output.clone());
        let mut delta = std::mem::take(&mut full.textures_delta);
        vp.surface.renderer.mark_textures_dirty(&delta);
        self.textures.apply(&delta);
        delta.clear();
        let ppp = full.pixels_per_point;
        let size = window.inner_size();
        let prims = ctx.tessellate(full.shapes, ppp);
        let stats = vp
            .surface
            .renderer
            .render(&self.textures, &prims, [size.width, size.height], ppp, clear);
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!(
                "[shell] viewport {:?} {}x{} tris={} dirty={} full={}",
                id, size.width, size.height, stats.triangles, stats.dirty_area, stats.full
            );
        }
        present_surface(&mut vp.surface, stats);

        let mut cmds = Vec::new();
        let mut delay = None;
        if let Some(out) = full.viewport_output.get(&id) {
            cmds.extend(out.commands.iter().cloned());
            delay = Some(out.repaint_delay);
        }
        if let Some(delay) = delay {
            if delay.is_zero() {
                window.request_redraw();
            } else if delay < Duration::from_secs(3600) {
                if let Some(at) = Instant::now().checked_add(delay) {
                    self.vp_repaints.insert(id, at);
                }
            } else {
                self.vp_repaints.remove(&id);
            }
        }
        for cmd in cmds {
            self.pending_commands.push((id, cmd));
        }
    }
}

impl<A: App> ApplicationHandler<UserEvent> for Shell<A> {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Repaint { delay } => {
                if delay.is_zero() {
                    if let Some(root) = &self.root {
                        root.surface.window.request_redraw();
                    }
                    for vp in self.viewports.values() {
                        vp.surface.window.request_redraw();
                    }
                } else if let Some(at) = Instant::now().checked_add(delay) {
                    // 只是“若干毫秒后重绘”：交给 about_to_wait 定时，不能立刻刷。
                    self.next_repaint = Some(self.next_repaint.map_or(at, |n| n.min(at)));
                }
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.create_root(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        let Some(target) = self.windows.get(&window_id).copied() else {
            // 已经销毁的子窗口可能还有排队的事件：忽略，绝不能当成根窗口。
            return;
        };
        let is_root = target == ViewportId::ROOT;
        let window = if is_root {
            self.root.as_ref().map(|r| r.surface.window.clone())
        } else {
            self.viewports.get(&target).map(|v| v.surface.window.clone())
        };
        let Some(window) = window else {
            return;
        };
        if is_root {
            if let WindowEvent::Focused(true) = &event {
                self.app.on_activate(&self.ctx);
            }
            if let Some(root) = self.root.as_mut() {
                let resp = root.state.on_window_event(&window, &event);
                if resp.repaint {
                    self.request_redraw(&window);
                }
            }
        } else if let Some(vp) = self.viewports.get_mut(&target) {
            // 贴图窗口是 topmost，但从后台创建时 Windows 常常不给前台激活；
            // 指针进入的瞬间主动要一次焦点，第一次点击才不会被“激活窗口”吃掉。
            if matches!(event, WindowEvent::CursorEntered { .. }) {
                window.focus_window();
            }
            let resp = vp.state.on_window_event(&window, &event);
            if resp.repaint {
                // 子视口（贴图/历史）很小，事件量也低，不做 8ms 限流：
                // 限流会让 hover/工具栏这类“单次指针事件”被吞掉。
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                if is_root {
                    if self.app.on_close(&self.ctx) {
                        self.pending_close = true;
                    } else if let Some(root) = &self.root {
                        root.surface.window.request_redraw();
                    }
                } else {
                    self.viewports.remove(&target);
                    self.windows.remove(&window_id);
                }
            }
            WindowEvent::RedrawRequested => {
                if is_root {
                    self.render_root();
                } else {
                    self.render_viewport(target);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.request_redraw(&window);
            }
            _ => {}
        }

        let cmds = std::mem::take(&mut self.pending_commands);
        for (id, cmd) in cmds {
            self.apply_commands(id, &[cmd]);
        }
        if let Some(output) = self.pending_sync.take() {
            self.sync_viewports(event_loop, &output);
        }
        if self.pending_close {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.pending_close {
            event_loop.exit();
            return;
        }
        let due: Vec<ViewportId> = self
            .vp_repaints
            .iter()
            .filter(|(_, at)| **at <= Instant::now())
            .map(|(id, _)| *id)
            .collect();
        for id in due {
            self.vp_repaints.remove(&id);
            if let Some(vp) = self.viewports.get(&id) {
                vp.surface.window.request_redraw();
            }
        }
        match self.next_repaint {
            Some(at) if at <= Instant::now() => {
                self.next_repaint = None;
                if let Some(root) = &self.root {
                    root.surface.window.request_redraw();
                }
            }
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}