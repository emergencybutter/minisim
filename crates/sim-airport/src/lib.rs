//! Procedural real-world-proportioned KLGA (LaGuardia Airport) scene geometry description.
//!
//! Coordinates are local `f64` meters relative to KLGA center (+X East, +Y Up, +Z South).
//! Field deck elevation is Y = 0.0; Bowery Bay / Flushing Bay water sits at Y = -6.4 m.

mod boston_skyline;
mod detroit_skyline;
mod kbos_data;
pub use kbos_data::{KBOS_ORTHO_MAX_X, KBOS_ORTHO_MAX_Z, KBOS_ORTHO_MIN_X, KBOS_ORTHO_MIN_Z};
mod kdtw_data;
pub use kdtw_data::{KDTW_ORTHO_MAX_X, KDTW_ORTHO_MAX_Z, KDTW_ORTHO_MIN_X, KDTW_ORTHO_MIN_Z};
mod nyc_skyline;
mod taxi_lights;

use glam::DVec3;

/// Material tag passed to the WGSL PBR shader so each surface gets tailored micro-detail.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialId {
    /// Asphalt runway/taxiway with aggregate grain and subtle wear.
    Asphalt = 0,
    /// Concrete apron/pier deck with expansion joints.
    Concrete = 1,
    /// White/yellow airport paint markings.
    Marking = 2,
    /// Dark touchdown-zone rubber skid decal.
    Rubber = 3,
    /// Airport grass infill / parkland.
    Grass = 4,
    /// Modern glass curtain wall with lit interior parallax grid.
    GlassTerminal = 5,
    /// Historic stone / metal terminal facade.
    TerminalFacade = 6,
    /// Dark steel truss / pilings / jetway structure.
    Steel = 7,
    /// Highway asphalt (Grand Central Parkway).
    Road = 8,
    /// Manhattan skyscraper mass with window grid & night glow.
    Skyscraper = 9,
    /// Painted metal / aircraft fuselage / vehicles.
    Painted = 10,
    /// Emissive light fixture (runway/approach/taxi/obstruction).
    Emissive = 11,
    /// High-visibility vest / pedestrian clothing.
    Crew = 12,
    /// Soft translucent contact shadow quad.
    Shadow = 13,
}

/// A world-space oriented box primitive emitted into the static scene builder.
#[derive(Clone, Copy, Debug)]
pub struct BoxPart {
    pub center: DVec3,
    pub size: DVec3,
    pub yaw_deg: f64,
    pub color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
    pub material: MaterialId,
}

/// A glowing light point (runway edge, centerline, PAPI, approach pier, obstruction strobe).
#[derive(Clone, Copy, Debug)]
pub struct LightFixture {
    pub pos: DVec3,
    pub color: [f32; 3],
    pub size: f32,
    pub emissive_strength: f32,
}

/// Road/taxiway waypoint loop for animated vehicles and pedestrians.
#[derive(Clone, Debug)]
pub struct WaypointLoop {
    pub points: Vec<DVec3>,
    pub speed_ms: f64,
}

/// Complete static KLGA description generated once at startup.
pub struct KlgaScene {
    pub boxes: Vec<BoxPart>,
    pub lights: Vec<LightFixture>,
    pub apron_loops: Vec<WaypointLoop>,
    pub parkway_westbound: WaypointLoop,
    pub parkway_eastbound: WaypointLoop,
    pub skybridge_paths: Vec<(DVec3, DVec3)>,
}

impl KlgaScene {
    pub fn build() -> Self {
        let mut s = Self {
            boxes: Vec::with_capacity(1800),
            lights: Vec::with_capacity(900),
            apron_loops: Vec::new(),
            parkway_westbound: WaypointLoop {
                points: Vec::new(),
                speed_ms: 27.0,
            },
            parkway_eastbound: WaypointLoop {
                points: Vec::new(),
                speed_ms: 28.0,
            },
            skybridge_paths: Vec::new(),
        };

        s.add_landmasses_and_seawalls();
        s.add_runways_and_piers();
        s.add_taxiways_and_aprons();
        s.add_terminals_and_skybridges();
        s.add_atc_tower_and_hangars();
        s.add_grand_central_parkway();
        s.add_rikers_and_queens();
        s.add_manhattan_skyline();
        s.add_actor_paths();

        s
    }

    /// Builds the official KDTW (Detroit Metro Wayne County) scene from `KDTW_apt.dat`.
    pub fn build_kdtw() -> Self {
        let mut s = Self {
            boxes: Vec::with_capacity(1400),
            lights: Vec::with_capacity(1200),
            apron_loops: Vec::new(),
            parkway_westbound: WaypointLoop {
                points: Vec::new(),
                speed_ms: 27.0,
            },
            parkway_eastbound: WaypointLoop {
                points: Vec::new(),
                speed_ms: 28.0,
            },
            skybridge_paths: Vec::new(),
        };
        for &(cx, cz, len, width, hdg, near_num, far_num) in kdtw_data::KDTW_RUNWAYS {
            s.build_runway(
                DVec3::new(cx, 0.02, cz),
                len,
                width,
                hdg,
                false,
                false,
                near_num,
                far_num,
            );
        }
        for &(lx, lz, kind) in kdtw_data::KDTW_TAXI_LIGHTS {
            let (color, size, strength) = match kind {
                1 => ([0.14, 0.44, 1.0], 0.62, 4.2),
                2 => ([1.0, 0.68, 0.12], 0.68, 5.2),
                _ => ([0.14, 0.96, 0.40], 0.48, 3.2),
            };
            s.lights.push(LightFixture {
                pos: DVec3::new(lx as f64, 0.24, lz as f64),
                color,
                size,
                emissive_strength: strength,
            });
        }
        // Midfield ATC Tower red obstruction beacon
        s.lights.push(LightFixture {
            pos: DVec3::new(-15.0, 82.5, -180.0),
            color: [1.0, 0.14, 0.08],
            size: 1.6,
            emissive_strength: 9.5,
        });
        // Real Downtown Detroit & Windsor skyline + Ambassador & Gordie Howe Bridges
        detroit_skyline::build_detroit_skyline(&mut s.boxes, &mut s.lights);
        // McNamara & Evans apron high-mast floodlights for rich dusk/night arrival atmosphere
        let mast_coords: &[(f64, f64)] = &[
            (-260.0, -700.0), (-220.0, -350.0), (-180.0, 0.0), (-140.0, 350.0),
            (-100.0, 700.0), (-60.0, 1000.0), (220.0, -1080.0), (310.0, -780.0),
            (380.0, -480.0), (420.0, -180.0),
        ];
        for &(mx, mz) in mast_coords {
            s.push_box(DVec3::new(mx, 14.0, mz), DVec3::new(0.8, 28.0, 0.8), 0.0, [0.42, 0.44, 0.48, 1.0], 0.45, 0.65, MaterialId::Steel);
            s.lights.push(LightFixture {
                pos: DVec3::new(mx, 28.8, mz),
                color: [1.0, 0.90, 0.72],
                size: 1.8,
                emissive_strength: 11.0,
            });
        }
        s
    }

    /// Builds the official **KBOS (Boston Logan International Airport)** scene from `KBOS_apt.dat`.
    pub fn build_kbos() -> Self {
        let mut s = Self {
            boxes: Vec::with_capacity(600),
            lights: Vec::with_capacity(900),
            apron_loops: Vec::new(),
            parkway_westbound: WaypointLoop { points: Vec::new(), speed_ms: 27.0 },
            parkway_eastbound: WaypointLoop { points: Vec::new(), speed_ms: 28.0 },
            skybridge_paths: Vec::new(),
        };
        for &(cx, cz, len, width, hdg, near_num, far_num) in kbos_data::KBOS_RUNWAYS {
            s.build_runway(DVec3::new(cx, 0.02, cz), len, width, hdg, false, false, near_num, far_num);
        }
        for &(lx, lz, kind) in kbos_data::KBOS_TAXI_LIGHTS {
            let (color, size, strength) = match kind {
                1 => ([0.14, 0.44, 1.0], 0.62, 4.2),
                2 => ([1.0, 0.68, 0.12], 0.68, 5.2),
                _ => ([0.14, 0.96, 0.40], 0.48, 3.2),
            };
            s.lights.push(LightFixture { pos: DVec3::new(lx as f64, 0.24, lz as f64), color, size, emissive_strength: strength });
        }
        // Iconic 87 m Logan ATC Tower red obstruction beacon
        s.lights.push(LightFixture { pos: DVec3::new(-1110.0, 88.5, -40.0), color: [1.0, 0.14, 0.08], size: 1.8, emissive_strength: 10.0 });
        // Real WGS84 Downtown Boston, Back Bay & Seaport skyline across Boston Harbor
        boston_skyline::build_boston_skyline(&mut s.boxes, &mut s.lights);
        s
    }

    fn push_box(
        &mut self,
        center: DVec3,
        size: DVec3,
        yaw_deg: f64,
        color: [f32; 4],
        roughness: f32,
        metallic: f32,
        material: MaterialId,
    ) {
        self.boxes.push(BoxPart {
            center,
            size,
            yaw_deg,
            color,
            roughness,
            metallic,
            material,
        });
    }

    fn add_landmasses_and_seawalls(&mut self) {
        // Replaced by real 3D NYC / Long Island / NJ Palisades DEM coastline & Esri satellite
        // ortho terrain (`sim-render::nyc_terrain`) — zero boxy placeholder slabs!
    }

    fn add_runways_and_piers(&mut self) {
        // KLGA Runway 13/31 — exact WGS84 coordinates from KLGA_apt.dat (2132.96 m x 46.02 m, 122.15° true)
        let rwy13_center = DVec3::new(521.54, 0.02, -30.55);
        self.build_runway(rwy13_center, 2132.96, 46.02, 122.15, true, true, "13", "31");

        // KLGA Runway 04/22 — exact WGS84 coordinates from KLGA_apt.dat (2133.14 m x 46.02 m, 32.15° true)
        let rwy04_center = DVec3::new(-286.85, 0.01, -44.16);
        self.build_runway(rwy04_center, 2133.14, 46.02, 32.15, true, false, "22", "04");
    }

    fn build_runway(
        &mut self,
        center: DVec3,
        length: f64,
        width: f64,
        heading_deg: f64,
        overwater_pier: bool,
        add_malsr_far: bool,
        num_near: &str,
        num_far: &str,
    ) {
        let rad = heading_deg.to_radians();
        let fwd = DVec3::new(rad.sin(), 0.0, -rad.cos());
        let right = DVec3::new(rad.cos(), 0.0, rad.sin());
        let yaw = heading_deg;

        // Concrete overwater pier deck slab (top at y = -0.32 m, well below asphalt for zero z-fighting!)
        if overwater_pier {
            let deck_len = length + 140.0;
            self.push_box(
                center + DVec3::new(0.0, -0.82, 0.0),
                DVec3::new(width + 38.0, 1.0, deck_len),
                yaw,
                [0.44, 0.44, 0.43, 1.0],
                0.86,
                0.0,
                MaterialId::Concrete,
            );

            // Concrete pilings along both edges extending down into Bowery/Flushing Bay
            let pile_step = 42.0;
            let count = (deck_len / pile_step) as i32;
            for i in (-count / 2)..=(count / 2) {
                let along = i as f64 * pile_step;
                let p_base = center + fwd * along;
                // Only add visible tall pilings over the bay (north/east sides where z < -250 or x > 860)
                if p_base.z < -240.0 || p_base.x > 840.0 {
                    for side in [-1.0, 0.0, 1.0] {
                        let p = p_base + right * (side * (width * 0.5 + 14.0));
                        self.push_box(
                            DVec3::new(p.x, -4.4, p.z),
                            DVec3::new(2.2, 6.8, 2.2),
                            yaw,
                            [0.34, 0.34, 0.32, 1.0],
                            0.92,
                            0.0,
                            MaterialId::Steel,
                        );
                    }
                }
            }
        }

        // Main asphalt runway surface (bottom = -0.10, top = +0.18 -> clean 0.22 m gap above pier deck!)
        self.push_box(
            center + DVec3::new(0.0, 0.04, 0.0),
            DVec3::new(width, 0.28, length),
            yaw,
            [0.115, 0.12, 0.13, 1.0],
            0.78,
            0.0,
            MaterialId::Asphalt,
        );

        // Edge solid white lines (sit cleanly at y = +0.23, above asphalt top +0.18)
        for side in [-1.0, 1.0] {
            let off = right * (side * (width * 0.5 - 1.4));
            self.push_box(
                center + off + DVec3::new(0.0, 0.23, 0.0),
                DVec3::new(0.9, 0.04, length - 40.0),
                yaw,
                [0.92, 0.92, 0.90, 1.0],
                0.70,
                0.0,
                MaterialId::Marking,
            );
        }

        // Dashed centerline stripes
        let dash_step = 60.0;
        let dashes = ((length - 180.0) / dash_step) as i32;
        for i in (-dashes / 2)..=(dashes / 2) {
            let p = center + fwd * (i as f64 * dash_step) + DVec3::new(0.0, 0.235, 0.0);
            self.push_box(
                p,
                DVec3::new(0.9, 0.04, 30.0),
                yaw,
                [0.94, 0.94, 0.91, 1.0],
                0.70,
                0.0,
                MaterialId::Marking,
            );
        }

        // Red mandatory hold-short airport signage beside thresholds
        for end in [-1.0_f64, 1.0_f64] {
            let sp = center + fwd * (end * (length * 0.5 - 24.0)) - right * (end * (width * 0.5 + 9.0));
            self.push_box(
                sp + DVec3::new(0.0, 0.9, 0.0),
                DVec3::new(3.6, 1.1, 0.35),
                yaw,
                [0.82, 0.12, 0.10, 1.0],
                0.45,
                0.15,
                MaterialId::Painted,
            );
            self.lights.push(LightFixture {
                pos: sp + DVec3::new(0.0, 0.95, 0.0),
                color: [1.0, 0.22, 0.12],
                size: 0.45,
                emissive_strength: 2.6,
            });
        }

        // Threshold piano keys, aiming points & rubber touchdown-zone skid buildup at both ends
        for end in [-1.0_f64, 1.0_f64] {
            let end_pos = center + fwd * (end * (length * 0.5 - 32.0));
            for bar in -4..=4 {
                if bar == 0 {
                    continue;
                }
                let bp = end_pos + right * (bar as f64 * 4.5) + DVec3::new(0.0, 0.24, 0.0);
                self.push_box(
                    bp,
                    DVec3::new(2.2, 0.04, 34.0),
                    yaw,
                    [0.93, 0.93, 0.91, 1.0],
                    0.72,
                    0.0,
                    MaterialId::Marking,
                );
            }

            // Aiming point blocks (~300 m in from threshold)
            let aim = center + fwd * (end * (length * 0.5 - 305.0));
            for side in [-1.0, 1.0] {
                self.push_box(
                    aim + right * (side * 10.5) + DVec3::new(0.0, 0.24, 0.0),
                    DVec3::new(6.8, 0.04, 44.0),
                    yaw,
                    [0.90, 0.90, 0.87, 1.0],
                    0.74,
                    0.0,
                    MaterialId::Marking,
                );
            }

            // Crisp FAA-proportioned painted runway numerals ("13", "31", "04", "22") behind piano keys!
            let label = if end < 0.0 { num_near } else { num_far };
            let read_dir = -fwd * end; // reading direction for approaching pilot
            let read_right = DVec3::new(-read_dir.z, 0.0, read_dir.x);
            let read_yaw = read_dir.x.atan2(-read_dir.z).to_degrees();
            let num_center = center + fwd * (end * (length * 0.5 - 78.0)) + DVec3::new(0.0, 0.245, 0.0);
            self.push_runway_number(num_center, read_dir, read_right, read_yaw, label);

            // Touchdown zone (TDZ) paired bars (150 m, 450 m, 600 m from threshold)
            for tdz_dist in [150.0, 450.0, 600.0] {
                let tp = center + fwd * (end * (length * 0.5 - tdz_dist)) + DVec3::new(0.0, 0.24, 0.0);
                let bars = if tdz_dist < 200.0 { 3 } else { 2 };
                for side in [-1.0, 1.0] {
                    for b in 0..bars {
                        let lat = side * (9.5 + b as f64 * 3.1);
                        self.push_box(
                            tp + right * lat,
                            DVec3::new(1.7, 0.04, 22.0),
                            yaw,
                            [0.91, 0.91, 0.88, 1.0],
                            0.74,
                            0.0,
                            MaterialId::Marking,
                        );
                    }
                }
            }

            // Yellow blast-pad chevrons just outside each threshold
            for chev in 0..3 {
                let cp = center + fwd * (end * (length * 0.5 + 14.0 + chev as f64 * 14.0)) + DVec3::new(0.0, 0.22, 0.0);
                for side in [-1.0_f64, 1.0_f64] {
                    let yaw_c = yaw + side * 45.0 * end;
                    self.push_box(
                        cp + right * (side * 10.5),
                        DVec3::new(1.2, 0.04, 16.0),
                        yaw_c,
                        [0.94, 0.78, 0.14, 1.0],
                        0.76,
                        0.0,
                        MaterialId::Marking,
                    );
                }
            }

            // Touchdown zone rubber skid marks
            let tdz = center + fwd * (end * (length * 0.5 - 360.0));
            self.push_box(
                tdz + DVec3::new(0.0, 0.21, 0.0),
                DVec3::new(width * 0.58, 0.025, 320.0),
                yaw,
                [0.08, 0.08, 0.085, 1.0],
                0.88,
                0.0,
                MaterialId::Rubber,
            );

            // PAPI 4-light box (left side of approach end)
            let papi_base = center + fwd * (end * (length * 0.5 - 290.0)) - right * (end * (width * 0.5 + 16.0));
            for k in 0..4 {
                let p = papi_base - right * (end * (k as f64 * 6.5));
                let col = if k < 2 { [1.0, 0.18, 0.08] } else { [1.0, 0.97, 0.90] };
                self.lights.push(LightFixture {
                    pos: p + DVec3::new(0.0, 0.9, 0.0),
                    color: col,
                    size: 1.5,
                    emissive_strength: 6.5,
                });
            }
        }

        // Runway edge lights
        let edge_step = 62.0;
        let edge_count = (length / edge_step) as i32;
        for i in (-edge_count / 2)..=(edge_count / 2) {
            let along = i as f64 * edge_step;
            let is_caution = along.abs() > length * 0.5 - 500.0;
            let col = if is_caution {
                [1.0, 0.78, 0.22]
            } else {
                [1.0, 0.96, 0.86]
            };
            for side in [-1.0, 1.0] {
                let p = center + fwd * along + right * (side * (width * 0.5 + 2.6));
                self.lights.push(LightFixture {
                    pos: p + DVec3::new(0.0, 0.45, 0.0),
                    color: col,
                    size: 0.95,
                    emissive_strength: 4.5,
                });
            }
        }

        // Centerline recessed lights
        let cl_count = (length / 45.0) as i32;
        for i in (-cl_count / 2)..=(cl_count / 2) {
            let p = center + fwd * (i as f64 * 45.0);
            self.lights.push(LightFixture {
                pos: p + DVec3::new(0.0, 0.18, 0.0),
                color: [1.0, 0.97, 0.90],
                size: 0.65,
                emissive_strength: 3.6,
            });
        }

        // MALSR / ALSF-2 approach light trestle pier out over Flushing Bay (Runway 31 approach!)
        if add_malsr_far {
            let thresh31 = center + fwd * (length * 0.5);
            for step in 1..=14 {
                let dist = step as f64 * 52.0;
                let p = thresh31 + fwd * dist;
                // Steel trestle pier standing in water
                self.push_box(
                    DVec3::new(p.x, -3.2, p.z),
                    DVec3::new(3.8, 6.2, 1.8),
                    yaw,
                    [0.32, 0.34, 0.36, 1.0],
                    0.70,
                    0.4,
                    MaterialId::Steel,
                );
                let bar_w = if step == 6 { 18.0 } else { 4.2 };
                let lamps = if step == 6 { 7 } else { 3 };
                for j in 0..lamps {
                    let t = if lamps == 1 { 0.0 } else { j as f64 / (lamps - 1) as f64 - 0.5 };
                    let lp = p + right * (t * bar_w) + DVec3::new(0.0, 0.6, 0.0);
                    self.lights.push(LightFixture {
                        pos: lp,
                        color: [1.0, 0.94, 0.80],
                        size: if step == 6 { 1.4 } else { 1.15 },
                        emissive_strength: 6.2,
                    });
                }
            }
        }
    }

    fn push_runway_number(
        &mut self,
        center: DVec3,
        fwd: DVec3,
        right: DVec3,
        yaw_deg: f64,
        text: &str,
    ) {
        let chars: Vec<char> = text.chars().collect();
        let digit_w = 5.4;
        let digit_h = 16.5;
        let stroke = 1.65;
        let spacing = 7.4;
        let total_w = (chars.len().saturating_sub(1)) as f64 * spacing;

        for (i, ch) in chars.iter().enumerate() {
            let offset_r = i as f64 * spacing - total_w * 0.5;
            let base = center + right * offset_r;
            // Normalized segments (cx, cy, w, h) in [-0.5..0.5] x [-0.5..0.5] (+y = fwd)
            let segs: &[(f64, f64, f64, f64)] = match ch {
                '0' => &[
                    (0.0, 0.45, 1.0, 0.12),
                    (0.0, -0.45, 1.0, 0.12),
                    (-0.42, 0.0, 0.24, 1.0),
                    (0.42, 0.0, 0.24, 1.0),
                ],
                '1' => &[(0.05, 0.0, 0.28, 1.0)],
                '2' => &[
                    (0.0, 0.45, 1.0, 0.12),
                    (0.40, 0.22, 0.24, 0.48),
                    (0.0, 0.0, 1.0, 0.12),
                    (-0.40, -0.22, 0.24, 0.48),
                    (0.0, -0.45, 1.0, 0.12),
                ],
                '3' => &[
                    (0.0, 0.45, 1.0, 0.12),
                    (0.04, 0.0, 0.92, 0.12),
                    (0.0, -0.45, 1.0, 0.12),
                    (0.40, 0.0, 0.24, 1.0),
                ],
                '4' => &[
                    (-0.40, 0.22, 0.24, 0.54),
                    (0.0, 0.0, 1.0, 0.12),
                    (0.36, 0.0, 0.24, 1.0),
                ],
                _ => &[],
            };
            for &(cx, cy, sw, sh) in segs {
                let p = base + right * (cx * digit_w) + fwd * (cy * digit_h);
                let w_m = (sw * digit_w).max(stroke);
                let h_m = (sh * digit_h).max(stroke);
                self.push_box(
                    p,
                    DVec3::new(w_m, 0.02, h_m),
                    yaw_deg,
                    [0.95, 0.95, 0.92, 1.0],
                    0.72,
                    0.0,
                    MaterialId::Marking,
                );
            }
        }
    }

    fn add_taxiways_and_aprons(&mut self) {
        // Let the real 2K cloudless Esri satellite orthoimagery show all real taxiway fillets,
        // aprons, lead-in lines, and pavement markings unobstructed!
        // Keep only the crisp yellow guidance line, taxiway LEDs, and ramp floodlight masts.
        self.push_box(
            DVec3::new(-40.0, 0.04, 195.0),
            DVec3::new(1450.0, 0.02, 0.7),
            0.0,
            [0.95, 0.76, 0.14, 1.0],
            0.70,
            0.0,
            MaterialId::Marking,
        );
        // Real curved taxiway green centerline, blue edge & amber hold-short guard lights from KLGA_apt.dat
        for &(lx, lz, kind) in taxi_lights::TAXI_LIGHTS {
            let (color, size, strength) = match kind {
                1 => ([0.14, 0.44, 1.0], 0.62, 4.2),   // Blue taxiway edge
                2 => ([1.0, 0.68, 0.12], 0.68, 5.2),   // Amber runway hold-short guard
                _ => ([0.14, 0.96, 0.40], 0.48, 3.2),  // Green taxiway centerline
            };
            self.lights.push(LightFixture {
                pos: DVec3::new(lx as f64, 0.24, lz as f64),
                color,
                size,
                emissive_strength: strength,
            });
        }

        // Ramp floodlight masts around Terminal B & C
        for x in [-520.0, -340.0, -160.0, 60.0, 260.0, 480.0] {
            self.push_box(
                DVec3::new(x, 12.0, 355.0),
                DVec3::new(0.7, 24.0, 0.7),
                0.0,
                [0.45, 0.46, 0.48, 1.0],
                0.55,
                0.6,
                MaterialId::Steel,
            );
            self.lights.push(LightFixture {
                pos: DVec3::new(x, 24.5, 352.0),
                color: [1.0, 0.92, 0.76],
                size: 2.6,
                emissive_strength: 5.5,
            });
        }
    }

    fn add_terminals_and_skybridges(&mut self) {
        // The 5 Hero Sculpted KLGA landmark buildings (Terminal A rotunda, Terminal B headhouse +
        // dual concourses + open-deck parking garage + both arched glass skybridges, Terminal C
        // Delta hub + jetways, Central ATC Tower, and barrel-roofed West Hangars) are built cleanly
        // in `sim-render::meshes::build_klga_landmarks_mesh` with zero box overlap or z-fighting.
        // Here we register the exact pedestrian paths along both Terminal B skybridges!
        self.skybridge_paths.push((
            DVec3::new(87.6, 15.9, 335.1),
            DVec3::new(117.6, 15.9, 177.2),
        ));
        self.skybridge_paths.push((
            DVec3::new(285.8, 15.9, 420.1),
            DVec3::new(368.8, 15.9, 274.3),
        ));
    }

    fn add_atc_tower_and_hangars(&mut self) {
        // KLGA Central ATC Tower beacon light (sculpted tower + rotating radar in sim-render)
        self.lights.push(LightFixture {
            pos: DVec3::new(-9.2, 77.6, 347.2),
            color: [1.0, 0.14, 0.08],
            size: 1.6,
            emissive_strength: 9.5,
        });

        // High-mast apron floodlight tower blooms (matches `sim-render::ramp_dressing::FLOODLIGHT_MASTS`)
        let masts: &[(f64, f64)] = &[
            (12.0, 210.0), (52.0, 275.0), (162.0, 122.0), (218.0, 196.0),
            (315.0, 265.0), (385.0, 210.0), (495.0, 285.0), (535.0, 395.0),
            (668.0, 440.0), (790.0, 428.0), (935.0, 455.0), (1125.0, 560.0),
            (1025.0, 695.0), (-710.0, 115.0), (-625.0, 55.0), (-225.0, 285.0),
        ];
        for &(mx, mz) in masts {
            self.lights.push(LightFixture {
                pos: DVec3::new(mx, 22.8, mz),
                color: [0.92, 0.96, 1.0],
                size: 1.15,
                emissive_strength: 6.2,
            });
        }
    }

    fn add_grand_central_parkway(&mut self) {
        // 3D Grand Central Parkway ribbon, Jersey barriers, guardrails, sound walls, and Rikers Bridge
        // are built in `sim-render::roads`. Here we place warm blooming streetlight fixtures along them.
        let gcp_lamps = [
            (-1720.0, 1145.0), (-1420.0, 1075.0), (-1120.0, 1002.0), (-840.0, 902.0),
            (-560.0, 790.0), (-290.0, 650.0), (-40.0, 565.0), (220.0, 565.0),
            (480.0, 648.0), (720.0, 765.0), (940.0, 920.0), (1060.0, 1110.0),
        ];
        for (x, z) in gcp_lamps {
            self.lights.push(LightFixture {
                pos: DVec3::new(x, 10.6, z),
                color: [1.0, 0.84, 0.56],
                size: 1.15,
                emissive_strength: 5.5,
            });
        }
        // Rikers Island Bridge lamp posts across Bowery Bay / East River
        for i in 1..=10 {
            let t = i as f64 / 11.0;
            let x = -1525.9 + t * (-931.2 + 1525.9);
            let z = 165.0 + t * (-1237.9 - 165.0);
            let y = 0.6 + (t * std::f64::consts::PI).sin() * 8.2 + 8.0;
            self.lights.push(LightFixture {
                pos: DVec3::new(x, y, z),
                color: [1.0, 0.88, 0.68],
                size: 1.05,
                emissive_strength: 5.0,
            });
        }
    }

    fn add_rikers_and_queens(&mut self) {
        // Real extruded NYC Open Data Building Footprints (`5zhs-2jue`) are rendered directly
        // via `sim-render::extrude::append_nyc_footprints` — zero random boxes in Flushing Bay!
        // Citi Field stadium ring silhouette at its real WGS84 position (SE of Flushing Bay)
        self.push_box(
            DVec3::new(2370.0, 18.0, 2260.0),
            DVec3::new(210.0, 36.0, 190.0),
            20.0,
            [0.62, 0.52, 0.44, 1.0],
            0.68,
            0.18,
            MaterialId::TerminalFacade,
        );

        // Instanced multi-tier foliage lining Grand Central Parkway, Queens parks, and Rikers Island greenbelts!
        let mut seed = 9001u64;
        let mut next_f = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 40) as f64) / ((1u64 << 24) as f64)
        };
        let tree_clusters: &[(f64, f64, f64, usize)] = &[
            // Grand Central Parkway south embankment trees
            (-1150.0, 1080.0, 120.0, 10),
            (-650.0, 895.0, 120.0, 12),
            (-180.0, 695.0, 110.0, 12),
            (220.0, 625.0, 110.0, 10),
            (580.0, 745.0, 120.0, 12),
            // Rikers Island greenbelts
            (-1120.0, -1420.0, 160.0, 14),
            (-680.0, -1240.0, 160.0, 14),
            // Queens / East Elmhurst / Flushing park pockets
            (-1680.0, 560.0, 140.0, 10),
            (1820.0, 1920.0, 220.0, 16),
        ];
        for &(cx, cz, radius, count) in tree_clusters {
            for _ in 0..count {
                let ang = next_f() * std::f64::consts::TAU;
                let r = next_f().sqrt() * radius;
                let tx = cx + ang.cos() * r;
                let tz = cz + ang.sin() * r;
                let h = 6.5 + next_f() * 7.5;
                let crown = 4.2 + next_f() * 4.4;
                let g = (0.24 + next_f() * 0.14) as f32;
                // Trunk
                self.push_box(
                    DVec3::new(tx, h * 0.28, tz),
                    DVec3::new(0.85, h * 0.56, 0.85),
                    0.0,
                    [0.28, 0.21, 0.15, 1.0],
                    0.94,
                    0.0,
                    MaterialId::Grass,
                );
                // Lower canopy tier
                self.push_box(
                    DVec3::new(tx, h * 0.68, tz),
                    DVec3::new(crown, h * 0.42, crown),
                    next_f() * 90.0,
                    [g * 0.68, g, g * 0.54, 1.0],
                    0.90,
                    0.0,
                    MaterialId::Grass,
                );
                // Upper canopy crown
                self.push_box(
                    DVec3::new(tx, h * 0.96, tz),
                    DVec3::new(crown * 0.68, h * 0.34, crown * 0.68),
                    next_f() * 90.0,
                    [g * 0.78, (g * 1.12).min(0.45), g * 0.58, 1.0],
                    0.88,
                    0.0,
                    MaterialId::Grass,
                );
            }
        }
    }

    fn add_manhattan_skyline(&mut self) {
        nyc_skyline::populate_nyc_skyline(&mut self.boxes, &mut self.lights);
    }

    fn add_actor_paths(&mut self) {
        // Airside service vehicle loops along real Terminal B & C aprons
        self.apron_loops.push(WaypointLoop {
            speed_ms: 8.5,
            points: vec![
                DVec3::new(40.0, 0.0, 145.0),
                DVec3::new(340.0, 0.0, 180.0),
                DVec3::new(300.0, 0.0, 235.0),
                DVec3::new(25.0, 0.0, 195.0),
            ],
        });
        self.apron_loops.push(WaypointLoop {
            speed_ms: 6.2,
            points: vec![
                DVec3::new(460.0, 0.0, 155.0),
                DVec3::new(690.0, 0.0, 210.0),
                DVec3::new(660.0, 0.0, 260.0),
                DVec3::new(430.0, 0.0, 200.0),
            ],
        });

        // Curved Grand Central Parkway lanes hugging the exact 3D ribbon!
        self.parkway_westbound = WaypointLoop {
            speed_ms: 28.0,
            points: vec![
                DVec3::new(1085.7, 0.45, 1167.1),
                DVec3::new(889.7, 0.45, 863.4),
                DVec3::new(509.4, 0.45, 650.0),
                DVec3::new(152.1, 0.45, 541.0),
                DVec3::new(-216.7, 0.45, 602.0),
                DVec3::new(-608.5, 0.45, 805.0),
                DVec3::new(-1207.8, 0.45, 1018.0),
                DVec3::new(-1899.3, 0.45, 1179.0),
            ],
        };
        self.parkway_eastbound = WaypointLoop {
            speed_ms: 30.0,
            points: vec![
                DVec3::new(-1899.3, 0.45, 1192.0),
                DVec3::new(-1207.8, 0.45, 1031.0),
                DVec3::new(-608.5, 0.45, 818.0),
                DVec3::new(-216.7, 0.45, 615.0),
                DVec3::new(152.1, 0.45, 554.0),
                DVec3::new(509.4, 0.45, 663.0),
                DVec3::new(889.7, 0.45, 870.0),
                DVec3::new(1085.7, 0.45, 1174.0),
            ],
        };
    }
}
