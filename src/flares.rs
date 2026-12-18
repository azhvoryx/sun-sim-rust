//! True 3D prominences: plasma tubes that arc OUTSIDE the solar sphere,
//! plus particles that flow along the same arcs entirely on the GPU.
//!
//! Particle attribute packing (no per-frame CPU updates):
//!   position  = arc start direction A (unit)
//!   normal    = vec4(arc end direction B, arc height h)
//!   color0    = [seed, size, phase offset, intensity]
//!   texcoord  = billboard corner (0..1)
//! When A == B the particle becomes a radial "ember" escaping the corona.

use crate::sphere::{empty_mesh, make_vertex, PI, TAU};
use macroquad::models::Mesh;
use macroquad::prelude::*;
use macroquad::rand::gen_range;

pub struct FlareSet {
    pub tubes: Mesh,
    pub particles: Mesh,
}

fn rand_dir() -> Vec3 {
    // Bias toward active latitudes, like real sunspot belts.
    let z = gen_range(-0.85f32, 0.85);
    let a = gen_range(0.0f32, TAU);
    let r = (1.0 - z * z).sqrt();
    vec3(r * a.cos(), z, r * a.sin())
}

fn cpu_noise(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let h = |n: f32| {
        let s = (n * 127.1).sin() * 43758.5453;
        s - s.floor()
    };
    h(i) * (1.0 - u) + h(i + 1.0) * u
}

fn safe_axis(a: Vec3) -> Vec3 {
    let mut ax = a.cross(rand_dir());
    if ax.length() < 1e-3 {
        ax = a.cross(vec3(0.0, 1.0, 0.0));
        if ax.length() < 1e-3 {
            ax = a.cross(vec3(1.0, 0.0, 0.0));
        }
    }
    ax.normalize()
}

fn spawn_particle(g: &mut Mesh, a: Vec3, b: Vec3, h: f32, intensity: f32) {
    let col = [
        (gen_range(0.0f32, 1.0) * 255.0) as u8,
        (gen_range(0.0f32, 1.0) * 255.0) as u8,
        (gen_range(0.0f32, 1.0) * 255.0) as u8,
        (intensity * 255.0) as u8,
    ];
    let base = g.vertices.len() as u16;
    for (u, v) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        g.vertices.push(Vertex {
            position: a,
            uv: vec2(u, v),
            color: col,
            normal: vec4(b.x, b.y, b.z, h),
        });
    }
    g.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

pub fn build_flares() -> FlareSet {
    let mut tubes = empty_mesh();
    let mut particles = empty_mesh();
    // (A, B, height, intensity, is_jet)
    let mut arcs: Vec<(Vec3, Vec3, f32, f32, bool)> = Vec::new();

    for k in 0..12 {
        let jet = k >= 8; // 8 curved loops + 4 radial spike jets
        let a = rand_dir();
        let axis = safe_axis(a);
        let ang = gen_range(0.22f32, 0.62);
        // glam 0.27: Mat4 * Vec3 is not implemented; use transform_point3.
        let b = if jet {
            a
        } else {
            Mat4::from_axis_angle(axis, ang)
                .transform_point3(a)
                .normalize()
        };
        let h = if jet {
            gen_range(0.28f32, 0.62)
        } else {
            gen_range(0.16f32, 0.46)
        };
        let w0 = gen_range(0.016f32, 0.040);
        let intensity = gen_range(0.65f32, 1.0);
        let seed = gen_range(0.0f32, 1.0);
        let segs: usize = if jet { 30 } else { 46 };
        let sides: usize = 7;

        // Centerline: great-circle arc lifted off the surface (or radial jet).
        let mut centers = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let c = if jet {
                a * (1.0 + h * t)
            } else {
                a.lerp(b, t).normalize() * (1.0 + h * (PI * t).sin().powf(0.9))
            };
            centers.push(c);
        }

        // Fixed perpendicular frame for radial jets (tangent ∥ radial there).
        let refv = if a.y.abs() > 0.9 {
            vec3(1.0, 0.0, 0.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let jet_side = a.cross(refv).normalize();
        let jet_n1 = jet_side.cross(a).normalize();

        let base0 = tubes.vertices.len() as u16;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let c = centers[s];
            let (side, n1) = if jet {
                (jet_side, jet_n1)
            } else {
                let tan = (centers[(s + 1).min(segs)] - centers[s.max(1) - 1]).normalize();
                let n0 = c.normalize();
                let sd = tan.cross(n0).normalize();
                (sd, sd.cross(tan).normalize())
            };

            let shape = if jet {
                (1.0 - t).powf(1.25)
            } else {
                0.30 + 0.70 * (PI * t).sin()
            };
            let irr = 0.72 + 0.56 * cpu_noise(t * 6.0 + seed * 50.0);
            let w = (w0 * shape * irr).max(0.0015);

            for j in 0..=sides {
                let ang = TAU * j as f32 / sides as f32;
                let ring = side * ang.cos() + n1 * ang.sin();
                let p = c + ring * w;
                let col = [
                    (seed * 255.0) as u8,
                    (intensity * 255.0) as u8,
                    if jet { 255 } else { 0 },
                    255,
                ];
                tubes
                    .vertices
                    .push(make_vertex(p, vec2(j as f32 / sides as f32, t), ring, col));
            }
        }

        let row = (sides + 1) as u16;
        for s in 0..segs as u16 {
            for j in 0..sides as u16 {
                let a0 = base0 + s * row + j;
                let b0 = a0 + row;
                tubes
                    .indices
                    .extend_from_slice(&[a0, b0, b0 + 1, a0, b0 + 1, a0 + 1]);
            }
        }
        arcs.push((a, b, h, intensity, jet));
    }

    // Plasma particles flowing along each prominence arc.
    for (a, b, h, intensity, jet) in arcs {
        let n = if jet { 26 } else { 46 };
        for _ in 0..n {
            spawn_particle(&mut particles, a, b, h, intensity);
        }
    }
    // Ambient embers drifting radially outward through the corona.
    for _ in 0..240 {
        let d = rand_dir();
        spawn_particle(
            &mut particles,
            d,
            d,
            gen_range(0.25f32, 1.1),
            gen_range(0.15f32, 0.5),
        );
    }

    FlareSet { tubes, particles }
}
