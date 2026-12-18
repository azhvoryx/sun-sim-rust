use macroquad::prelude::*;

pub struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    dist: f32,
    t_yaw: f32,
    t_pitch: f32,
    t_dist: f32,
    dragging: bool,
    last: Vec2,
}

impl OrbitCamera {
    pub fn new() -> Self {
        let (y, p, d) = (0.65f32, 0.16f32, 4.0f32);
        Self {
            yaw: y,
            pitch: p,
            dist: d,
            t_yaw: y,
            t_pitch: p,
            t_dist: d,
            dragging: false,
            last: vec2(0.0, 0.0),
        }
    }

    pub fn reset(&mut self) {
        self.t_yaw = 0.65;
        self.t_pitch = 0.16;
        self.t_dist = 4.0;
    }

    pub fn update(&mut self, dt: f32, auto_orbit: bool) {
        let m = mouse_position();
        let m = vec2(m.0, m.1);

        if is_mouse_button_pressed(MouseButton::Left) {
            self.dragging = true;
            self.last = m;
        }
        if !is_mouse_button_down(MouseButton::Left) {
            self.dragging = false;
        }
        if self.dragging {
            let d = m - self.last;
            self.t_yaw -= d.x * 0.0052;
            self.t_pitch = (self.t_pitch + d.y * 0.0052).clamp(-1.25, 1.25);
            self.last = m;
        }

        let wheel = mouse_wheel().1;
        if wheel.abs() > 0.001 {
            self.t_dist = (self.t_dist - wheel * 0.28).clamp(2.1, 11.0);
        }
        if auto_orbit && !self.dragging {
            self.t_yaw += dt * 0.02;
        }

        // Frame-rate independent damping.
        let k = 1.0 - (-dt * 9.0).exp();
        self.yaw += (self.t_yaw - self.yaw) * k;
        self.pitch += (self.t_pitch - self.pitch) * k;
        self.dist += (self.t_dist - self.dist) * k;
    }

    pub fn eye(&self) -> Vec3 {
        vec3(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        ) * self.dist
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye(), vec3(0.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0))
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh_gl(45.0f32.to_radians(), aspect.max(0.1), 0.1, 200.0) * self.view()
    }

    pub fn axes(&self) -> (Vec3, Vec3) {
        let v = self.view();
        (
            vec3(v.x_axis.x, v.y_axis.x, v.z_axis.x),
            vec3(v.x_axis.y, v.y_axis.y, v.z_axis.y),
        )
    }
}
