use egui::{epaint::ClippedPrimitive, Color32, TexturesDelta};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use padada_render::TextureStore;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use winit::window::Window;

pub(super) enum Backend {
    Idle,
    Starting(mpsc::Receiver<Option<Hardware>>),
    Ready(Box<Canvas>),
    Cpu,
}

impl Backend {
    pub fn new() -> Self {
        backend_for(std::env::var("PADADA_RENDERER").ok().as_deref())
    }

    pub fn active(&self) -> bool {
        matches!(self, Self::Ready(_))
    }

    // Only the root capture surface is accelerated. Pins keep the shared CPU textures.
    pub fn prepare(&mut self, active: bool, window: &Arc<Window>, store: &TextureStore) {
        if !active {
            if self.active() {
                *self = Self::Idle;
            }
            if let Self::Starting(rx) = self {
                if !matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                    *self = Self::Idle;
                }
            }
            return;
        }
        match self {
            Self::Idle => {
                let (tx, rx) = mpsc::channel();
                let wake = Arc::downgrade(window);
                *self = if std::thread::Builder::new()
                    .name("gpu-init".into())
                    .spawn(move || {
                        let result = pollster::block_on(Hardware::open());
                        if tx.send(result).is_ok() {
                            if let Some(window) = wake.upgrade() {
                                window.request_redraw();
                            }
                        }
                    })
                    .is_ok()
                {
                    Self::Starting(rx)
                } else {
                    Self::Cpu
                };
            }
            Self::Starting(rx) => {
                let hw = match rx.try_recv() {
                    Ok(hw) => hw,
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(_) => None,
                };
                *self = match hw.and_then(|hw| Canvas::new(hw, window.clone(), store)) {
                    Some(canvas) => Self::Ready(Box::new(canvas)),
                    None => Self::Cpu,
                };
            }
            _ => {}
        }
    }

    pub fn update(&mut self, delta: &TexturesDelta) {
        if let Self::Ready(canvas) = self {
            for (id, changes) in &delta.set {
                for change in changes {
                    if !canvas.upload(*id, change) {
                        *self = Self::Cpu;
                        return;
                    }
                }
            }
        }
    }
    pub fn free(&mut self, delta: &TexturesDelta) {
        if let Self::Ready(canvas) = self {
            for id in &delta.free {
                canvas.renderer.free_texture(id);
            }
        }
    }
    pub fn present(
        &mut self,
        screen: ScreenDescriptor,
        jobs: &[ClippedPrimitive],
        clear: Color32,
    ) -> bool {
        if let Self::Ready(canvas) = self {
            if canvas.draw(screen, jobs, clear) {
                return true;
            }
            *self = Self::Cpu;
        }
        false
    }
}

pub(super) struct Hardware {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    failed: Arc<AtomicBool>,
}
fn hardware(kind: wgpu::DeviceType) -> bool {
    matches!(
        kind,
        wgpu::DeviceType::IntegratedGpu
            | wgpu::DeviceType::DiscreteGpu
            | wgpu::DeviceType::VirtualGpu
    )
}
impl Hardware {
    async fn open() -> Option<Self> {
        for backends in [wgpu::Backends::DX12 | wgpu::Backends::METAL, wgpu::Backends::VULKAN] {
            if !wgpu::Instance::enabled_backend_features().intersects(backends) {
                continue;
            }
            if let Some(hw) = Self::try_backend(backends).await {
                return Some(hw);
            }
        }
        None
    }

    async fn try_backend(backends: wgpu::Backends) -> Option<Self> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        // The same HWND returns to GDI for settings. A flip-model HWND swap
        // chain can keep displaying its last buffer over subsequent GDI frames.
        // A detachable composition visual releases that layer with the surface.
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(desc);
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                ..Default::default()
            })
            .await
            .ok()?;
        let info = adapter.get_info();
        if !hardware(info.device_type) {
            return None;
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    // DX12 sizes the shader-visible heap from this limit. egui needs
                    // one texture binding per live image plus a shared uniform.
                    max_non_sampler_bindings: 4096,
                    ..wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .ok()?;
        let failed = Arc::new(AtomicBool::new(false));
        let lost = failed.clone();
        device.set_device_lost_callback(move |_, _| lost.store(true, Ordering::Release));
        let error = failed.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            eprintln!("[gpu] {e}");
            error.store(true, Ordering::Release);
        }));
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!("[gpu] {} {:?}", info.name, info.backend);
        }
        Some(Self {
            instance,
            adapter,
            device,
            queue,
            failed,
        })
    }
}

pub(super) struct Canvas {
    surface: wgpu::Surface<'static>,
    renderer: Renderer,
    hw: Hardware,
    config: wgpu::SurfaceConfiguration,
}
impl Canvas {
    fn new(hw: Hardware, window: Arc<Window>, store: &TextureStore) -> Option<Self> {
        let surface = hw.instance.create_surface(window).ok()?;
        let mut config = surface.get_default_config(&hw.adapter, 1, 1)?;
        config.format = surface
            .get_capabilities(&hw.adapter)
            .formats
            .into_iter()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })?;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        config.width = 0;
        let renderer = Renderer::new(
            &hw.device,
            config.format,
            RendererOptions {
                dithering: false,
                ..Default::default()
            },
        );
        let mut canvas = Self {
            surface,
            renderer,
            hw,
            config,
        };
        for (id, image) in store.snapshot() {
            if !canvas.upload(id, &image) {
                return None;
            }
        }
        Some(canvas)
    }
    fn upload(&mut self, id: egui::TextureId, d: &egui::epaint::ImageDelta) -> bool {
        let limit = self.hw.device.limits().max_texture_dimension_2d as usize;
        if d.image.size().into_iter().any(|n| n == 0 || n > limit)
            || self.hw.failed.load(Ordering::Acquire)
        {
            return false;
        }
        self.renderer
            .update_texture(&self.hw.device, &self.hw.queue, id, d);
        true
    }
    fn draw(
        &mut self,
        screen: ScreenDescriptor,
        jobs: &[ClippedPrimitive],
        clear: Color32,
    ) -> bool {
        let Hardware {
            device,
            queue,
            failed,
            ..
        } = &self.hw;
        let [w, h] = screen.size_in_pixels;
        if failed.load(Ordering::Acquire) || w.max(h) > device.limits().max_texture_dimension_2d {
            return false;
        }
        if (self.config.width, self.config.height) != (w, h) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(device, &self.config);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.config.width = 0;
                frame
            }
            _ => return false,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let commands = self
            .renderer
            .update_buffers(device, queue, &mut encoder, jobs, &screen);
        let [r, g, b, a] = clear.to_array().map(|c| f64::from(c) / 255.);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.renderer
            .render(&mut pass.forget_lifetime(), jobs, &screen);
        queue.submit(commands.into_iter().chain([encoder.finish()]));
        queue.present(frame);
        !failed.load(Ordering::Acquire)
    }
}

fn backend_for(renderer: Option<&str>) -> Backend {
    if renderer.is_some_and(|s| s.eq_ignore_ascii_case("cpu")) {
        Backend::Cpu
    } else {
        Backend::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_env_starts_in_cpu_backend() {
        assert!(matches!(backend_for(Some("cpu")), Backend::Cpu));
        assert!(matches!(backend_for(Some("CPU")), Backend::Cpu));
        assert!(matches!(backend_for(None), Backend::Idle));
        assert!(matches!(backend_for(Some("auto")), Backend::Idle));
    }

    #[test]
    fn integrated_and_discrete_but_never_software() {
        use wgpu::DeviceType::*;
        assert!(hardware(IntegratedGpu) && hardware(DiscreteGpu));
        assert!(!hardware(Cpu) && !hardware(Other));
    }
}
