//! Shared geometry helpers + high-resolution UV sphere.
//! Generated exactly once at startup; drawn by reference (no per-frame copies).

use macroquad::models::Mesh;
use macroquad::prelude::*;

pub const TAU: f32 = 6.283_185_307_18;
pub const PI: f32 = 3.141_592_653_59;

pub fn empty_mesh() -> Mesh {
    Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: None,
    }
}

pub fn make_vertex(position: Vec3, uv: Vec2, normal: Vec3, color: [u8; 4]) -> Vertex {
    Vertex {
        position,
        uv,
        color,
        normal: vec4(normal.x, normal.y, normal.z, 0.0),
    }
}

/// Smooth UV sphere with outward normals and CCW-from-outside winding
/// (front faces survive CullFace::Back under a standard RH GL projection).
pub fn uv_sphere(radius: f32, slices: usize, stacks: usize) -> Mesh {
    let mut vertices = Vec::with_capacity((slices + 1) * (stacks + 1));
    let mut indices = Vec::with_capacity(slices * stacks * 6);

    for i in 0..=stacks {
        let theta = PI * (i as f32 / stacks as f32);
        for j in 0..=slices {
            let phi = TAU * (j as f32 / slices as f32);
            let n = vec3(
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            );
            vertices.push(make_vertex(
                n * radius,
                vec2(j as f32 / slices as f32, i as f32 / stacks as f32),
                n,
                [255, 255, 255, 255],
            ));
        }
    }

    let row = (slices + 1) as u16;
    for i in 0..stacks {
        for j in 0..slices {
            let a = (i * (slices + 1) + j) as u16; // (i,   j)
            let b = a + 1; // (i,   j+1)
            let c = a + row + 1; // (i+1, j+1)
            let d = a + row; // (i+1, j)
                             // Verified: cross(b-a, c-a) points outward => CCW seen from outside.
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    Mesh {
        vertices,
        indices,
        texture: None,
    }
}
