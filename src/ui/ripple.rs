use super::theme::ease_out_cubic;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

const RIPPLE_DURATION: f32 = 0.32;
const RIPPLE_STORE_KEY: &str = "localy_ripple_store";

#[derive(Clone, Copy, PartialEq, Eq)]
enum RippleKind {
    DarkSurface,
    LightSurface,
    Icon,
}

#[derive(Clone)]
struct Ripple {
    id: egui::Id,
    origin: Pos2,
    start_time: f64,
    kind: RippleKind,
}

#[derive(Clone, Default)]
struct RippleStore {
    ripples: Vec<Ripple>,
}

pub fn prune_ripples(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let mut has_active = false;
    ctx.data_mut(|d| {
        let store = d.get_temp_mut_or_default::<RippleStore>(egui::Id::new(RIPPLE_STORE_KEY));
        store
            .ripples
            .retain(|r| ((now - r.start_time) as f32) < RIPPLE_DURATION);
        has_active = !store.ripples.is_empty();
    });
    if has_active {
        ctx.request_repaint();
    }
}

pub fn trigger_ripple(ctx: &egui::Context, id: egui::Id, origin: Pos2, light_surface: bool) {
    let kind = if light_surface {
        RippleKind::LightSurface
    } else {
        RippleKind::DarkSurface
    };
    trigger_ripple_kind(ctx, id, origin, kind);
}

fn trigger_ripple_kind(ctx: &egui::Context, id: egui::Id, origin: Pos2, kind: RippleKind) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let store = d.get_temp_mut_or_default::<RippleStore>(egui::Id::new(RIPPLE_STORE_KEY));
        store.ripples.push(Ripple {
            id,
            origin,
            start_time: now,
            kind,
        });
    });
    ctx.request_repaint();
}

pub fn handle_ripple(
    painter: &egui::Painter,
    ctx: &egui::Context,
    id: egui::Id,
    rect: Rect,
    corner_radius: f32,
    resp: &egui::Response,
    light_surface: bool,
) {
    if resp.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
        let origin = resp.interact_pointer_pos().unwrap_or(rect.center());
        trigger_ripple(ctx, id, origin, light_surface);
    }
    paint_ripples_for(painter, ctx, id, rect, corner_radius);
}

pub fn handle_icon_ripple(
    painter: &egui::Painter,
    ctx: &egui::Context,
    id: egui::Id,
    rect: Rect,
    corner_radius: f32,
    resp: &egui::Response,
) {
    if resp.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
        let origin = resp.interact_pointer_pos().unwrap_or(rect.center());
        trigger_ripple_kind(ctx, id, origin, RippleKind::Icon);
    }
    paint_ripples_for(painter, ctx, id, rect, corner_radius);
}

pub fn paint_ripples_for(
    painter: &egui::Painter,
    ctx: &egui::Context,
    id: egui::Id,
    rect: Rect,
    corner_radius: f32,
) {
    let now = ctx.input(|i| i.time);
    let matching: Vec<Ripple> = ctx.data(|d| {
        d.get_temp::<RippleStore>(egui::Id::new(RIPPLE_STORE_KEY))
            .map(|s| s.ripples.iter().filter(|r| r.id == id).cloned().collect())
            .unwrap_or_default()
    });

    if matching.is_empty() {
        return;
    }

    let r_clamped = corner_radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let clip_poly = build_rounded_rect_polygon(rect, r_clamped);

    for ripple in matching {
        let elapsed = (now - ripple.start_time) as f32;
        if !(0.0..RIPPLE_DURATION).contains(&elapsed) {
            continue;
        }
        let t = elapsed / RIPPLE_DURATION;
        let expand_t = (t / 0.60).min(1.0);
        let eased = ease_out_cubic(expand_t);
        let fade_in = (t / 0.08).min(1.0);
        let fade_out = (1.0 - t).powf(1.4);
        let alpha_factor = fade_in * fade_out;

        let origin = Pos2::new(
            ripple.origin.x.clamp(rect.left(), rect.right()),
            ripple.origin.y.clamp(rect.top(), rect.bottom()),
        );

        let max_dist = [
            origin.distance(rect.left_top()),
            origin.distance(rect.right_top()),
            origin.distance(rect.left_bottom()),
            origin.distance(rect.right_bottom()),
        ]
        .into_iter()
        .fold(0.0_f32, f32::max);

        let radius = 8.0 + (max_dist * 1.15) * eased;

        const CIRCLE_SEGS: usize = 44;
        let mut poly = Vec::with_capacity(CIRCLE_SEGS);
        for i in 0..CIRCLE_SEGS {
            let angle = (i as f32 / CIRCLE_SEGS as f32) * std::f32::consts::TAU;
            poly.push(Pos2::new(
                origin.x + radius * angle.cos(),
                origin.y + radius * angle.sin(),
            ));
        }

        let clipped = clip_polygon_to_convex(poly, &clip_poly);
        if clipped.len() < 3 {
            continue;
        }

        let fill = match ripple.kind {
            RippleKind::LightSurface => {
                Color32::from_rgba_unmultiplied(150, 150, 150, (9.0 * alpha_factor).round() as u8)
            }
            RippleKind::DarkSurface => {
                Color32::from_rgba_unmultiplied(96, 96, 96, (5.0 * alpha_factor).round() as u8)
            }
            RippleKind::Icon => {
                Color32::from_rgba_unmultiplied(255, 255, 255, (30.0 * alpha_factor).round() as u8)
            }
        };

        painter.add(egui::Shape::convex_polygon(clipped, fill, Stroke::NONE));
    }
    ctx.request_repaint();
}

fn build_rounded_rect_polygon(rect: Rect, radius: f32) -> Vec<Pos2> {
    if radius <= 0.5 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }

    const ARC_STEPS: usize = 5;
    let corners = [
        (
            Pos2::new(rect.right() - radius, rect.top() + radius),
            -std::f32::consts::FRAC_PI_2,
            0.0_f32,
        ),
        (
            Pos2::new(rect.right() - radius, rect.bottom() - radius),
            0.0_f32,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
            std::f32::consts::FRAC_PI_2 * 3.0,
        ),
    ];

    let mut pts = Vec::with_capacity(corners.len() * (ARC_STEPS + 1));
    for (center, a0, a1) in corners {
        for s in 0..=ARC_STEPS {
            let a = a0 + (a1 - a0) * (s as f32 / ARC_STEPS as f32);
            let p = Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
            if pts
                .last()
                .map(|prev: &Pos2| prev.distance_sq(p) > 0.01)
                .unwrap_or(true)
            {
                pts.push(p);
            }
        }
    }
    if pts.len() > 2 && pts.first().unwrap().distance_sq(*pts.last().unwrap()) <= 0.01 {
        pts.pop();
    }
    pts
}

fn clip_polygon_to_convex(mut subject: Vec<Pos2>, clip_cw: &[Pos2]) -> Vec<Pos2> {
    let n = clip_cw.len();
    if n < 3 || subject.len() < 3 {
        return Vec::new();
    }

    let mut output = Vec::with_capacity(subject.len() + 8);
    for i in 0..n {
        let a = clip_cw[i];
        let b = clip_cw[(i + 1) % n];
        let edge = b - a;
        if edge.length_sq() < 1e-6 {
            continue;
        }

        output.clear();
        if subject.is_empty() {
            break;
        }

        let mut prev = *subject.last().unwrap();
        let mut prev_d = edge.x * (prev.y - a.y) - edge.y * (prev.x - a.x);

        for &curr in &subject {
            let curr_d = edge.x * (curr.y - a.y) - edge.y * (curr.x - a.x);
            let curr_in = curr_d >= 0.0;
            let prev_in = prev_d >= 0.0;

            if curr_in {
                if !prev_in {
                    let denom = prev_d - curr_d;
                    if denom.abs() > 1e-6 {
                        let t = prev_d / denom;
                        output.push(Pos2::new(
                            prev.x + (curr.x - prev.x) * t,
                            prev.y + (curr.y - prev.y) * t,
                        ));
                    }
                }
                output.push(curr);
            } else if prev_in {
                let denom = prev_d - curr_d;
                if denom.abs() > 1e-6 {
                    let t = prev_d / denom;
                    output.push(Pos2::new(
                        prev.x + (curr.x - prev.x) * t,
                        prev.y + (curr.y - prev.y) * t,
                    ));
                }
            }

            prev = curr;
            prev_d = curr_d;
        }

        std::mem::swap(&mut subject, &mut output);
    }

    subject
}
