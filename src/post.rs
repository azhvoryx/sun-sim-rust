//! Render-target management + multi-pass bloom.
//!
//! Pass graph (all full-screen NDC quads, orientation-consistent end to end):
//!   scene(full, depth) -> bright(half A) -> H/V blur x2 (half, tight glow)
//!                      -> H/V blur x2 (quarter, wide glow)
//!   composite: scene + tight + wide -> exposure -> ACES filmic -> dither -> screen
//!
//! macroquad 0.4.16: Texture2D / RenderTarget are refcounted, Clone-not-Copy
//! handles with Drop-based GPU cleanup. There is no delete() / delete_render_target();
//! dropping the pipeline releases its targets, and materials keep a texture alive
//! only until the next set_texture() replaces the clone.

use crate::shaders::Materials;
use crate::sphere::{empty_mesh, make_vertex};
use macroquad::models::{draw_mesh, Mesh};
use macroquad::prelude::*;

pub struct PostPipeline {
    pub scene: RenderTarget,
    half_a: RenderTarget,
    half_b: RenderTarget,
    quarter_a: RenderTarget,
    quarter_b: RenderTarget,
    pub cam_scene: Camera2D,
    cam_half_a: Camera2D,
    cam_half_b: Camera2D,
    cam_quarter_a: Camera2D,
    cam_quarter_b: Camera2D,
    cam_screen: Camera2D,
    quad: Mesh,
    pub w: u32,
    pub h: u32,
    half_w: u32,
    half_h: u32,
    quarter_w: u32,
    quarter_h: u32,
}

fn rt(w: u32, h: u32) -> RenderTarget {
    let r = render_target(w.max(2), h.max(2));
    r.texture.set_filter(FilterMode::Linear);
    r
}

fn cam(r: &RenderTarget) -> Camera2D {
    Camera2D {
        zoom: vec2(1.0, 1.0),
        render_target: Some(r.clone()),
        ..Default::default()
    }
}

fn fullscreen_quad() -> Mesh {
    let mut g = empty_mesh();
    for (x, y, u, v) in [
        (-1.0f32, -1.0f32, 0.0f32, 0.0f32),
        (1.0, -1.0, 1.0, 0.0),
        (1.0, 1.0, 1.0, 1.0),
        (-1.0, 1.0, 0.0, 1.0),
    ] {
        g.vertices.push(make_vertex(
            vec3(x, y, 0.0),
            vec2(u, v),
            vec3(0.0, 0.0, 1.0),
            [255, 255, 255, 255],
        ));
    }
    g.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    g
}

impl PostPipeline {
    pub fn new(w: u32, h: u32) -> Self {
        let w = w.max(2);
        let h = h.max(2);
        let (hw, hh) = ((w / 2).max(2), (h / 2).max(2));
        let (qw, qh) = ((w / 4).max(2), (h / 4).max(2));

        let scene = rt(w, h);
        let half_a = rt(hw, hh);
        let half_b = rt(hw, hh);
        let quarter_a = rt(qw, qh);
        let quarter_b = rt(qw, qh);

        let cam_scene = cam(&scene);
        let cam_half_a = cam(&half_a);
        let cam_half_b = cam(&half_b);
        let cam_quarter_a = cam(&quarter_a);
        let cam_quarter_b = cam(&quarter_b);
        let cam_screen = Camera2D {
            zoom: vec2(1.0, 1.0),
            ..Default::default()
        };

        let s = Self {
            scene,
            half_a,
            half_b,
            quarter_a,
            quarter_b,
            cam_scene,
            cam_half_a,
            cam_half_b,
            cam_quarter_a,
            cam_quarter_b,
            cam_screen,
            quad: fullscreen_quad(),
            w,
            h,
            half_w: hw,
            half_h: hh,
            quarter_w: qw,
            quarter_h: qh,
        };

        // Deterministic initial contents (bloom-off composites sample zeros).
        for c in [
            &s.cam_scene,
            &s.cam_half_a,
            &s.cam_half_b,
            &s.cam_quarter_a,
            &s.cam_quarter_b,
        ] {
            set_camera(c);
            clear_background(BLACK);
        }
        s
    }

    // No dispose(): dropping a PostPipeline drops its RenderTargets, and the
    // refcounted textures are freed once the materials' clones are replaced.

    fn draw_quad(&self) {
        draw_mesh(&self.quad);
    }

    fn blur(&self, m: &mut Materials, src: &RenderTarget, dst: &Camera2D, dx: f32, dy: f32) {
        set_camera(dst);
        clear_background(BLACK);
        gl_use_material(&m.blur);
        m.blur.set_texture("u_tex", src.texture.clone());
        m.blur.set_uniform("u_dir", (dx, dy));
        self.draw_quad();
    }

    pub fn bloom(&self, m: &mut Materials, threshold: f32) {
        // Bright-pass extraction at half resolution.
        set_camera(&self.cam_half_a);
        clear_background(BLACK);
        gl_use_material(&m.bright);
        m.bright.set_texture("u_scene", self.scene.texture.clone());
        m.bright.set_uniform("u_threshold", threshold);
        self.draw_quad();

        let hx = 1.0 / self.half_w as f32;
        let hy = 1.0 / self.half_h as f32;
        let qx = 1.0 / self.quarter_w as f32;
        let qy = 1.0 / self.quarter_h as f32;

        // Tight glow: two separable H/V iterations at half res.
        self.blur(m, &self.half_a, &self.cam_half_b, hx, 0.0);
        self.blur(m, &self.half_b, &self.cam_half_a, 0.0, hy);
        self.blur(m, &self.half_a, &self.cam_half_b, hx * 2.0, 0.0);
        self.blur(m, &self.half_b, &self.cam_half_a, 0.0, hy * 2.0);

        // Wide glow: two separable H/V iterations at quarter res.
        self.blur(m, &self.half_a, &self.cam_quarter_a, qx * 1.5, 0.0);
        self.blur(m, &self.quarter_a, &self.cam_quarter_b, 0.0, qy * 1.5);
        self.blur(m, &self.quarter_b, &self.cam_quarter_a, qx * 3.0, 0.0);
        self.blur(m, &self.quarter_a, &self.cam_quarter_b, 0.0, qy * 3.0);
    }

    pub fn composite(&self, m: &mut Materials, exposure: f32, a: f32, b: f32, time: f32) {
        set_camera(&self.cam_screen);
        clear_background(BLACK);
        gl_use_material(&m.composite);
        m.composite
            .set_texture("u_scene", self.scene.texture.clone());
        m.composite
            .set_texture("u_bloom_a", self.half_a.texture.clone());
        m.composite
            .set_texture("u_bloom_b", self.quarter_b.texture.clone());
        m.composite.set_uniform("u_exposure", exposure);
        m.composite.set_uniform("u_bloom_a_amt", a);
        m.composite.set_uniform("u_bloom_b_amt", b);
        m.composite.set_uniform("u_time", time);
        m.composite
            .set_uniform("u_res", (self.w as f32, self.h as f32));
        self.draw_quad();
        gl_use_default_material();
    }
}
