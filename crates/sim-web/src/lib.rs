//! Thin `wasm-bindgen` bridge connecting the Rust simulation & WebGPU renderer to the browser shell.

use sim_actors::ActorWorld;
use sim_airport::KlgaScene;
use sim_core::{CameraMode, SimState};
use sim_render::Renderer;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct MiniSim {
    sim: SimState,
    scene: KlgaScene,
    actors: ActorWorld,
    renderer: Renderer,
}

#[wasm_bindgen]
impl MiniSim {
    /// Initializes WebGPU renderer and builds the KLGA vertical slice.
    pub async fn create(canvas: HtmlCanvasElement) -> Result<MiniSim, JsValue> {
        console_error_panic_hook::set_once();
        let _ = console_log::init_with_level(log::Level::Info);

        let renderer = Renderer::new(canvas.clone())
            .await
            .map_err(|e| JsValue::from_str(&e))?;

        let mut sim = SimState::new();
        let w = canvas.width().max(1) as f32;
        let h = canvas.height().max(1) as f32;
        sim.aspect = w / h;

        let scene = KlgaScene::build();
        let actors = ActorWorld::new(&scene);

        Ok(Self {
            sim,
            scene,
            actors,
            renderer,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.sim.aspect = width as f32 / height as f32;
            self.renderer.resize(width, height);
        }
    }

    pub fn set_ortho_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer.set_ortho_texture(width, height, rgba);
    }

    pub fn set_region_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer.set_region_texture(width, height, rgba);
    }

    pub fn set_nyc_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer.set_nyc_terrain_texture(width, height, rgba);
    }

    pub fn set_detroit_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer.set_detroit_terrain_texture(width, height, rgba);
    }

    /// Optional runtime drop-in for a CC0/CC-BY glTF 2.0 binary (`.glb`) hero aircraft mesh.
    pub fn load_aircraft_glb(
        &mut self,
        bytes: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, JsValue> {
        self.renderer
            .set_hero_aircraft_glb(bytes, target_length_m, yaw_fix_rad)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Loads a UV-textured glTF 2.0 binary (`.glb`) hero aircraft with decoded RGBA texture bytes.
    pub fn load_aircraft_glb_textured(
        &mut self,
        glb_bytes: &[u8],
        tex_w: u32,
        tex_h: u32,
        tex_rgba: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, JsValue> {
        self.renderer
            .set_hero_aircraft_glb_textured(
                glb_bytes,
                tex_w,
                tex_h,
                tex_rgba,
                target_length_m,
                yaw_fix_rad,
            )
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn tick(&mut self, dt_seconds: f64) -> Result<(), JsValue> {
        let prev = self.sim.active_airport;
        self.sim.update(dt_seconds);
        if self.sim.active_airport != prev {
            self.scene = match self.sim.active_airport {
                sim_core::AirportId::Kdtw => KlgaScene::build_kdtw(),
                sim_core::AirportId::Kbos => KlgaScene::build_kbos(),
                sim_core::AirportId::Klga => KlgaScene::build(),
            };
        }
        self.renderer
            .render(&self.sim, &self.scene, &self.actors)
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn set_key(&mut self, code: &str, pressed: bool) {
        let i = &mut self.sim.input;
        match code {
            "KeyW" | "ArrowUp" => {
                i.pitch_down = pressed;
                i.free_fwd = pressed;
            }
            "KeyS" | "ArrowDown" => {
                i.pitch_up = pressed;
                i.free_back = pressed;
            }
            "KeyA" | "ArrowLeft" => {
                i.roll_left = pressed;
                i.free_left = pressed;
            }
            "KeyD" | "ArrowRight" => {
                i.roll_right = pressed;
                i.free_right = pressed;
            }
            "KeyQ" => {
                i.yaw_left = pressed;
                i.free_down = pressed;
            }
            "KeyE" => {
                i.yaw_right = pressed;
                i.free_up = pressed;
            }
            "KeyR" => i.throttle_up = pressed,
            "KeyF" => i.throttle_down = pressed,
            "Space" => i.brake = pressed,
            "ShiftLeft" | "ShiftRight" => i.boost = pressed,
            _ => {}
        }
    }

    pub fn on_mouse_drag(&mut self, dx: f64, dy: f64) {
        self.sim.on_mouse_drag(dx, dy);
    }

    pub fn on_wheel(&mut self, delta_y: f64) {
        self.sim.on_wheel(delta_y);
    }

    pub fn set_camera_mode(&mut self, mode: u32) {
        self.sim.camera_mode = CameraMode::from_u32(mode);
    }

    pub fn set_time_of_day(&mut self, hours: f64) {
        self.sim.time_of_day_hours = ((hours % 24.0) + 24.0) % 24.0;
    }

    pub fn set_wetness(&mut self, wetness: f32) {
        self.sim.wetness = wetness.clamp(0.0, 1.0);
    }

    pub fn respawn_runway_31(&mut self) {
        self.sim.respawn_runway_31();
        self.scene = KlgaScene::build();
    }

    pub fn respawn_ramp(&mut self) {
        self.sim.respawn_ramp();
    }

    pub fn respawn_final_31(&mut self) {
        self.sim.respawn_final_31();
    }

    pub fn respawn_kdtw_approach(&mut self) {
        self.sim.respawn_kdtw_approach();
        self.scene = KlgaScene::build_kdtw();
    }

    pub fn respawn_kdtw_to_klga(&mut self) {
        self.sim.respawn_kdtw_to_klga();
        self.scene = KlgaScene::build_kdtw();
    }

    pub fn respawn_kbos_approach(&mut self) {
        self.sim.respawn_kbos_approach();
        self.scene = KlgaScene::build_kbos();
    }

    pub fn route_reversed(&self) -> bool {
        self.sim.route_reversed
    }

    pub fn active_icao(&self) -> String {
        self.sim.active_airport.icao().to_string()
    }

    pub fn time_scale(&self) -> f64 {
        self.sim.time_scale
    }

    pub fn set_time_scale_override(&mut self, scale: f64) {
        self.sim.time_scale_override = scale;
    }

    pub fn set_weather_preset(&mut self, preset: u32) {
        self.sim.set_weather_preset(preset);
    }

    pub fn flight_complete(&self) -> bool {
        self.sim.flight_complete
    }

    pub fn route_nm_remaining(&self) -> f64 {
        (sim_core::ROUTE_TOTAL_NM - self.sim.route_nm).max(0.0)
    }

    pub fn next_fix(&self) -> String {
        self.sim.next_fix.to_string()
    }

    pub fn airspeed_kt(&self) -> f64 {
        self.sim.airspeed_kt()
    }

    pub fn altitude_ft(&self) -> f64 {
        self.sim.altitude_ft()
    }

    pub fn heading_deg(&self) -> f64 {
        self.sim.heading_deg()
    }

    pub fn throttle_pct(&self) -> f64 {
        self.sim.aircraft.throttle * 100.0
    }

    pub fn on_ground(&self) -> bool {
        self.sim.aircraft.on_ground
    }

    pub fn pitch_deg(&self) -> f64 {
        self.sim.aircraft.pitch_deg
    }

    pub fn roll_deg(&self) -> f64 {
        self.sim.aircraft.roll_deg
    }

    pub fn vertical_speed_fpm(&self) -> f64 {
        self.sim.aircraft.vertical_speed_ms * 196.85
    }

    pub fn camera_mode(&self) -> u32 {
        self.sim.camera_mode as u32
    }

    pub fn camera_label(&self) -> String {
        self.sim.camera_mode.label().to_string()
    }
}
