//! 3-Cascade Directional Shadow Map (CSM) controller with texel-snapping to eliminate swimming.

use glam::{Mat4, Vec3, Vec4};

pub const CSM_CASCADE_COUNT: usize = 3;
pub const CSM_SIZE: u32 = 1024;
/// Coverage half-extents (meters) for the 3 shadow cascades around the camera focus.
pub const CSM_RADII: [f32; CSM_CASCADE_COUNT] = [55.0, 260.0, 1400.0];
/// World-space distance splits for cascade selection in the fragment shader.
pub const CSM_SPLITS: [f32; CSM_CASCADE_COUNT] = [50.0, 235.0, 1300.0];

pub struct CsmMatrices {
    pub light_view_proj: [Mat4; CSM_CASCADE_COUNT],
}

impl CsmMatrices {
    /// Computes texel-snapped orthographic light view-projection matrices centered on `cam_pos`
    /// (in camera-relative coordinates, the camera is at `(0, 0, 0)`, so matrices operate in
    /// camera-relative `f32` space for rock-solid precision!).
    pub fn compute(sun_dir: Vec3, cam_pos: glam::DVec3) -> Self {
        let dir = sun_dir.normalize();
        // Keep shadow direction gently angled even at midnight to avoid degenerate cross products
        let light_dir = if dir.y < 0.08 {
            Vec3::new(dir.x, 0.25, dir.z).normalize()
        } else {
            dir
        };
        let up = if light_dir.y.abs() > 0.96 { Vec3::Z } else { Vec3::Y };

        let mut light_view_proj = [Mat4::IDENTITY; CSM_CASCADE_COUNT];
        for i in 0..CSM_CASCADE_COUNT {
            let r = CSM_RADII[i];
            let z_extent = r * 2.5;
            // Shift focus slightly forward along -Z isn't needed for orbiting chase cam; center at camera.
            let view = look_at_rh(light_dir * (r * 1.4), Vec3::ZERO, up);
            let proj = ortho_rh_zo(-r, r, -r, r, 1.0, z_extent);
            let vp = proj * view;

            // Texel-snap using world camera position projected into light space
            let cam_ls = view.transform_vector3(cam_pos.as_vec3());
            let texel_size = (2.0 * r) / CSM_SIZE as f32;
            let snap_x = (cam_ls.x / texel_size).fract() * texel_size;
            let snap_y = (cam_ls.y / texel_size).fract() * texel_size;
            let snap = Mat4::from_translation(Vec3::new(
                snap_x / r,
                snap_y / r,
                0.0,
            ));

            light_view_proj[i] = snap * vp;
        }

        Self { light_view_proj }
    }
}

fn look_at_rh(eye: Vec3, center: Vec3, up: Vec3) -> Mat4 {
    let f = (center - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed orthographic projection for WebGPU `[0, 1]` NDC depth.
fn ortho_rh_zo(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
    let rml = right - left;
    let tmb = top - bottom;
    let fmn = far - near;
    Mat4::from_cols(
        Vec4::new(2.0 / rml, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / tmb, 0.0, 0.0),
        Vec4::new(0.0, 0.0, -1.0 / fmn, 0.0),
        Vec4::new(-(right + left) / rml, -(top + bottom) / tmb, -near / fmn, 1.0),
    )
}
