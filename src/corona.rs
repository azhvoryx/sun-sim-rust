//! Corona = tight fresnel rim shell (hugs the limb, animated streamers)
//! + a large camera-facing billboard carrying the extended irregular rays.
//! The billboard plane passes through the Sun's center, so the depth buffer
//! naturally occludes everything inside the solar silhouette.

use crate::sphere::{empty_mesh, make_vertex, uv_sphere};
use macroquad::models::Mesh;
use macroquad::prelude::*;

pub fn shell() -> Mesh {
    uv_sphere(1.22, 96, 64)
}

pub fn billboard() -> Mesh {
    let s = 4.4f32;
    let corners = [(-s, -s), (s, -s), (s, s), (-s, s)];
    let uvs = [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut g = empty_mesh();
    for ((x, y), (u, v)) in corners.iter().zip(uvs.iter()) {
        g.vertices.push(make_vertex(
            vec3(*x, *y, 0.0),
            vec2(*u, *v),
            vec3(0.0, 0.0, 1.0),
            [255, 255, 255, 255],
        ));
    }
    g.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    g
}
