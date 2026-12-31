//! Confetti and a banner for reaching the daily target.

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::model::Category;
use crate::theme;

const SECONDS: f32 = 4.0;
const PIECES: usize = 180;

struct Piece {
    /// Fired from the left corner or the right one.
    from_left: bool,
    /// Speed, as a share of the window's width and height per second.
    across: f32,
    up: f32,
    delay: f32,
    spin: f32,
    size: f32,
    tint: usize,
}

#[derive(Default)]
pub struct Party {
    started: Option<f64>,
    pieces: Vec<Piece>,
}

impl Party {
    pub fn start(&mut self, time: f64) {
        // A small random number generator is all confetti needs.
        let mut seed = (time.to_bits() as u32) | 1;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 10_000) as f32 / 10_000.0
        };
        self.pieces = (0..PIECES)
            .map(|i| Piece {
                from_left: i % 2 == 0,
                across: 0.08 + next() * 0.75,
                up: 0.9 + next() * 1.15,
                delay: next() * 0.35,
                spin: 3.0 + next() * 9.0,
                size: 6.0 + next() * 6.0,
                // Two pieces a colour, so each corner throws all four.
                tint: i / 2 % 4,
            })
            .collect();
        self.started = Some(time);
    }

    /// Draws over everything, without getting in the way of clicks.
    pub fn draw(&mut self, ctx: &egui::Context, detail: &str) {
        let Some(started) = self.started else { return };
        let t = (ctx.input(|i| i.time) - started) as f32;
        if !(0.0..SECONDS).contains(&t) {
            self.started = None;
            self.pieces.clear();
            ctx.request_repaint();
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("party"),
        ));
        let fade = ((SECONDS - t) / 0.7).min(1.0);

        for p in &self.pieces {
            let t = t - p.delay;
            if t < 0.0 {
                continue;
            }
            // Thrown hard, slowed by the air, then drifting down.
            const DRAG: f32 = 1.8;
            const FALL: f32 = 0.75;
            let slowed = (1.0 - (-DRAG * t).exp()) / DRAG;
            let across = p.across * 1.25 * slowed * screen.width();
            let x = if p.from_left {
                screen.left() + across
            } else {
                screen.right() - across
            } + (t * p.spin * 0.6).sin() * 9.0;
            let up = (p.up * 1.3 + FALL / DRAG) * slowed - FALL / DRAG * t;
            let center = pos2(x, screen.bottom() - up * screen.height());
            // Turning a paper square makes it look narrow, then wide again.
            let turn = t * p.spin;
            let (sin, cos) = (turn * 0.5).sin_cos();
            let half_w = vec2(cos, sin) * p.size * 0.5;
            let half_h = vec2(-sin, cos) * p.size * 0.5 * turn.cos().abs().max(0.15);
            let corners: Vec<Pos2> = vec![
                center - half_w - half_h,
                center + half_w - half_h,
                center + half_w + half_h,
                center - half_w + half_h,
            ];
            let tint = theme::color(Category::ALL[p.tint]).gamma_multiply(fade);
            painter.add(Shape::convex_polygon(corners, tint, Stroke::NONE));
        }

        // The banner drops into place with a small bounce.
        let arrive = (t / 0.45).min(1.0) - 1.0;
        let bounce = 1.0 + 2.7 * arrive.powi(3) + 1.7 * arrive.powi(2);
        let alpha = (t / 0.25).min(1.0) * fade;
        let ink = |c: Color32| c.gamma_multiply(alpha);
        let title = painter.layout_no_wrap(
            "Daily target reached".to_owned(),
            FontId::new(26.0, theme::semibold()),
            ink(theme::colors().ink),
        );
        let size = vec2(title.size().x.max(260.0) + 56.0, 118.0);
        let center = pos2(screen.center().x, screen.top() + screen.height() * 0.34 * bounce);
        let card = Rect::from_center_size(center, size);
        painter.rect(
            card,
            14.0,
            ink(theme::colors().surface),
            Stroke::new(2.0_f32, ink(theme::colors().success)),
            StrokeKind::Inside,
        );
        // Four dots, one per study type, popping in turn.
        for c in Category::ALL {
            let pop = ((t - 0.3 - 0.09 * c.index() as f32) / 0.2).clamp(0.0, 1.0);
            let at = pos2(center.x + (c.index() as f32 - 1.5) * 22.0, card.top() + 22.0);
            painter.circle_filled(at, 6.0 * pop, ink(theme::color(c)));
        }
        let title_at = pos2(center.x - title.size().x / 2.0, card.top() + 38.0);
        painter.galley(title_at, title, theme::colors().ink);
        painter.text(
            pos2(center.x, card.bottom() - 25.0),
            Align2::CENTER_CENTER,
            detail,
            FontId::proportional(14.5),
            ink(theme::colors().muted),
        );
        ctx.request_repaint();
    }
}
