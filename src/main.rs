//! SOL — photorealistic procedural Sun. Rust + Macroquad + GLSL, zero assets.
//!
//! Frame pipeline:
//!   1. scene pass (depth-tested): stars -> opaque Sun -> additive flares,
//!      particles, corona shell, corona billboard
//!   2. multi-pass bloom (half + quarter resolution)
//!   3. filmic composite to the window
//!   4. screen-space HUD

mod camera;
mod corona;
mod flares;
mod post;
mod shaders;
mod sphere;
mod stars;

use camera::OrbitCamera;
use macroquad::models::{draw_mesh, Mesh};
use macroquad::prelude::*;
use post::PostPipeline;

fn window_conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::window::Conf {
            window_title: "SOL - Procedural Sun (Rust + Macroquad + GLSL)".to_owned(),
            window_width: 1600,
            window_height: 900,
            window_resizable: true,
            high_dpi: true,
            sample_count: 4,
            ..Default::default()
        },
        // Default is 10_000 verts / 5_000 indices per draw call, which silently
        // truncates the ~25k-vert / ~147k-index Sun mesh (and the star field).
        // Raise it so every mesh fits in a single draw call.
        draw_call_vertex_capacity: 65_536,
        draw_call_index_capacity: 200_000,
        ..Default::default()
    }
}

struct Params {
    paused: bool,
    hud: bool,
    auto_orbit: bool,
    bloom_on: bool,
    flares_on: bool,
    corona_on: bool,
    exposure: f32,
    bloom_scale: f32,
    plasma_speed: f32,
    spin: f32,
    activity: f32,
    detail: f32,
    star_boost: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            paused: false,
            hud: true,
            auto_orbit: true,
            bloom_on: true,
            flares_on: true,
            corona_on: true,
            exposure: 1.35,
            bloom_scale: 1.0,
            plasma_speed: 1.0,
            spin: 0.03,
            activity: 1.0,
            detail: 6.0,
            star_boost: 1.0,
        }
    }
}

struct Geos {
    sun: Mesh,
    stars: Mesh,
    flares: Mesh,
    particles: Mesh,
    shell: Mesh,
    billboard: Mesh,
}

fn physical_size() -> (u32, u32) {
    let s = screen_dpi_scale();
    (
        ((screen_width() * s) as u32).max(2),
        ((screen_height() * s) as u32).max(2),
    )
}

fn handle_keys(p: &mut Params, cam: &mut OrbitCamera) {
    if is_key_pressed(KeyCode::Space) {
        p.paused = !p.paused;
    }
    if is_key_pressed(KeyCode::B) {
        p.bloom_on = !p.bloom_on;
    }
    if is_key_pressed(KeyCode::F) {
        p.flares_on = !p.flares_on;
    }
    if is_key_pressed(KeyCode::C) {
        p.corona_on = !p.corona_on;
    }
    if is_key_pressed(KeyCode::H) {
        p.hud = !p.hud;
    }
    if is_key_pressed(KeyCode::A) {
        p.auto_orbit = !p.auto_orbit;
    }
    if is_key_pressed(KeyCode::R) {
        cam.reset();
    }
    if is_key_pressed(KeyCode::Key1) {
        p.detail = 3.0;
    }
    if is_key_pressed(KeyCode::Key2) {
        p.detail = 5.0;
    }
    if is_key_pressed(KeyCode::Key3) {
        p.detail = 6.0;
    }
    if is_key_pressed(KeyCode::Minus) {
        p.exposure = (p.exposure - 0.1).max(0.4);
    }
    if is_key_pressed(KeyCode::Equal) {
        p.exposure = (p.exposure + 0.1).min(2.6);
    }
    if is_key_pressed(KeyCode::LeftBracket) {
        p.bloom_scale = (p.bloom_scale - 0.1).max(0.0);
    }
    if is_key_pressed(KeyCode::RightBracket) {
        p.bloom_scale = (p.bloom_scale + 0.1).min(2.0);
    }
    if is_key_pressed(KeyCode::Left) {
        p.spin = (p.spin - 0.01).max(0.0);
    }
    if is_key_pressed(KeyCode::Right) {
        p.spin = (p.spin + 0.01).min(0.2);
    }
    if is_key_pressed(KeyCode::Up) {
        p.plasma_speed = (p.plasma_speed + 0.15).min(3.0);
    }
    if is_key_pressed(KeyCode::Down) {
        p.plasma_speed = (p.plasma_speed - 0.15).max(0.0);
    }
    if is_key_pressed(KeyCode::Comma) {
        p.activity = (p.activity - 0.1).max(0.3);
    }
    if is_key_pressed(KeyCode::Period) {
        p.activity = (p.activity + 0.1).min(1.8);
    }
}

fn render_scene(
    m: &mut shaders::Materials,
    post: &PostPipeline,
    g: &Geos,
    cam: &OrbitCamera,
    p: &Params,
    sim: f32,
    plasma: f32,
    angle: f32,
) {
    let vp = cam.view_proj(post.w as f32 / post.h as f32);
    let eye = cam.eye();
    let (right, up) = cam.axes();
    let model = Mat4::from_rotation_y(angle);
    let eye3 = (eye.x, eye.y, eye.z);
    let right3 = (right.x, right.y, right.z);
    let up3 = (up.x, up.y, up.z);
    // Natural, subtle irradiance fluctuation.
    let intensity = 1.25 * (1.0 + 0.035 * (plasma * 0.9).sin() + 0.02 * (plasma * 2.7 + 1.3).sin());

    set_camera(&post.cam_scene);
    clear_background(BLACK);

    // 1) Distant stars (far shell, additive, no depth write).
    gl_use_material(&m.stars);
    m.stars.set_uniform("u_view_proj", vp);
    m.stars.set_uniform("u_time", sim);
    m.stars.set_uniform("u_star_boost", p.star_boost);
    draw_mesh(&g.stars);

    // 2) Opaque emissive Sun (writes depth; occludes everything behind it).
    gl_use_material(&m.sun);
    m.sun.set_uniform("u_view_proj", vp);
    m.sun.set_uniform("u_model", model);
    m.sun.set_uniform("u_eye", eye3);
    m.sun.set_uniform("u_time", plasma);
    m.sun.set_uniform("u_activity", p.activity);
    m.sun.set_uniform("u_detail", p.detail);
    m.sun.set_uniform("u_intensity", intensity);
    draw_mesh(&g.sun);

    // 3) Prominences + plasma particles (additive, depth-tested against Sun).
    if p.flares_on {
        gl_use_material(&m.flares);
        m.flares.set_uniform("u_view_proj", vp);
        m.flares.set_uniform("u_model", model);
        m.flares.set_uniform("u_eye", eye3);
        m.flares.set_uniform("u_time", plasma);
        m.flares.set_uniform("u_flare_intensity", 1.0);
        draw_mesh(&g.flares);

        gl_use_material(&m.particles);
        m.particles.set_uniform("u_view_proj", vp);
        m.particles.set_uniform("u_model", model);
        m.particles.set_uniform("u_right", right3);
        m.particles.set_uniform("u_up", up3);
        m.particles.set_uniform("u_time", plasma);
        m.particles.set_uniform("u_flare_intensity", 1.0);
        draw_mesh(&g.particles);
    }

    // 4) Corona: tight rim shell + extended ray billboard.
    if p.corona_on {
        gl_use_material(&m.corona_shell);
        m.corona_shell.set_uniform("u_view_proj", vp);
        m.corona_shell.set_uniform("u_model", model);
        m.corona_shell.set_uniform("u_eye", eye3);
        m.corona_shell.set_uniform("u_time", plasma);
        m.corona_shell.set_uniform("u_corona", 1.0);
        draw_mesh(&g.shell);

        gl_use_material(&m.corona_billboard);
        m.corona_billboard.set_uniform("u_view_proj", vp);
        m.corona_billboard.set_uniform("u_right", right3);
        m.corona_billboard.set_uniform("u_up", up3);
        m.corona_billboard.set_uniform("u_time", plasma);
        m.corona_billboard.set_uniform("u_corona", 1.0);
        draw_mesh(&g.billboard);
    }

    gl_use_default_material();
}

fn quality_label(detail: f32) -> &'static str {
    if detail < 4.0 {
        "LOW"
    } else if detail < 6.0 {
        "MEDIUM"
    } else {
        "HIGH"
    }
}

fn draw_hud(p: &Params) {
    let amber = Color::new(1.0, 0.72, 0.28, 1.0);
    let white = Color::new(0.92, 0.92, 0.95, 1.0);
    let dim = Color::new(0.62, 0.60, 0.58, 1.0);

    if p.hud {
        draw_rectangle(
            14.0,
            14.0,
            348.0,
            258.0,
            Color::new(0.02, 0.015, 0.01, 0.62),
        );
        draw_rectangle_lines(
            14.0,
            14.0,
            348.0,
            258.0,
            1.5,
            Color::new(1.0, 0.55, 0.15, 0.55),
        );
        draw_text("SOL / PROCEDURAL SUN", 26.0, 40.0, 21.0, amber);
        draw_text(
            &format!(
                "{} FPS | {}x{} | quality {}",
                get_fps(),
                screen_width() as i32,
                screen_height() as i32,
                quality_label(p.detail)
            ),
            26.0,
            62.0,
            15.0,
            dim,
        );
        let lines = [
            "drag orbit | wheel zoom",
            "SPACE pause | A auto-orbit | R reset view",
            "1/2/3 quality | B bloom",
            "F flares | C corona | H panel",
            "-/= exposure | [/] bloom strength",
            "LEFT/RIGHT spin | UP/DOWN plasma flow",
            ",/. turbulence",
            "ESC quit",
        ];
        for (i, l) in lines.iter().enumerate() {
            draw_text(l, 26.0, 86.0 + i as f32 * 19.0, 15.0, white);
        }
        draw_text(
            &format!(
                "exposure {:.1} | bloom {:.1} | plasma {:.2}x | turb {:.1}",
                p.exposure, p.bloom_scale, p.plasma_speed, p.activity
            ),
            26.0,
            252.0,
            14.0,
            amber,
        );
    }

    let mut chips: Vec<&str> = Vec::new();
    if p.paused {
        chips.push("PLASMA PAUSED");
    }
    if !p.bloom_on {
        chips.push("BLOOM OFF");
    }
    if !p.flares_on {
        chips.push("FLARES OFF");
    }
    if !p.corona_on {
        chips.push("CORONA OFF");
    }
    for (i, c) in chips.iter().enumerate() {
        draw_text(
            c,
            screen_width() - 190.0,
            34.0 + i as f32 * 24.0,
            18.0,
            Color::new(1.0, 0.45, 0.2, 0.95),
        );
    }

    draw_text(
        "100% procedural | no external assets | GPU shaders",
        16.0,
        screen_height() - 16.0,
        15.0,
        Color::new(0.55, 0.50, 0.45, 0.8),
    );
}

#[macroquad::main(window_conf)]
async fn main() {
    // Deterministic procedural generation.
    macroquad::rand::srand(0x501A_2026);

    // All geometry is generated exactly once here, never rebuilt per frame.
    let sun_geo = sphere::uv_sphere(1.0, 192, 128); // ~25k verts, smooth silhouette
    let star_geo = stars::build_stars(2400);
    let flare_set = flares::build_flares();
    let geos = Geos {
        sun: sun_geo,
        stars: star_geo,
        flares: flare_set.tubes,
        particles: flare_set.particles,
        shell: corona::shell(),
        billboard: corona::billboard(),
    };

    let mut mats = shaders::build();
    let mut cam = OrbitCamera::new();
    let mut params = Params::default();

    let (pw, ph) = physical_size();
    let mut post = PostPipeline::new(pw, ph);
    let mut last_resize = get_time();

    let mut sim: f32 = 0.0; // wall-clock scene time (twinkle, dither)
    let mut plasma: f32 = 0.0; // speed-integrated plasma time (no phase jumps)
    let mut angle: f32 = 0.0; // integrated rotation

    loop {
        let dt = get_frame_time().min(0.05);

        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        handle_keys(&mut params, &mut cam);
        cam.update(dt, params.auto_orbit);

        if !params.paused {
            sim += dt;
            plasma += dt * params.plasma_speed;
            angle += dt * params.spin;
        }

        // Debounced resize: rebuild targets at most every 0.25 s while dragging.
        // Assigning drops the old PostPipeline; its refcounted render targets
        // are released automatically (materials' clones are replaced next frame).
        let (nw, nh) = physical_size();
        if (nw, nh) != (post.w, post.h) && get_time() - last_resize > 0.25 {
            post = PostPipeline::new(nw, nh);
            last_resize = get_time();
        }

        render_scene(&mut mats, &post, &geos, &cam, &params, sim, plasma, angle);

        if params.bloom_on {
            post.bloom(&mut mats, 0.40);
            post.composite(
                &mut mats,
                params.exposure,
                0.90 * params.bloom_scale,
                0.75 * params.bloom_scale,
                sim,
            );
        } else {
            post.composite(&mut mats, params.exposure, 0.0, 0.0, sim);
        }

        set_default_camera();
        draw_hud(&params);

        next_frame().await;
    }
}
