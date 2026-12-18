//! Procedural deep-space star field: thousands of tiny quads on a far shell.
//! Brightness, size, color temperature, twinkle phase — all seeded per star.
//! Twinkling runs entirely in the fragment shader (zero CPU work per frame).

use crate::sphere::{empty_mesh, make_vertex, TAU};
use macroquad::models::Mesh;
use macroquad::prelude::*;
use macroquad::rand::gen_range;

pub fn build_stars(count: usize) -> Mesh {
    let mut g = empty_mesh();
    g.vertices.reserve(count * 4);
    g.indices.reserve(count * 6);
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

    for _ in 0..count {
        // Uniform random direction on the sphere.
        let z = gen_range(-1.0f32, 1.0);
        let a = gen_range(0.0f32, TAU);
        let r = (1.0 - z * z).max(0.0).sqrt();
        let dir = vec3(r * a.cos(), z, r * a.sin());

        let up = if dir.y.abs() > 0.95 {
            vec3(1.0, 0.0, 0.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let t = dir.cross(up).normalize();
        let b = dir.cross(t);

        // Mostly tiny + faint, a few larger + bright (power distributions).
        let size = 0.055 + gen_range(0.0f32, 1.0).powf(3.0) * 0.30;
        let bright = 0.10 + gen_range(0.0f32, 1.0).powf(2.4) * 0.92;
        let seed = gen_range(0.0f32, 1.0);
        let speed = gen_range(0.0f32, 1.0);
        let temp = gen_range(0.0f32, 1.0);

        let col = [
            (seed * 255.0) as u8,
            (bright * 255.0).min(255.0) as u8,
            (speed * 255.0) as u8,
            (temp * 255.0) as u8,
        ];
        let c = dir * 60.0;
        let base = g.vertices.len() as u16;

        for (cx, cy) in corners {
            let p = c + t * (cx * size) + b * (cy * size);
            let uv = vec2((cx + 1.0) * 0.5, (cy + 1.0) * 0.5);
            g.vertices.push(make_vertex(p, uv, dir, col));
        }
        g.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    g
}
