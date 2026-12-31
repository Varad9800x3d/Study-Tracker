//! The short animation when the app opens: the logo draws itself, then the
//! window shows through. A click or a key skips it.

use std::f32::consts::TAU;

use egui::epaint::Mesh;
use egui::{
    Align2, Color32, FontId, Id, Order, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2,
};

use crate::theme;

const LENGTH: f64 = 1.8;
const FADE_FROM: f32 = 1.4;

#[derive(Default)]
pub struct Splash {
    /// When the first frame was drawn.
    start: Option<f64>,
    done: bool,
}

/// How far through the stretch from `from` to `to` seconds, easing to a stop.
fn ease(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn bezier(p: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    (0..4).fold((0.0, 0.0), |a, i| (a.0 + w[i] * p[i].0, a.1 + w[i] * p[i].1))
}

/// The icon from assets/logo.svg, drawn part by part. `place` turns its 256
/// unit square into screen points.
fn logo(
    painter: &egui::Painter,
    t: f32,
    alpha: f32,
    size: f32,
    place: impl Fn(f32, f32) -> Pos2,
) {
    let unit = size / 256.0;
    let tint = |hex: u32| {
        let [_, r, g, b] = hex.to_be_bytes();
        Color32::from_rgb(r, g, b).gamma_multiply(alpha)
    };
    let tile = Rect::from_min_max(place(6.0, 6.0), place(250.0, 250.0));
    painter.rect_filled(tile, 54.0 * unit, tint(0x1C2433));

    // The ring sweeps round clockwise from the top.
    let reached = -90.0 + 360.0 * ease(t, 0.1, 1.0);
    for (from, to, color) in [
        (-88.0, 23.0, 0x4C8DFF),
        (27.0, 88.0, 0xAE72F5),
        (92.0, 173.0, 0x23BD86),
        (177.0, 218.0, 0xF5A524),
        (222.0, 268.0, 0x3A455C),
    ] {
        let to = f32::min(to, reached);
        if to <= from {
            continue;
        }
        let steps = ((to - from) / 4.0).ceil().max(1.0) as usize;
        let points = (0..=steps)
            .map(|i| {
                let angle = (from + (to - from) * i as f32 / steps as f32) / 360.0 * TAU;
                place(128.0 + 88.0 * angle.cos(), 128.0 + 88.0 * angle.sin())
            })
            .collect();
        painter.add(Shape::line(points, Stroke::new(24.0 * unit, tint(color))));
    }

    // The book opens out from its spine.
    let open = ease(t, 0.5, 1.1);
    if open <= 0.0 {
        return;
    }
    let white = tint(0xFFFFFF);
    let top = [(123.0, 103.0), (110.0, 91.0), (92.0, 88.0), (76.0, 92.0)];
    let bottom = [(123.0, 166.0), (110.0, 154.0), (92.0, 151.0), (76.0, 155.0)];
    for mirror in [false, true] {
        let page = |p: (f32, f32)| {
            let x = 128.0 + (p.0 - 128.0) * open;
            place(if mirror { 256.0 - x } else { x }, p.1)
        };
        const STEPS: u32 = 14;
        let edge = |curve| -> Vec<Pos2> {
            (0..=STEPS)
                .map(|i| page(bezier(curve, i as f32 / STEPS as f32)))
                .collect()
        };
        let (upper, mut lower) = (edge(top), edge(bottom));
        let mut mesh = Mesh::default();
        for (a, b) in upper.iter().zip(&lower) {
            mesh.colored_vertex(*a, white);
            mesh.colored_vertex(*b, white);
        }
        for i in 0..STEPS {
            let v = i * 2;
            mesh.add_triangle(v, v + 1, v + 2);
            mesh.add_triangle(v + 1, v + 3, v + 2);
        }
        painter.add(mesh);
        // A thin outline smooths the edges of the fill.
        lower.reverse();
        let outline = upper.into_iter().chain(lower).collect();
        painter.add(Shape::closed_line(outline, Stroke::new(1.0_f32, white)));
    }
}

impl Splash {
    pub fn draw(&mut self, ctx: &egui::Context) {
        if self.done {
            return;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let skipped = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if skipped || now - start >= LENGTH {
            self.done = true;
            ctx.request_repaint();
            return;
        }
        let t = (now - start) as f32;
        let cover = 1.0 - ease(t, FADE_FROM, LENGTH as f32);
        let screen = ctx.content_rect();
        let clicked = egui::Area::new(Id::new("splash"))
            .order(Order::Tooltip)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                // Takes the clicks, so none land on the screen underneath.
                let (_, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                let painter = ui.painter();
                let p = theme::colors();
                painter.rect_filled(screen, 0.0, p.paper.gamma_multiply(cover));

                let grow = ease(t, 0.0, 0.35);
                let size = 190.0 * (0.85 + 0.15 * grow);
                let middle = screen.center() - vec2(0.0, 30.0);
                logo(painter, t, grow * cover, size, |x, y| {
                    middle + vec2(x - 128.0, y - 128.0) * (size / 256.0)
                });

                let named = ease(t, 0.8, 1.15);
                painter.text(
                    pos2(middle.x, middle.y + 122.0 + 8.0 * (1.0 - named)),
                    Align2::CENTER_CENTER,
                    "Study Tracker",
                    FontId::new(28.0, theme::semibold()),
                    p.ink.gamma_multiply(named * cover),
                );
                response.clicked()
            })
            .inner;
        if clicked {
            self.done = true;
        }
        ctx.request_repaint();
    }
}
