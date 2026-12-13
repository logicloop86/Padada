use std::time::{Duration, Instant};
struct Probe(Instant, Option<egui::TextureHandle>);
impl padada_shell::App for Probe {
    fn accelerate_canvas(&self) -> bool {
        self.0.elapsed().as_secs() < 5
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        let elapsed = self.0.elapsed();
        if elapsed.as_secs() >= 6 {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let tex = self.1.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "sample",
                egui::ColorImage::filled([640, 360], egui::Color32::DARK_GRAY),
                egui::TextureOptions::NEAREST,
            )
        });
        let rect = ui.max_rect();
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
        ui.painter().line_segment(
            [
                rect.left_center(),
                rect.center() + egui::vec2(0., elapsed.as_secs_f32().sin() * 100.),
            ],
            egui::Stroke::new(4., egui::Color32::GREEN),
        );
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    padada_shell::run_with(
        egui::Context::default(),
        Probe(Instant::now(), None),
        padada_shell::WindowOptions {
            title: "Padada GPU test".into(),
            inner_size: (640., 360.),
            ..Default::default()
        },
    )
}
