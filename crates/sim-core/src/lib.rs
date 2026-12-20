//! Core simulation state: C172 Skyhawk kinematics, camera modes, input, and atmosphere timing.

mod route;
pub use route::{AirportId, LGA_TO_DTW_ROUTE, ROUTE_TOTAL_NM, RouteWaypoint, sample_route, sample_route_geo};

use glam::{DQuat, DVec3, Mat4, Vec3};
use sim_math::{LocalOrigin, heading_to_yaw, normalize_heading_deg};

/// Ground deck elevation of KLGA runways/aprons relative to local origin (Y = 0 at field elevation).
pub const KLGA_DECK_Y: f64 = 0.0;
/// Water surface height of Bowery Bay / Flushing Bay relative to KLGA deck (approx -6.4 m).
pub const BAY_WATER_Y: f64 = -6.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    /// Smooth exterior orbit/chase camera behind the C172.
    Chase,
    /// High vantage from the central KLGA ATC Tower cab.
    Tower,
    /// Low eye-height ramp/walk camera near Terminal B & the C172 to inspect vehicles and crew.
    RampWalk,
    /// Pilot perspective just inside/above the C172 nose/windshield.
    Pilot,
    /// Free-flying inspection camera.
    Free,
}

impl CameraMode {
    pub fn label(self) -> &'static str {
        match self {
            CameraMode::Chase => "Chase",
            CameraMode::Tower => "Tower",
            CameraMode::RampWalk => "Ramp Walk",
            CameraMode::Pilot => "Pilot",
            CameraMode::Free => "Free Cam",
        }
    }

    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => CameraMode::Chase,
            1 => CameraMode::Tower,
            2 => CameraMode::RampWalk,
            3 => CameraMode::Pilot,
            _ => CameraMode::Free,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputState {
    pub pitch_up: bool,
    pub pitch_down: bool,
    pub roll_left: bool,
    pub roll_right: bool,
    pub yaw_left: bool,
    pub yaw_right: bool,
    pub throttle_up: bool,
    pub throttle_down: bool,
    pub brake: bool,
    pub boost: bool,
    pub free_fwd: bool,
    pub free_back: bool,
    pub free_left: bool,
    pub free_right: bool,
    pub free_up: bool,
    pub free_down: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct AircraftState {
    /// Position in local KLGA meters (+X East, +Y Up, +Z South).
    pub pos: DVec3,
    /// Heading in degrees true (0 = North, 90 = East).
    pub heading_deg: f64,
    /// Pitch in degrees (+ up).
    pub pitch_deg: f64,
    /// Bank/roll in degrees (+ right wing down).
    pub roll_deg: f64,
    /// Forward ground/airspeed in m/s.
    pub speed_ms: f64,
    /// Vertical speed in m/s.
    pub vertical_speed_ms: f64,
    /// Engine throttle `[0.0, 1.0]`.
    pub throttle: f64,
    /// Propeller rotation angle (radians).
    pub prop_angle: f64,
    /// Whether main gear is on the runway/apron deck.
    pub on_ground: bool,
    /// Landing gear offset from aircraft origin to tire bottom (meters).
    pub gear_height_m: f64,
}

impl AircraftState {
    /// Places the AA A320 on Runway 31 threshold for departure (exact WGS84 KLGA alignment).
    pub fn on_runway_31() -> Self {
        Self {
            pos: DVec3::new(1377.9, KLGA_DECK_Y + 6.45, 507.6),
            heading_deg: 302.15,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            speed_ms: 18.0, // Immediate takeoff roll feel on load
            vertical_speed_ms: 0.0,
            throttle: 0.96,
            prop_angle: 0.0,
            on_ground: true,
            gear_height_m: 6.45,
        }
    }

    /// Places the AA A320 parked on the real Terminal B apron right beside the marshaller & skybridges.
    pub fn on_ramp() -> Self {
        Self {
            pos: DVec3::new(195.0, KLGA_DECK_Y + 6.45, 252.0),
            heading_deg: 22.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            speed_ms: 0.0,
            vertical_speed_ms: 0.0,
            throttle: 0.05,
            prop_angle: 0.0,
            on_ground: true,
            gear_height_m: 6.45,
        }
    }

    /// Places the AA A320 on short final for Runway 31 (exact WGS84 KLGA centerline).
    pub fn on_final_31() -> Self {
        Self {
            pos: DVec3::new(2482.8, KLGA_DECK_Y + 95.0, 1202.1),
            heading_deg: 302.15,
            pitch_deg: -2.8,
            roll_deg: 0.0,
            speed_ms: 68.0, // ~132 kt jet approach
            vertical_speed_ms: -3.2,
            throttle: 0.48,
            prop_angle: 0.0,
            on_ground: false,
            gear_height_m: 6.45,
        }
    }

    pub fn rotation_quat(&self) -> DQuat {
        let yaw = heading_to_yaw(self.heading_deg);
        let pitch = self.pitch_deg.to_radians();
        let roll = -self.roll_deg.to_radians();
        DQuat::from_euler(glam::EulerRot::YXZ, yaw, pitch, roll)
    }

    pub fn forward(&self) -> DVec3 {
        self.rotation_quat() * DVec3::NEG_Z
    }
}

pub struct SimState {
    pub origin: LocalOrigin,
    pub aircraft: AircraftState,
    pub input: InputState,
    pub camera_mode: CameraMode,
    /// Orbit yaw around aircraft (radians) for Chase/Free modes.
    pub orbit_yaw: f64,
    /// Orbit pitch (radians).
    pub orbit_pitch: f64,
    /// Orbit distance (meters).
    pub orbit_dist: f64,
    /// Smooth camera targets for damped touch/mouse orbit & zoom.
    target_orbit_yaw: f64,
    target_orbit_pitch: f64,
    target_orbit_dist: f64,
    /// Free camera position (local ENU meters).
    pub free_cam_pos: DVec3,
    pub free_cam_yaw: f64,
    pub free_cam_pitch: f64,
    target_free_yaw: f64,
    target_free_pitch: f64,
    /// Ramp walk position near apron/crew.
    pub ramp_cam_pos: DVec3,
    /// Time of day in hours `[0.0, 24.0)`. Default golden-hour afternoon (~16.8 h).
    pub time_of_day_hours: f64,
    /// Surface wetness `[0.0, 1.0]` for wet-runway reflections & darkening.
    pub wetness: f32,
    /// Accumulated sim clock (seconds).
    pub elapsed_s: f64,
    /// Aspect ratio of canvas.
    pub aspect: f32,
    /// True during automatic RWY 31 departure rollout/rotate/climb until user takes flight controls.
    pub auto_takeoff: bool,
    /// Active floating-origin airport (`KLGA` or `KDTW`).
    pub active_airport: AirportId,
    /// Whether the aircraft is actively flying the KLGA -> KDTW IFR route.
    pub route_active: bool,
    /// Nautical miles flown along the KLGA -> KDTW route `[0, 436]`.
    pub route_nm: f64,
    /// Next route fix identifier (e.g. `GAYEL`, `LVZ`, `SLT`, `JHW`, `CXR`, `CARTR`, `KDTW`).
    pub next_fix: &'static str,
    /// Active simulation time multiplier (`20.0` above 2,000 ft in Auto mode).
    pub time_scale: f64,
    /// Optional manual speed override (`0.0` = Auto, `1.0` = 1×, `5.0` = 5×, `20.0` = 20×).
    pub time_scale_override: f64,
    /// Weather preset (`0` = Clear, `1` = Golden Haze, `2` = Overcast, `3` = Wet Dusk).
    pub weather_preset: u32,
    /// True once the aircraft has touched down and rolled out at KDTW.
    pub flight_complete: bool,
    /// True when flying the reverse `KDTW -> KLGA` return route.
    pub route_reversed: bool,
}

impl SimState {
    pub fn new() -> Self {
        // Start on RWY 31 for departure, camera angled across the A320 toward Manhattan!
        let aircraft = AircraftState::on_runway_31();
        Self {
            origin: LocalOrigin::klga(),
            aircraft,
            input: InputState::default(),
            camera_mode: CameraMode::Chase,
            orbit_yaw: -0.78,
            orbit_pitch: 0.14,
            orbit_dist: 56.0,
            target_orbit_yaw: -0.78,
            target_orbit_pitch: 0.14,
            target_orbit_dist: 56.0,
            free_cam_pos: DVec3::new(-520.0, 120.0, 560.0),
            free_cam_yaw: -0.78,
            free_cam_pitch: -0.22,
            target_free_yaw: -0.78,
            target_free_pitch: -0.22,
            ramp_cam_pos: DVec3::new(182.0, KLGA_DECK_Y + 2.2, 226.0),
            time_of_day_hours: 16.85,
            wetness: 0.18,
            elapsed_s: 0.0,
            aspect: 16.0 / 9.0,
            auto_takeoff: true,
            active_airport: AirportId::Klga,
            route_active: true,
            route_nm: 0.0,
            next_fix: "GAYEL",
            time_scale: 1.0,
            time_scale_override: 0.0,
            weather_preset: 1,
            flight_complete: false,
            route_reversed: false,
        }
    }

    pub fn respawn_runway_31(&mut self) {
        self.aircraft = AircraftState::on_runway_31();
        self.active_airport = AirportId::Klga;
        self.camera_mode = CameraMode::Chase;
        self.orbit_yaw = -0.78;
        self.orbit_pitch = 0.14;
        self.orbit_dist = 56.0;
        self.target_orbit_yaw = -0.78;
        self.target_orbit_pitch = 0.14;
        self.target_orbit_dist = 56.0;
        self.auto_takeoff = true;
        self.route_active = true;
        self.route_nm = 0.0;
        self.next_fix = "GAYEL";
        self.time_scale = 1.0;
        self.flight_complete = false;
        self.route_reversed = false;
    }

    /// Places the A320 on **KDTW RWY 04R** for an eastbound return flight **KDTW → KLGA**.
    pub fn respawn_kdtw_to_klga(&mut self) {
        let hdg = 28.70_f64;
        let rad = hdg.to_radians();
        let fwd = DVec3::new(rad.sin(), 0.0, -rad.cos());
        let thresh_04r = DVec3::new(-597.7, 0.0, -485.7) - fwd * (3658.7 * 0.5 - 120.0);
        self.aircraft = AircraftState {
            pos: DVec3::new(thresh_04r.x, KLGA_DECK_Y + 6.45, thresh_04r.z),
            heading_deg: hdg,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            speed_ms: 0.0,
            vertical_speed_ms: 0.0,
            throttle: 0.96,
            prop_angle: 0.0,
            on_ground: true,
            gear_height_m: 6.45,
        };
        self.active_airport = AirportId::Kdtw;
        self.camera_mode = CameraMode::Chase;
        self.orbit_yaw = -0.68;
        self.orbit_pitch = 0.14;
        self.orbit_dist = 56.0;
        self.target_orbit_yaw = -0.68;
        self.target_orbit_pitch = 0.14;
        self.target_orbit_dist = 56.0;
        self.auto_takeoff = true;
        self.route_active = true;
        self.route_nm = 0.0;
        self.next_fix = "CXR";
        self.time_scale = 1.0;
        self.flight_complete = false;
        self.route_reversed = true;
    }

    /// Places the A320 on short final for **KDTW Runway 22L** (exact `KDTW_apt.dat` alignment!).
    pub fn respawn_kdtw_approach(&mut self) {
        // KDTW RWY 04R/22L center = (-597.7, -485.7), len = 3658.7, hdg = 28.70° -> 22L hdg = 208.70°
        let hdg = 208.70_f64;
        let rad = hdg.to_radians();
        let fwd = DVec3::new(rad.sin(), 0.0, -rad.cos());
        let thresh_22l = DVec3::new(-597.7, 0.0, -485.7) - fwd * (3658.7 * 0.5);
        let start = thresh_22l - fwd * 1850.0;
        self.aircraft = AircraftState {
            pos: DVec3::new(start.x, KLGA_DECK_Y + 115.0, start.z),
            heading_deg: hdg,
            pitch_deg: -2.8,
            roll_deg: 0.0,
            speed_ms: 70.0,
            vertical_speed_ms: -3.5,
            throttle: 0.45,
            prop_angle: 0.0,
            on_ground: false,
            gear_height_m: 6.45,
        };
        self.active_airport = AirportId::Kdtw;
        self.camera_mode = CameraMode::Chase;
        self.orbit_yaw = -0.52;
        self.orbit_pitch = 0.16;
        self.orbit_dist = 62.0;
        self.target_orbit_yaw = -0.52;
        self.target_orbit_pitch = 0.16;
        self.target_orbit_dist = 62.0;
        self.auto_takeoff = false;
        self.route_active = false;
        self.route_nm = 434.0;
        self.next_fix = "KDTW";
        self.time_scale = 1.0;
        self.flight_complete = false;
        self.route_reversed = false;
    }

    /// Places the A320 on short final for **KBOS Runway 33L** over Boston Harbor
    /// with the Downtown Boston skyline directly ahead!
    pub fn respawn_kbos_approach(&mut self) {
        // KBOS RWY 15R/33L center = (400.3, 126.3), len = 3073.7, hdg = 135.20° -> 33L hdg = 315.20°
        let hdg = 315.20_f64;
        let rad = hdg.to_radians();
        let fwd = DVec3::new(rad.sin(), 0.0, -rad.cos());
        let thresh_33l = DVec3::new(400.3, 0.0, 126.3) - fwd * (3073.7 * 0.5);
        let start = thresh_33l - fwd * 1750.0;
        self.aircraft = AircraftState {
            pos: DVec3::new(start.x, KLGA_DECK_Y + 110.0, start.z),
            heading_deg: hdg,
            pitch_deg: -2.8,
            roll_deg: 0.0,
            speed_ms: 70.0,
            vertical_speed_ms: -3.5,
            throttle: 0.45,
            prop_angle: 0.0,
            on_ground: false,
            gear_height_m: 6.45,
        };
        self.active_airport = AirportId::Kbos;
        self.camera_mode = CameraMode::Chase;
        self.orbit_yaw = -0.35;
        self.orbit_pitch = 0.14;
        self.orbit_dist = 60.0;
        self.target_orbit_yaw = -0.35;
        self.target_orbit_pitch = 0.14;
        self.target_orbit_dist = 60.0;
        self.auto_takeoff = false;
        self.route_active = false;
        self.route_nm = 0.0;
        self.next_fix = "KBOS";
        self.time_scale = 1.0;
        self.flight_complete = false;
        self.route_reversed = false;
    }

    pub fn respawn_ramp(&mut self) {
        self.aircraft = AircraftState::on_ramp();
        self.camera_mode = CameraMode::RampWalk;
        self.orbit_yaw = 0.65;
        self.orbit_pitch = 0.10;
        self.orbit_dist = 52.0;
        self.target_orbit_yaw = 0.65;
        self.target_orbit_pitch = 0.10;
        self.target_orbit_dist = 52.0;
        self.auto_takeoff = false;
    }

    pub fn respawn_final_31(&mut self) {
        self.aircraft = AircraftState::on_final_31();
        self.camera_mode = CameraMode::Chase;
        self.orbit_yaw = -0.62;
        self.orbit_pitch = 0.16;
        self.orbit_dist = 58.0;
        self.target_orbit_yaw = -0.62;
        self.target_orbit_pitch = 0.16;
        self.target_orbit_dist = 58.0;
        self.auto_takeoff = false;
    }

    /// Computes normalized sun direction vector (pointing TOWARD the sun).
    pub fn sun_direction(&self) -> Vec3 {
        let t = (self.time_of_day_hours - 6.0) / 12.0 * std::f64::consts::PI;
        let elev = (t.sin() * 0.92).clamp(-0.6, 0.95);
        let azim = (self.time_of_day_hours / 24.0) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
        let horiz = (1.0 - elev * elev).max(0.0).sqrt();
        Vec3::new(
            (horiz * azim.cos()) as f32,
            elev as f32,
            (horiz * azim.sin() * 0.85) as f32,
        )
        .normalize()
    }

    /// Advances simulation by `dt` seconds (clamped for tab-switch safety).
    /// Automatically engages **20× time acceleration** whenever altitude >= 2,000 ft
    /// unless the user picks a manual speed override (`1× / 5× / 20×`).
    pub fn update(&mut self, dt_raw: f64) {
        let dt_wall = dt_raw.clamp(0.0, 0.05);
        self.time_scale = if self.time_scale_override > 0.1 {
            self.time_scale_override
        } else if self.altitude_ft() >= 2000.0 {
            20.0
        } else {
            1.0
        };
        let dt = dt_wall * self.time_scale;
        self.elapsed_s += dt_wall;

        self.update_aircraft(dt);
        self.update_route(dt);
        self.update_free_cam(dt_wall);

        // Smooth frame-rate independent exponential damping for camera drag/pinch
        let alpha = 1.0 - (-12.0 * dt_wall).exp();
        self.orbit_yaw += (self.target_orbit_yaw - self.orbit_yaw) * alpha;
        self.orbit_pitch += (self.target_orbit_pitch - self.orbit_pitch) * alpha;
        self.orbit_dist += (self.target_orbit_dist - self.orbit_dist) * alpha;
        self.free_cam_yaw += (self.target_free_yaw - self.free_cam_yaw) * alpha;
        self.free_cam_pitch += (self.target_free_pitch - self.free_cam_pitch) * alpha;
    }

    fn update_route(&mut self, dt: f64) {
        if !self.route_active {
            return;
        }
        // Advance nautical miles along KLGA <-> KDTW corridor using real ground speed (1 NM = 1852 m)
        let d_nm = (self.aircraft.speed_ms * dt) / 1852.0;
        self.route_nm = (self.route_nm + d_nm).min(ROUTE_TOTAL_NM);
        let sample_nm = if self.route_reversed { ROUTE_TOTAL_NM - self.route_nm } else { self.route_nm };
        let (target_alt_ft, next_fix, raw_hdg) = sample_route(sample_nm);
        let target_hdg = if self.route_reversed { normalize_heading_deg(raw_hdg + 180.0) } else { raw_hdg };
        self.next_fix = if self.route_reversed && self.route_nm > 360.0 { "KLGA" } else { next_fix };

        // Smooth autopilot altitude/heading profile:
        // - Monotonic climb (never pulls altitude downward on departure!)
        // - Level cruise at FL280 (28,000 ft)
        // - Smooth descent only after passing JHW (262 NM)
        if self.auto_takeoff && self.route_nm > 1.8 {
            let cruise_y = 28_000.0 * 0.3048;
            if self.route_nm >= 262.0 {
                let target_y = (target_alt_ft * 0.3048).max(KLGA_DECK_Y + self.aircraft.gear_height_m);
                self.aircraft.pos.y += (target_y - self.aircraft.pos.y) * (0.25 * dt).min(1.0);
            } else if self.aircraft.pos.y > cruise_y {
                self.aircraft.pos.y = cruise_y;
            }
            let mut dh = target_hdg - self.aircraft.heading_deg;
            while dh > 180.0 { dh -= 360.0; }
            while dh < -180.0 { dh += 360.0; }
            // Coordinated autopilot bank angle proportional to heading error (max +/-26 deg like an A320)
            let target_bank = if self.aircraft.on_ground {
                0.0
            } else {
                (dh * 0.85).clamp(-26.0, 26.0)
            };
            self.aircraft.roll_deg += (target_bank - self.aircraft.roll_deg) * (0.9 * dt).min(0.35);
            self.aircraft.heading_deg = normalize_heading_deg(self.aircraft.heading_deg + dh * (0.18 * dt).min(1.0));
        } else if !self.aircraft.on_ground && self.auto_takeoff {
            self.aircraft.roll_deg *= (1.0 - 2.5 * dt).max(0.0);
        }

        // Seamless floating-origin airport swap approaching destination airport!
        if !self.route_reversed && self.active_airport == AirportId::Klga && self.route_nm >= 408.0 {
            self.respawn_kdtw_approach();
        } else if self.route_reversed && self.active_airport == AirportId::Kdtw && self.route_nm >= 408.0 {
            self.respawn_final_31();
            self.route_reversed = true;
            self.route_active = true;
            self.route_nm = 433.0;
            self.auto_takeoff = true;
        }

        // Smooth destination arrival completion: flare, reverse thrust rollout, and arrival state
        if self.auto_takeoff && self.route_nm >= 435.8 {
            let ground_y = KLGA_DECK_Y + self.aircraft.gear_height_m;
            if self.aircraft.pos.y <= ground_y + 18.0 {
                self.aircraft.on_ground = true;
                self.aircraft.pos.y = ground_y;
                self.aircraft.pitch_deg = 0.0;
                self.aircraft.roll_deg = 0.0;
                self.aircraft.throttle = 0.08;
                self.aircraft.speed_ms = (self.aircraft.speed_ms - 12.0 * dt).max(0.0);
                if self.aircraft.speed_ms < 2.0 {
                    self.aircraft.speed_ms = 0.0;
                    self.flight_complete = true;
                    self.route_active = false;
                }
            }
        }
    }

    pub fn set_weather_preset(&mut self, preset: u32) {
        self.weather_preset = preset;
        match preset {
            0 => {
                // Clear daylight
                self.time_of_day_hours = 13.5;
                self.wetness = 0.0;
            }
            1 => {
                // Golden Haze (default hero look)
                self.time_of_day_hours = 16.85;
                self.wetness = 0.18;
            }
            2 => {
                // Overcast / misty afternoon
                self.time_of_day_hours = 15.2;
                self.wetness = 0.42;
            }
            _ => {
                // Wet Dusk / rain-slicked ramps
                self.time_of_day_hours = 18.35;
                self.wetness = 0.85;
            }
        }
    }

    fn update_aircraft(&mut self, dt: f64) {
        let inp = self.input;
        let user_flying = inp.pitch_up
            || inp.pitch_down
            || inp.roll_left
            || inp.roll_right
            || inp.yaw_left
            || inp.yaw_right
            || inp.throttle_up
            || inp.throttle_down
            || inp.brake;
        if user_flying {
            self.auto_takeoff = false;
        }
        let auto = self.auto_takeoff;
        let ac = &mut self.aircraft;

        // Throttle control
        if inp.throttle_up {
            ac.throttle = (ac.throttle + 0.55 * dt).clamp(0.0, 1.0);
        }
        if inp.throttle_down {
            ac.throttle = (ac.throttle - 0.55 * dt).clamp(0.0, 1.0);
        }

        // Fan spin visual
        let rpm_rad_s = 12.0 + ac.throttle * 75.0;
        ac.prop_angle = (ac.prop_angle + rpm_rad_s * dt) % std::f64::consts::TAU;

        // Smooth A320 departure kinematics (rollout -> Vr ~124 kt -> positive climb!)
        let thrust_accel = ac.throttle * 5.2; // m/s^2 max
        let drag = 0.00058 * ac.speed_ms * ac.speed_ms + 0.025 * ac.speed_ms;
        let brake_decel = if ac.on_ground && inp.brake { 7.0 } else { 0.0 };
        let gravity_slope = -9.81 * ac.pitch_deg.to_radians().sin() * 0.28;

        ac.speed_ms = (ac.speed_ms + (thrust_accel - drag - brake_decel + gravity_slope) * dt)
            .clamp(0.0, 130.0); // ~250 kt climb/cruise

        if ac.on_ground {
            // Nosewheel steering on ground
            let steer_input = (inp.yaw_right as i32 - inp.yaw_left as i32) as f64
                + (inp.roll_right as i32 - inp.roll_left as i32) as f64 * 0.7;
            let steer_rate = steer_input * (ac.speed_ms * 1.4).min(28.0);
            ac.heading_deg = normalize_heading_deg(ac.heading_deg + steer_rate * dt);
            ac.roll_deg *= (1.0 - 8.0 * dt).max(0.0);

            // Auto-rotate cleanly at ~64 m/s (~124 kt) or manual pitch up
            let rotate = (inp.pitch_up && ac.speed_ms > 42.0) || (auto && ac.speed_ms > 64.0);
            if rotate {
                ac.pitch_deg = (ac.pitch_deg + 14.0 * dt).clamp(-2.0, 12.0);
                if ac.pitch_deg > 3.2 && ac.speed_ms > 46.0 {
                    ac.on_ground = false;
                }
            } else {
                ac.pitch_deg *= (1.0 - 6.0 * dt).max(0.0);
            }

            let fwd = ac.forward();
            ac.pos += DVec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero() * ac.speed_ms * dt;
            ac.pos.y = KLGA_DECK_Y + ac.gear_height_m;
            ac.vertical_speed_ms = 0.0;
        } else if auto {
            // Smooth monotonic A320 climb (+11.5°) -> level FL280 cruise (0°) -> gentle descent (-3°)
            let alt_ft = ac.pos.y / 0.3048;
            let desired_pitch = if self.route_nm >= 262.0 {
                -3.0
            } else if alt_ft >= 27_500.0 {
                0.0
            } else if alt_ft >= 25_000.0 {
                11.5 * ((27_500.0 - alt_ft) / 2_500.0)
            } else {
                11.5
            };
            ac.pitch_deg += (desired_pitch - ac.pitch_deg) * (1.8 * dt).min(1.0);
            ac.vertical_speed_ms = if self.route_nm >= 262.0 {
                -4.5
            } else {
                (ac.speed_ms * ac.pitch_deg.to_radians().sin()).clamp(0.0, 22.0)
            };
            let fwd = ac.forward();
            ac.pos += DVec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero() * ac.speed_ms * dt;
            if self.route_nm < 262.0 {
                ac.pos.y = (ac.pos.y + ac.vertical_speed_ms * dt).min(28_000.0 * 0.3048);
            }
        } else {
            // Airborne controls
            let pitch_in = (inp.pitch_up as i32 - inp.pitch_down as i32) as f64;
            let roll_in = (inp.roll_right as i32 - inp.roll_left as i32) as f64;
            let yaw_in = (inp.yaw_right as i32 - inp.yaw_left as i32) as f64;

            ac.pitch_deg = (ac.pitch_deg + pitch_in * 28.0 * dt).clamp(-28.0, 26.0);
            if pitch_in == 0.0 {
                // Mild longitudinal stability
                ac.pitch_deg *= (1.0 - 0.12 * dt).max(0.0);
            }
            ac.roll_deg = (ac.roll_deg + roll_in * 42.0 * dt).clamp(-45.0, 45.0);
            if roll_in == 0.0 {
                // Mild dihedral self-leveling
                ac.roll_deg *= (1.0 - 0.35 * dt).max(0.0);
            }

            // Coordinated turn rate from bank angle + rudder
            let turn_rate = ac.roll_deg * 0.55 + yaw_in * 14.0;
            ac.heading_deg = normalize_heading_deg(ac.heading_deg + turn_rate * dt);

            let fwd = ac.forward();
            // Gentle sink when slow, positive climb with pitch & throttle
            let stall_sink = if ac.speed_ms < 25.0 { (25.0 - ac.speed_ms) * 0.35 } else { 0.0 };
            let vel = fwd * ac.speed_ms - DVec3::Y * stall_sink;
            ac.pos += vel * dt;
            ac.vertical_speed_ms = vel.y;

            // Touchdown check on KLGA deck
            if ac.pos.y <= KLGA_DECK_Y + ac.gear_height_m {
                ac.pos.y = KLGA_DECK_Y + ac.gear_height_m;
                ac.on_ground = true;
                ac.pitch_deg = ac.pitch_deg.max(0.0) * 0.3;
                ac.roll_deg = 0.0;
                ac.vertical_speed_ms = 0.0;
            }
        }
    }

    fn update_free_cam(&mut self, dt: f64) {
        if self.camera_mode != CameraMode::Free && self.camera_mode != CameraMode::RampWalk {
            return;
        }
        let inp = self.input;
        let speed = if self.camera_mode == CameraMode::RampWalk {
            if inp.boost { 26.0 } else { 8.0 }
        } else if inp.boost {
            160.0
        } else {
            45.0
        };

        let fwd = DVec3::new(
            self.free_cam_yaw.sin() * self.free_cam_pitch.cos(),
            self.free_cam_pitch.sin(),
            -self.free_cam_yaw.cos() * self.free_cam_pitch.cos(),
        );
        let right = DVec3::new(self.free_cam_yaw.cos(), 0.0, self.free_cam_yaw.sin());

        let mut delta = DVec3::ZERO;
        if inp.free_fwd {
            delta += fwd;
        }
        if inp.free_back {
            delta -= fwd;
        }
        if inp.free_right {
            delta += right;
        }
        if inp.free_left {
            delta -= right;
        }
        if inp.free_up {
            delta += DVec3::Y;
        }
        if inp.free_down {
            delta -= DVec3::Y;
        }

        if delta.length_squared() > 0.0 {
            let target = if self.camera_mode == CameraMode::RampWalk {
                &mut self.ramp_cam_pos
            } else {
                &mut self.free_cam_pos
            };
            *target += delta.normalize() * speed * dt;
            if self.camera_mode == CameraMode::RampWalk {
                target.y = (KLGA_DECK_Y + 2.0).max(target.y.min(KLGA_DECK_Y + 6.0));
            }
        }
    }

    pub fn on_mouse_drag(&mut self, dx: f64, dy: f64) {
        match self.camera_mode {
            CameraMode::Chase => {
                self.target_orbit_yaw += dx * 0.0065;
                self.target_orbit_pitch = (self.target_orbit_pitch + dy * 0.0055).clamp(-0.15, 1.35);
            }
            CameraMode::Free | CameraMode::RampWalk | CameraMode::Tower => {
                self.target_free_yaw += dx * 0.0045;
                self.target_free_pitch = (self.target_free_pitch - dy * 0.0045).clamp(-1.45, 1.45);
            }
            CameraMode::Pilot => {}
        }
    }

    pub fn on_wheel(&mut self, delta_y: f64) {
        self.target_orbit_dist = (self.target_orbit_dist + delta_y * 0.05).clamp(7.0, 220.0);
    }

    /// Computes camera world position (`f64`) and camera-relative view-projection matrix (`f32`).
    pub fn camera_matrices(&self) -> (DVec3, Mat4, Mat4) {
        let (cam_pos, target) = match self.camera_mode {
            CameraMode::Chase => {
                let heading_rad = self.aircraft.heading_deg.to_radians();
                let yaw = heading_rad + self.orbit_yaw;
                let pitch = self.orbit_pitch;
                let offset = DVec3::new(
                    -yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    yaw.cos() * pitch.cos(),
                ) * self.orbit_dist;
                let tgt = self.aircraft.pos + DVec3::Y * 0.8;
                (tgt + offset, tgt)
            }
            CameraMode::Tower => {
                // KLGA Central ATC Tower cab position (true WGS84 alignment)
                let tower_pos = DVec3::new(-9.2, KLGA_DECK_Y + 72.0, 347.2);
                (tower_pos, self.aircraft.pos)
            }
            CameraMode::RampWalk => {
                let fwd = DVec3::new(
                    self.free_cam_yaw.sin() * self.free_cam_pitch.cos(),
                    self.free_cam_pitch.sin(),
                    -self.free_cam_yaw.cos() * self.free_cam_pitch.cos(),
                );
                (self.ramp_cam_pos, self.ramp_cam_pos + fwd * 20.0)
            }
            CameraMode::Pilot => {
                let fwd = self.aircraft.forward();
                let pos = self.aircraft.pos + DVec3::Y * 0.85 + fwd * 0.9;
                (pos, pos + fwd * 50.0)
            }
            CameraMode::Free => {
                let fwd = DVec3::new(
                    self.free_cam_yaw.sin() * self.free_cam_pitch.cos(),
                    self.free_cam_pitch.sin(),
                    -self.free_cam_yaw.cos() * self.free_cam_pitch.cos(),
                );
                (self.free_cam_pos, self.free_cam_pos + fwd * 50.0)
            }
        };

        // Camera-relative view matrix: camera is always at origin (0, 0, 0) in render space.
        let rel_target = (target - cam_pos).as_vec3();
        let view = look_at_rh(Vec3::ZERO, rel_target, Vec3::Y);
        let fov = if self.camera_mode == CameraMode::Tower {
            42.0_f32.to_radians()
        } else {
            58.0_f32.to_radians()
        };
        let z_far = if cam_pos.y > 400.0 { 160_000.0 } else { 32_000.0 };
        let proj = perspective_rh_zo(fov, self.aspect.max(0.2), 0.95, z_far);
        (cam_pos, view, proj)
    }

    pub fn heading_deg(&self) -> f64 {
        self.aircraft.heading_deg
    }

    pub fn airspeed_kt(&self) -> f64 {
        self.aircraft.speed_ms * 1.94384
    }

    pub fn altitude_ft(&self) -> f64 {
        (self.aircraft.pos.y - KLGA_DECK_Y) * 3.28084 + 21.0
    }
}

impl Default for SimState {
    fn default() -> Self {
        Self::new()
    }
}

/// Right-handed look-at view matrix.
fn look_at_rh(eye: Vec3, center: Vec3, up: Vec3) -> Mat4 {
    let f = (center - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        glam::Vec4::new(s.x, u.x, -f.x, 0.0),
        glam::Vec4::new(s.y, u.y, -f.y, 0.0),
        glam::Vec4::new(s.z, u.z, -f.z, 0.0),
        glam::Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed perspective projection matrix with WebGPU `[0, 1]` NDC depth.
fn perspective_rh_zo(fov_y_rad: f32, aspect: f32, z_near: f32, z_far: f32) -> Mat4 {
    let f = 1.0 / (0.5 * fov_y_rad).tan();
    let nf = 1.0 / (z_near - z_far);
    Mat4::from_cols(
        glam::Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, f, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, z_far * nf, -1.0),
        glam::Vec4::new(0.0, 0.0, z_far * z_near * nf, 0.0),
    )
}
