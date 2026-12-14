use super::*;
use astro3d::{render::View, scene::Pose};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

const COLORS: [Color32; 3] = [
    Color32::from_rgb(255, 88, 85),
    Color32::from_rgb(113, 222, 119),
    Color32::from_rgb(71, 160, 255),
];
const STEPS: usize = 96;

#[derive(Clone, Copy, PartialEq)]
pub struct Handle {
    pub tool: Tool,
    pub axis: usize,
}

#[derive(Clone, Copy)]
struct Ring {
    u: Vec2,
    v: Vec2,
    near: [f32; 2],
}

impl Ring {
    fn point(self, t: f32) -> Vec2 {
        self.u * t.cos() + self.v * t.sin()
    }
    fn tangent(self, t: f32) -> Vec2 {
        self.v * t.cos() - self.u * t.sin()
    }
    fn depth(self, t: f32) -> f32 {
        self.near[0] * t.cos() + self.near[1] * t.sin()
    }
    fn angle(self, p: Vec2) -> f32 {
        self.u.rot90().dot(p).atan2(p.rot90().dot(self.v))
    }
}

pub struct Gizmo {
    center: Pos2,
    radius: f32,
    dirs: [Vec2; 3],
    rings: [Ring; 3],
    tips: [f32; 3],
    tool: Tool,
}

impl Gizmo {
    pub fn new(view: &View, center: Pos2, orientation: Quat, tool: Tool, joint: bool) -> Self {
        let radius = if joint { 74. } else { 144. };
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| orientation * axis);
        let dirs = axes.map(|a| vec2(a.dot(view.right), -a.dot(view.up)));
        let rings = std::array::from_fn(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            Ring {
                u: dirs[j] * radius,
                v: dirs[k] * radius,
                near: [axes[j].dot(view.back), axes[k].dot(view.back)],
            }
        });
        let mut gizmo = Self {
            center,
            radius,
            dirs,
            rings,
            tool,
            tips: [0.; 3],
        };
        if gizmo.visible(Tool::Rotate) {
            for i in 0..3 {
                gizmo.tips[i] = gizmo.tip_angle(i);
            }
        }
        gizmo
    }

    // Prefer the near half and leave room for the other handles as the camera orbits.
    fn tip_angle(&self, i: usize) -> f32 {
        let ring = self.rings[i];
        let score = |t: f32| {
            let offset = ring.point(t);
            let mut clearance = offset.length();
            if self.tool == Tool::Select {
                for j in 0..3 {
                    let end = self.end(j, Tool::Move) - self.center;
                    let along = (offset.dot(end) / end.length_sq().max(1.)).clamp(0., 1.);
                    clearance = clearance.min((offset - end * along).length());
                }
            }
            for j in 0..i {
                clearance = clearance.min((offset - self.rings[j].point(self.tips[j])).length());
            }
            let crossing = (t * 2.).sin().abs();
            clearance.min(26.)
                + ring.depth(t) * 4.
                + crossing * 7.
                + ring.tangent(t).length() / self.radius * 3.
        };
        (0..24)
            .map(|n| TAU * (n as f32 + 0.5) / 24.)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap()
    }

    fn visible(&self, t: Tool) -> bool {
        self.tool == Tool::Select || self.tool == t
    }

    fn end(&self, axis: usize, tool: Tool) -> Pos2 {
        let d = self.dirs[axis];
        let length = match (self.tool, tool) {
            (Tool::Select, Tool::Scale) => self.radius * 0.57,
            (Tool::Select, Tool::Move) => self.radius + 47.,
            _ => self.radius + 14.,
        };
        let mut projected = length * d.length().sqrt().max(0.72);
        if tool == Tool::Move && self.tool == Tool::Select {
            projected = projected.max(self.radius + 22.);
        }
        self.center + d.normalized() * projected
    }

    pub fn hit(&self, pos: Pos2) -> Option<Handle> {
        if self.visible(Tool::Rotate) {
            for (i, ring) in self.rings.iter().enumerate() {
                if (self.center + ring.point(self.tips[i])).distance(pos) < 10. {
                    return Some(Handle {
                        tool: Tool::Rotate,
                        axis: i,
                    });
                }
            }
        }
        let mut best = None;
        let mut distance = 9.;
        let mut consider = |tool, axis, d: f32| {
            if d < distance {
                best = Some(Handle { tool, axis });
                distance = d;
            }
        };
        for axis in 0..3 {
            if self.dirs[axis].length() < 0.06 {
                continue;
            }
            for tool in [Tool::Scale, Tool::Move] {
                if !self.visible(tool) {
                    continue;
                }
                let end = self.end(axis, tool);
                if end.distance(pos) < 11. {
                    return Some(Handle { tool, axis });
                }
                if self.tool == Tool::Select && tool == Tool::Scale {
                    continue;
                }
                let dir = self.dirs[axis].normalized();
                let along = (pos - self.center).dot(dir);
                if along > 12. && along < end.distance(self.center) {
                    consider(tool, axis, (pos - self.center).dot(dir.rot90()).abs());
                }
            }
        }
        if self.visible(Tool::Rotate) {
            for (i, ring) in self.rings.iter().enumerate() {
                for k in 0..STEPS {
                    let t = k as f32 * TAU / STEPS as f32;
                    consider(Tool::Rotate, i, (self.center + ring.point(t)).distance(pos));
                }
            }
        }
        best
    }

    pub fn start(&self, pos: Pos2) -> Option<Drag> {
        let handle = self.hit(pos)?;
        let i = handle.axis;
        let ring = self.rings[i];
        let d = pos - self.center;
        let tangent = if ring.u.length_sq() > ring.v.length_sq() {
            ring.u
        } else {
            ring.v
        };
        Some(Drag {
            handle,
            ring,
            center: self.center,
            dir: self.dirs[i],
            tangent: tangent.normalized(),
            edge_on: ring.u.rot90().dot(ring.v).abs() < self.radius * self.radius * 0.12,
            previous: d,
        })
    }

    pub fn paint(&self, p: &Painter, hover: Option<Handle>, locked: Option<usize>) {
        let active = |i, tool| hover == Some(Handle { tool, axis: i }) || locked == Some(i);
        if self.visible(Tool::Rotate) {
            for front in [false, true] {
                for (i, ring) in self.rings.iter().enumerate() {
                    let highlight = active(i, Tool::Rotate);
                    let width = if highlight {
                        4.4
                    } else if front {
                        3.0
                    } else {
                        1.9
                    };
                    let col = gray(if highlight {
                        255
                    } else if front {
                        218
                    } else {
                        128
                    });
                    let mut points = Vec::new();
                    for k in 0..=STEPS {
                        let t = k as f32 * TAU / STEPS as f32;
                        let pt = self.center + ring.point(t);
                        if (ring.depth(t) >= 0.) == front {
                            points.push(pt);
                        } else if !points.is_empty() {
                            points.push(pt);
                            stroke_path(p, std::mem::take(&mut points), width, col);
                        }
                    }
                    if points.len() > 1 {
                        stroke_path(p, points, width, col);
                    }
                }
            }
            for (i, ring) in self.rings.iter().enumerate() {
                let t = self.tips[i];
                let pt = self.center + ring.point(t);
                let dir = ring.tangent(t).normalized();
                arrow(
                    p,
                    pt + dir * 7.,
                    dir,
                    COLORS[i],
                    if active(i, Tool::Rotate) { 9. } else { 7. },
                );
            }
        }
        for (axis, d) in self.dirs.iter().enumerate() {
            if d.length() < 0.06 {
                continue;
            }
            let dir = d.normalized();
            let tool = if self.visible(Tool::Move) {
                Tool::Move
            } else {
                Tool::Scale
            };
            if !self.visible(tool) {
                continue;
            }
            let pt = self.end(axis, tool);
            let focused = active(axis, tool);
            let width = if focused { 3.8 } else { 2.3 };
            stroke_path(
                p,
                vec![self.center, pt],
                width,
                gray(if focused { 255 } else { 214 }),
            );
            if self.visible(Tool::Move) {
                arrow(
                    p,
                    pt + dir * 7.,
                    dir,
                    COLORS[axis],
                    if focused { 11. } else { 9. },
                );
            }
            if self.visible(Tool::Scale) {
                let pos = self.end(axis, Tool::Scale);
                let radius = if active(axis, Tool::Scale) { 8. } else { 6. };
                cube_tip(p, pos, radius, COLORS[axis]);
            }
        }
        p.circle(self.center, 5., gray(240), Stroke::new(2_f32, gray(24)));
        if let Some(handle) = hover {
            let verb = match handle.tool {
                Tool::Move => "Mover",
                Tool::Scale => "Escalar",
                _ => "Girar",
            };
            let label = format!("{} · {}", verb, ["X", "Y", "Z"][handle.axis]);
            let at = self.center + vec2(13., 13.);
            let text = p.layout_no_wrap(label, font(12.), gray(249));
            p.rect_filled(
                Rect::from_min_size(at, text.size()).expand(4.),
                4.,
                gray(26),
            );
            p.galley(at, text, gray(249));
        }
    }
}

fn stroke_path(p: &Painter, points: Vec<Pos2>, width: f32, color: Color32) {
    p.add(Shape::line(
        points.clone(),
        Stroke::new(width + 2., Color32::from_black_alpha(165)),
    ));
    p.add(Shape::line(points, Stroke::new(width, color)));
}
fn cube_tip(p: &Painter, pos: Pos2, r: f32, color: Color32) {
    let x = vec2(0.86, 0.36) * r;
    let z = vec2(-0.86, 0.36) * r;
    let y = vec2(0., 1.05) * r;
    let top = pos - y * 0.5;
    let a = top - x - z;
    let b = top + x - z;
    let c = top + x + z;
    let d = top - x + z;
    let outline = Stroke::new(1.2_f32, gray(23));
    p.add(Shape::convex_polygon(
        vec![a, b, c, d],
        color.lerp_to_gamma(Color32::WHITE, 0.36),
        outline,
    ));
    p.add(Shape::convex_polygon(
        vec![d, c, c + y, d + y],
        color,
        outline,
    ));
    p.add(Shape::convex_polygon(
        vec![c, b, b + y, c + y],
        color.gamma_multiply(0.78),
        outline,
    ));
}

fn arrow(p: &Painter, tip: Pos2, dir: Vec2, color: Color32, size: f32) {
    let base = tip - dir * size * 2.;
    let side = dir.rot90() * size * 0.86;
    p.add(Shape::convex_polygon(
        vec![tip, base + side, base - side],
        color,
        Stroke::new(1.4_f32, gray(21)),
    ));
    p.add(Shape::convex_polygon(
        vec![tip - dir, base + side * 0.85, base],
        Color32::from_white_alpha(60),
        Stroke::NONE,
    ));
}

pub struct Drag {
    pub handle: Handle,
    ring: Ring,
    center: Pos2,
    dir: Vec2,
    previous: Vec2,
    tangent: Vec2,
    edge_on: bool,
}

impl Drag {
    pub fn apply(&mut self, pose: &mut Pose, pos: Pos2, fine: bool, world_units_per_pixel: f32) {
        let current = pos - self.center;
        let delta = current - self.previous;
        let speed = if fine { 0.1 } else { 1. };
        let i = self.handle.axis;
        let axis = [Vec3::X, Vec3::Y, Vec3::Z][i];
        match self.handle.tool {
            Tool::Move => {
                let distance = delta.dot(self.dir) / self.dir.length_sq().max(0.04);
                pose.position += (pose.quat() * axis) * distance * speed * world_units_per_pixel;
                pose.position = pose.position.clamp(Vec3::splat(-1e5), Vec3::splat(1e5));
            }
            Tool::Scale => {
                let factor = (delta.dot(self.dir.normalized()) * speed * 0.01).exp();
                pose.scale[i] = (pose.scale[i] * factor).clamp(0.001, 1e4);
            }
            Tool::Rotate => {
                let angle = if self.edge_on {
                    delta.dot(self.tangent) * 0.012
                } else {
                    let change = self.ring.angle(current) - self.ring.angle(self.previous);
                    change.sin().atan2(change.cos())
                };
                let q = pose.quat() * Quat::from_axis_angle(axis, angle * speed);
                pose.rotation = nearest_angles(q, pose.rotation);
            }
            _ => {}
        }
        self.previous = current;
    }
}

// Keep continuous Euler channels when crossing a phase boundary during a drag.
fn nearest_angles(q: Quat, previous: Vec3) -> Vec3 {
    let wrap = |v: Vec3| v + ((previous - v) / 360.).round() * 360.;
    let r = Pose::angles(q);
    let a = wrap(r);
    let b = wrap(Vec3::new(180. - r.x, r.y + 180., r.z + 180.));
    if b.distance_squared(previous) < a.distance_squared(previous) {
        b
    } else {
        a
    }
}
