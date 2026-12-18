//! All GLSL sources (GLSL ES 100 — the dialect miniquad/macroquad's OpenGL
//! backend accepts on desktop Linux) and every material + pipeline definition.
//!
//! Verified against macroquad 0.4.16:
//!  - ShaderSource / UniformDesc / UniformType are miniquad types re-exported
//!    through macroquad::miniquad.
//!  - The vertex attribute `color0` uses VertexFormat::Byte4 (NOT normalized),
//!    so it arrives in the shader as 0..255. Every read of color0 below is
//!    divided by 255.0.

use macroquad::material::{load_material, Material, MaterialParams};
use macroquad::miniquad::{
    BlendFactor, BlendState, Comparison, CullFace, Equation, PipelineParams, ShaderSource,
    UniformDesc, UniformType,
};

pub struct Materials {
    pub sun: Material,
    pub stars: Material,
    pub flares: Material,
    pub particles: Material,
    pub corona_shell: Material,
    pub corona_billboard: Material,
    pub bright: Material,
    pub blur: Material,
    pub composite: Material,
}

// ---------------------------------------------------------------------------
// Shared procedural noise library (3D value noise, rotated-octave FBM, Worley)
// ---------------------------------------------------------------------------

const NOISE: &str = r#"
float hash13(vec3 p){
    p = fract(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}
vec3 hash33(vec3 p){
    p = fract(p * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}
float vnoise(vec3 p){
    vec3 i = floor(p);
    vec3 f = fract(p);
    vec3 u = f * f * (3.0 - 2.0 * f);
    float n000 = hash13(i);
    float n100 = hash13(i + vec3(1.0, 0.0, 0.0));
    float n010 = hash13(i + vec3(0.0, 1.0, 0.0));
    float n110 = hash13(i + vec3(1.0, 1.0, 0.0));
    float n001 = hash13(i + vec3(0.0, 0.0, 1.0));
    float n101 = hash13(i + vec3(1.0, 0.0, 1.0));
    float n011 = hash13(i + vec3(0.0, 1.0, 1.0));
    float n111 = hash13(i + vec3(1.0, 1.0, 1.0));
    return mix(
        mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
        mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y),
        u.z);
}
const mat3 OCT_M = mat3(
     0.00,  0.80,  0.60,
    -0.80,  0.36, -0.48,
    -0.60, -0.48,  0.64);
float fbm(vec3 p, int oct){
    float s = 0.0;
    float a = 0.5;
    for(int i = 0; i < 6; i++){
        if(i >= oct) break;
        s += a * vnoise(p);
        p = OCT_M * p * 2.02 + vec3(11.5, 7.3, 5.1);
        a *= 0.5;
    }
    return s;
}
float fbm3(vec3 p){ return fbm(p, 3); }
float worley(vec3 p){
    vec3 i = floor(p);
    vec3 f = fract(p);
    float d = 1.0;
    for(int x = -1; x <= 0; x++){
        for(int y = -1; y <= 0; y++){
            for(int z = -1; z <= 0; z++){
                vec3 g = vec3(float(x), float(y), float(z));
                vec3 o = hash33(i + g) * 0.85;
                vec3 r = g + o - f;
                d = min(d, dot(r, r));
            }
        }
    }
    return sqrt(d);
}
"#;

fn inject(src: &str) -> String {
    src.replace("//[[NOISE]]", NOISE)
}

// ---------------------------------------------------------------------------
// Sun surface
// ---------------------------------------------------------------------------

const SUN_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec4 normal;
uniform mat4 u_view_proj;
uniform mat4 u_model;
varying vec3 v_pos;
varying vec3 v_world;
varying vec3 v_normal;
void main(){
    v_pos = position;
    vec4 w = u_model * vec4(position, 1.0);
    v_world = w.xyz;
    v_normal = mat3(u_model) * normal.xyz;
    gl_Position = u_view_proj * w;
}
"#;

const SUN_FRAG: &str = r#"#version 100
precision highp float;
varying vec3 v_pos;
varying vec3 v_world;
varying vec3 v_normal;
uniform vec3 u_eye;
uniform float u_time;
uniform float u_activity;
uniform float u_detail;
uniform float u_intensity;
//[[NOISE]]
vec3 ramp(float h){
    h = clamp(h, 0.0, 1.2);
    vec3 c1 = vec3(0.35, 0.02, 0.00);
    vec3 c2 = vec3(0.95, 0.22, 0.01);
    vec3 c3 = vec3(1.00, 0.55, 0.06);
    vec3 c4 = vec3(1.00, 0.85, 0.35);
    vec3 c5 = vec3(1.00, 0.98, 0.88);
    vec3 c = mix(c1, c2, smoothstep(0.00, 0.30, h));
    c = mix(c, c3, smoothstep(0.30, 0.55, h));
    c = mix(c, c4, smoothstep(0.55, 0.80, h));
    c = mix(c, c5, smoothstep(0.80, 1.05, h));
    return c;
}
void main(){
    vec3 N = normalize(v_normal);
    vec3 V = normalize(u_eye - v_world);
    float mu = clamp(dot(N, V), 0.0, 1.0);
    vec3 p = normalize(v_pos);
    float t = u_time * 0.05;
    int oct = int(u_detail);

    // Turbulent domain warp — kills any repetitive/geometric look.
    vec3 q = p * 3.0;
    vec3 warp = vec3(
        fbm3(q + vec3(0.0, t * 0.7, 0.0)),
        fbm3(q + vec3(5.2, 1.3, t * 0.5)),
        fbm3(q + vec3(1.7, 9.2, 2.8)));
    q += (warp - 0.5) * (1.7 * u_activity);

    // Large convection temperature field.
    float temp = fbm(q * 1.35 + vec3(0.0, 0.0, t * 0.6), oct);

    // Granulation: warped cellular (Worley) pattern, bright cells / dark lanes.
    float gr = worley(p * 34.0 + warp * 3.5 + vec3(t * 1.6, 0.0, t));
    float gran = 1.0 - smoothstep(0.05, 0.60, gr);
    float fine = 0.5;
    if(u_detail > 4.0){
        fine = vnoise(p * 95.0 + vec3(t * 3.0, t * 2.0, 0.0));
    }

    // Sunspots: umbra + penumbra + bright faculae rings, slowly evolving.
    float sp = fbm(p * 2.1 + vec3(11.7, 3.1, 7.9) + vec3(t * 0.12, 0.0, 0.0), oct);
    float umbra = smoothstep(0.64, 0.73, sp);
    float pen   = smoothstep(0.56, 0.64, sp);
    float fac   = smoothstep(0.48, 0.56, sp) * (1.0 - pen);

    float heat = 0.44 + 0.52 * temp + 0.30 * (gran - 0.5) + 0.12 * (fine - 0.5);
    heat += fac * 0.22 * u_activity;
    heat *= 1.0 - 0.50 * pen - 0.48 * umbra;

    // Physically inspired limb darkening: I(mu) = 1 - u(1 - mu).
    heat *= 1.0 - 0.62 * (1.0 - mu);

    vec3 col = ramp(heat);
    // Thin chromospheric flash at the extreme limb.
    col += vec3(1.0, 0.22, 0.04) * pow(1.0 - mu, 6.0) * 0.4;
    col *= u_intensity;

    // 0.8 headroom keeps highlights inside the RGBA8 scene target;
    // the composite pass restores HDR-style punch via exposure + filmic curve.
    gl_FragColor = vec4(col * 0.8, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Stars
// ---------------------------------------------------------------------------

const STAR_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 u_view_proj;
varying vec2 v_uv;
varying vec4 v_data;
void main(){
    v_uv = texcoord;
    v_data = color0 / 255.0;
    gl_Position = u_view_proj * vec4(position, 1.0);
}
"#;

const STAR_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
varying vec4 v_data;
uniform float u_time;
uniform float u_star_boost;
void main(){
    vec2 c = v_uv * 2.0 - 1.0;
    float d = length(c);
    float core = exp(-d * d * 7.0);
    float tw = 1.0 - 0.16 * (0.5 + 0.5 * sin(u_time * (0.6 + v_data.z * 2.4) + v_data.x * 61.0));
    vec3 tint = mix(vec3(0.72, 0.80, 1.0), vec3(1.0, 0.86, 0.66), v_data.w);
    float spike = 0.0;
    if(v_data.y > 0.92){
        spike = pow(max(0.0, 1.0 - abs(c.x * c.y) * 22.0), 8.0) * exp(-d * 2.4) * 0.5;
    }
    vec3 col = tint * (core + spike) * v_data.y * tw * u_star_boost;
    gl_FragColor = vec4(col, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Prominence tubes
// ---------------------------------------------------------------------------

const FLARE_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 u_view_proj;
uniform mat4 u_model;
uniform float u_time;
varying vec2 v_uv;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_data;
//[[NOISE]]
void main(){
    float seed = color0.r / 255.0;
    float t = texcoord.y;
    float ends = sin(3.14159265 * t);
    vec3 p = position;
    // Slowly changing irregular shapes; endpoints stay anchored (ends factor).
    float n = vnoise(vec3(t * 6.0 + seed * 37.0, u_time * 0.12, seed * 11.0));
    p += normal.xyz * (n - 0.5) * 0.09 * ends;
    p *= 1.0 + 0.035 * sin(u_time * 0.25 + seed * 23.0) * ends;
    vec4 w = u_model * vec4(p, 1.0);
    v_world = w.xyz;
    v_normal = mat3(u_model) * normal.xyz;
    v_uv = texcoord;
    v_data = vec4(seed, color0.g / 255.0, color0.b / 255.0, ends);
    gl_Position = u_view_proj * w;
}
"#;

const FLARE_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_data;
uniform vec3 u_eye;
uniform float u_time;
uniform float u_flare_intensity;
//[[NOISE]]
void main(){
    vec3 N = normalize(v_normal);
    vec3 V = normalize(u_eye - v_world);
    float facing = abs(dot(N, V));
    float core = pow(facing, 1.6);
    float seed = v_data.x;
    float t = v_uv.y;
    float ang = v_uv.x * 6.2831853;
    vec3 cyl = vec3(cos(ang), sin(ang), 0.0);
    // Plasma streaming along the loop (seamless around the tube).
    float flow = fbm(cyl * 1.3 + vec3(0.0, 0.0, t * 9.0 - u_time * 0.55) + vec3(seed * 19.0), 4);
    float flicker = 0.85 + 0.15 * sin(u_time * (2.0 + seed * 3.0) + seed * 40.0);
    float ends = pow(max(v_data.w, 0.0), 0.6);
    float I = (0.35 + 0.9 * flow) * core * ends * flicker * v_data.y * u_flare_intensity;
    vec3 edge = vec3(1.0, 0.30, 0.03);
    vec3 mid  = vec3(1.0, 0.62, 0.12);
    vec3 hot  = vec3(1.0, 0.95, 0.80);
    vec3 col = mix(edge, mid, core);
    col = mix(col, hot, pow(core, 3.0) * (0.4 + 0.6 * flow));
    gl_FragColor = vec4(col * I * 1.5 * 0.8, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// GPU-animated plasma particles
// ---------------------------------------------------------------------------

const PARTICLE_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 u_view_proj;
uniform mat4 u_model;
uniform vec3 u_right;
uniform vec3 u_up;
uniform float u_time;
varying vec2 v_uv;
varying vec4 v_data;
void main(){
    float seed = color0.r / 255.0;
    float size = mix(0.014, 0.05, color0.g / 255.0);
    float speed = mix(0.015, 0.06, fract(seed * 7.31));
    float t = fract(color0.b / 255.0 + u_time * speed);
    vec3 A = position;
    vec3 B = normal.xyz;
    float h = normal.w;
    float ember = step(length(B - A), 0.001);
    vec3 dir = normalize(mix(A, B, t));
    float radius = mix(1.0 + h * sin(3.14159265 * t), 1.0 + h * t, ember);
    vec3 p = dir * radius;
    p += vec3(sin(seed * 91.0 + u_time * 0.8),
              cos(seed * 57.0 + u_time * 0.7),
              sin(seed * 73.0 + u_time * 0.9)) * 0.006;
    vec3 wp = (u_model * vec4(p, 1.0)).xyz;
    float life = sin(3.14159265 * t);
    vec2 corner = (texcoord * 2.0 - 1.0) * size * (0.55 + 0.45 * life);
    wp += u_right * corner.x + u_up * corner.y;
    v_uv = texcoord;
    v_data = vec4(seed, life, color0.a / 255.0, ember);
    gl_Position = u_view_proj * vec4(wp, 1.0);
}
"#;

const PARTICLE_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
varying vec4 v_data;
uniform float u_flare_intensity;
void main(){
    vec2 c = v_uv * 2.0 - 1.0;
    float d = length(c);
    float a = 1.0 - smoothstep(0.1, 1.0, d);
    float core = pow(a, 3.0);
    vec3 col = mix(vec3(1.0, 0.42, 0.06), vec3(1.0, 0.92, 0.75), core);
    float I = a * v_data.y * v_data.z * u_flare_intensity;
    gl_FragColor = vec4(col * I * 0.9, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Corona: rim shell + extended ray billboard
// ---------------------------------------------------------------------------

const SHELL_FRAG: &str = r#"#version 100
precision highp float;
varying vec3 v_pos;
varying vec3 v_world;
varying vec3 v_normal;
uniform vec3 u_eye;
uniform float u_time;
uniform float u_corona;
//[[NOISE]]
void main(){
    vec3 N = normalize(v_normal);
    vec3 V = normalize(u_eye - v_world);
    float fres = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 3.0);
    vec3 p = normalize(v_pos);
    float a = atan(p.z, p.x);
    vec3 cyl = vec3(cos(a), sin(a), p.y * 1.6);
    float n = fbm(cyl * 3.2 + vec3(0.0, u_time * 0.05, u_time * 0.03), 4);
    float I = fres * (0.30 + 1.0 * n) * u_corona;
    vec3 col = mix(vec3(1.0, 0.45, 0.10), vec3(1.0, 0.88, 0.60), fres);
    gl_FragColor = vec4(col * I * 0.8, 1.0);
}
"#;

const BILLBOARD_VERT: &str = r#"#version 100
attribute vec3 position;
uniform mat4 u_view_proj;
uniform vec3 u_right;
uniform vec3 u_up;
varying vec2 v_plane;
void main(){
    v_plane = position.xy;
    vec3 w = u_right * position.x + u_up * position.y;
    gl_Position = u_view_proj * vec4(w, 1.0);
}
"#;

const BILLBOARD_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_plane;
uniform float u_time;
uniform float u_corona;
//[[NOISE]]
void main(){
    float r = length(v_plane);
    float a = atan(v_plane.y, v_plane.x);
    vec3 cyl = vec3(cos(a), sin(a), 0.0);
    float t = u_time * 0.035;
    float streaks = fbm(cyl * 2.7 + vec3(0.0, 0.0, r * 1.7 - t * 2.2), 5);
    streaks = pow(streaks, 3.0) * 2.4;
    float fine = fbm3(cyl * 7.5 + vec3(0.0, 0.0, r * 4.5 - t * 5.0));
    float rays = streaks * (0.55 + 0.9 * fine);
    float fall = 1.0 / (0.25 + r * r * 1.5);
    float inner = exp(-max(r - 1.0, 0.0) * 2.8) * 1.05;
    float glow = exp(-max(r - 1.0, 0.0) * 0.85) * 0.14;
    float mask = smoothstep(0.90, 1.10, r) * (1.0 - smoothstep(2.3, 4.3, r));
    float flick = 0.93 + 0.07 * sin(u_time * 0.6 + a * 3.0);
    float I = (inner + rays * fall * 1.5 + glow) * mask * flick * u_corona;
    vec3 col = mix(vec3(1.0, 0.42, 0.08), vec3(1.0, 0.86, 0.55), clamp(inner, 0.0, 1.0));
    col = mix(col, vec3(0.85, 0.22, 0.04), smoothstep(1.7, 3.6, r));
    gl_FragColor = vec4(col * I * 0.8, 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Post-processing: bright pass, separable gaussian blur, filmic composite
// ---------------------------------------------------------------------------

const POST_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying vec2 v_uv;
void main(){
    v_uv = texcoord;
    gl_Position = vec4(position.xy, 0.0, 1.0);
}
"#;

const BRIGHT_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
uniform sampler2D u_scene;
uniform float u_threshold;
void main(){
    vec3 c = texture2D(u_scene, v_uv).rgb;
    float l = max(c.r, max(c.g, c.b));
    float w = smoothstep(u_threshold, u_threshold + 0.35, l);
    gl_FragColor = vec4(c * w, 1.0);
}
"#;

const BLUR_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_dir;
void main(){
    vec3 s = texture2D(u_tex, v_uv).rgb * 0.2270270270;
    s += texture2D(u_tex, v_uv + u_dir * 1.3846153846).rgb * 0.3162162162;
    s += texture2D(u_tex, v_uv - u_dir * 1.3846153846).rgb * 0.3162162162;
    s += texture2D(u_tex, v_uv + u_dir * 3.2307692308).rgb * 0.0702702703;
    s += texture2D(u_tex, v_uv - u_dir * 3.2307692308).rgb * 0.0702702703;
    gl_FragColor = vec4(s, 1.0);
}
"#;

const COMPOSITE_FRAG: &str = r#"#version 100
precision highp float;
varying vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_bloom_a;
uniform sampler2D u_bloom_b;
uniform float u_exposure;
uniform float u_bloom_a_amt;
uniform float u_bloom_b_amt;
uniform float u_time;
uniform vec2 u_res;
vec3 aces(vec3 x){
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
float hash12(vec2 p){
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
void main(){
    vec3 scene = texture2D(u_scene, v_uv).rgb;
    vec3 bloom = texture2D(u_bloom_a, v_uv).rgb * u_bloom_a_amt
               + texture2D(u_bloom_b, v_uv).rgb * u_bloom_b_amt;
    vec3 col = scene + bloom;
    col = pow(max(col, 0.0), vec3(2.2));
    col = aces(col * u_exposure);
    col = pow(col, vec3(1.0 / 2.2));
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(vec3(luma), col, 1.05);
    // Temporal dither kills corona banding; gated by luma so black stays black.
    float dith = (hash12(v_uv * u_res + vec2(u_time * 61.0, u_time * 83.0)) - 0.5) / 255.0;
    col += dith * smoothstep(0.0, 0.03, luma);
    gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Pipelines & material construction
// ---------------------------------------------------------------------------

fn opaque_pipeline() -> PipelineParams {
    PipelineParams {
        cull_face: CullFace::Back,
        color_blend: None,
        alpha_blend: None,
        depth_test: Comparison::LessOrEqual,
        depth_write: true,
        ..Default::default()
    }
}

fn additive_pipeline(cull: CullFace) -> PipelineParams {
    PipelineParams {
        cull_face: cull,
        color_blend: Some(BlendState::new(
            Equation::Add,
            BlendFactor::One,
            BlendFactor::One,
        )),
        alpha_blend: Some(BlendState::new(
            Equation::Add,
            BlendFactor::One,
            BlendFactor::One,
        )),
        depth_test: Comparison::LessOrEqual,
        depth_write: false,
        ..Default::default()
    }
}

fn post_pipeline() -> PipelineParams {
    PipelineParams {
        cull_face: CullFace::Nothing,
        color_blend: None,
        alpha_blend: None,
        depth_test: Comparison::Always,
        depth_write: false,
        ..Default::default()
    }
}

fn u(name: &str, t: UniformType) -> UniformDesc {
    UniformDesc::new(name, t)
}

fn mat(
    name: &str,
    vertex: &str,
    fragment: &str,
    uniforms: Vec<UniformDesc>,
    textures: Vec<String>,
    pipeline: PipelineParams,
) -> Material {
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            pipeline_params: pipeline,
            uniforms,
            textures,
        },
    )
    .unwrap_or_else(|e| panic!("[{}] shader compile/link failed: {:?}", name, e))
}

pub fn build() -> Materials {
    let sun_frag = inject(SUN_FRAG);
    let flare_vert = inject(FLARE_VERT);
    let flare_frag = inject(FLARE_FRAG);
    let shell_frag = inject(SHELL_FRAG);
    let billboard_frag = inject(BILLBOARD_FRAG);

    let sun = mat(
        "sun",
        SUN_VERT,
        &sun_frag,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_model", UniformType::Mat4),
            u("u_eye", UniformType::Float3),
            u("u_time", UniformType::Float1),
            u("u_activity", UniformType::Float1),
            u("u_detail", UniformType::Float1),
            u("u_intensity", UniformType::Float1),
        ],
        vec![],
        opaque_pipeline(),
    );

    let stars = mat(
        "stars",
        STAR_VERT,
        STAR_FRAG,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_time", UniformType::Float1),
            u("u_star_boost", UniformType::Float1),
        ],
        vec![],
        additive_pipeline(CullFace::Nothing),
    );

    let flares = mat(
        "flares",
        &flare_vert,
        &flare_frag,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_model", UniformType::Mat4),
            u("u_eye", UniformType::Float3),
            u("u_time", UniformType::Float1),
            u("u_flare_intensity", UniformType::Float1),
        ],
        vec![],
        additive_pipeline(CullFace::Nothing),
    );

    let particles = mat(
        "particles",
        PARTICLE_VERT,
        PARTICLE_FRAG,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_model", UniformType::Mat4),
            u("u_right", UniformType::Float3),
            u("u_up", UniformType::Float3),
            u("u_time", UniformType::Float1),
            u("u_flare_intensity", UniformType::Float1),
        ],
        vec![],
        additive_pipeline(CullFace::Nothing),
    );

    let corona_shell = mat(
        "corona_shell",
        SUN_VERT,
        &shell_frag,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_model", UniformType::Mat4),
            u("u_eye", UniformType::Float3),
            u("u_time", UniformType::Float1),
            u("u_corona", UniformType::Float1),
        ],
        vec![],
        additive_pipeline(CullFace::Back),
    );

    let corona_billboard = mat(
        "corona_billboard",
        BILLBOARD_VERT,
        &billboard_frag,
        vec![
            u("u_view_proj", UniformType::Mat4),
            u("u_right", UniformType::Float3),
            u("u_up", UniformType::Float3),
            u("u_time", UniformType::Float1),
            u("u_corona", UniformType::Float1),
        ],
        vec![],
        additive_pipeline(CullFace::Nothing),
    );

    let bright = mat(
        "bright",
        POST_VERT,
        BRIGHT_FRAG,
        vec![u("u_threshold", UniformType::Float1)],
        vec!["u_scene".to_owned()],
        post_pipeline(),
    );

    let blur = mat(
        "blur",
        POST_VERT,
        BLUR_FRAG,
        vec![u("u_dir", UniformType::Float2)],
        vec!["u_tex".to_owned()],
        post_pipeline(),
    );

    let composite = mat(
        "composite",
        POST_VERT,
        COMPOSITE_FRAG,
        vec![
            u("u_exposure", UniformType::Float1),
            u("u_bloom_a_amt", UniformType::Float1),
            u("u_bloom_b_amt", UniformType::Float1),
            u("u_time", UniformType::Float1),
            u("u_res", UniformType::Float2),
        ],
        vec![
            "u_scene".to_owned(),
            "u_bloom_a".to_owned(),
            "u_bloom_b".to_owned(),
        ],
        post_pipeline(),
    );

    Materials {
        sun,
        stars,
        flares,
        particles,
        corona_shell,
        corona_billboard,
        bright,
        blur,
        composite,
    }
}
