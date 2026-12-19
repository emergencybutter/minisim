//! Dynamic airport actors: multi-part articulated ground service fleets, Grand Central Parkway
//! traffic (sedans, NYC yellow cabs, shuttle buses), ramp crew marshallers, and skybridge pedestrians.

use glam::DVec3;
use sim_airport::{BoxPart, KlgaScene, LightFixture, MaterialId, WaypointLoop};

#[derive(Clone, Copy, Debug)]
pub enum VehicleKind {
    PushbackTug,
    BaggageTrain,
    FuelTanker,
    CateringTruck,
    ArffFireTruck,
    OpsSuv,
    ShuttleBus,
    CivilianCar,
}

#[derive(Clone, Debug)]
pub struct MovingVehicle {
    pub kind: VehicleKind,
    pub loop_idx: usize,
    pub is_parkway_west: bool,
    pub is_parkway_east: bool,
    pub progress: f64,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Pedestrian {
    pub start: DVec3,
    pub end: DVec3,
    pub phase: f64,
    pub speed: f64,
    pub vest_color: [f32; 4],
    pub is_marshaller: bool,
}

pub struct ActorWorld {
    pub vehicles: Vec<MovingVehicle>,
    pub pedestrians: Vec<Pedestrian>,
}

impl ActorWorld {
    pub fn new(scene: &KlgaScene) -> Self {
        let mut vehicles = Vec::new();
        let mut pedestrians = Vec::new();

        // Rich airside ramp service fleet (Pushback tugs, fuel tankers, baggage trains, catering, ARFF, ops SUVs)
        let service_fleet = [
            (VehicleKind::PushbackTug, [0.95, 0.78, 0.14, 1.0]),
            (VehicleKind::FuelTanker, [0.92, 0.93, 0.95, 1.0]),
            (VehicleKind::BaggageTrain, [0.22, 0.46, 0.78, 1.0]),
            (VehicleKind::CateringTruck, [0.94, 0.94, 0.92, 1.0]),
            (VehicleKind::ArffFireTruck, [0.76, 0.92, 0.16, 1.0]), // Classic lime-yellow ARFF rig!
            (VehicleKind::OpsSuv, [0.96, 0.96, 0.92, 1.0]),
            (VehicleKind::PushbackTug, [0.92, 0.44, 0.12, 1.0]),
            (VehicleKind::BaggageTrain, [0.82, 0.84, 0.86, 1.0]),
        ];
        for (i, (kind, color)) in service_fleet.iter().enumerate() {
            vehicles.push(MovingVehicle {
                kind: *kind,
                loop_idx: i % scene.apron_loops.len(),
                is_parkway_west: false,
                is_parkway_east: false,
                progress: i as f64 / service_fleet.len() as f64,
                color: *color,
            });
        }

        // Grand Central Parkway civilian traffic (sedans, NYC yellow cabs, airport shuttle buses!)
        let car_palette = [
            [0.82, 0.84, 0.86, 1.0],
            [0.14, 0.16, 0.19, 1.0],
            [0.95, 0.76, 0.10, 1.0], // NYC yellow cab
            [0.68, 0.14, 0.14, 1.0],
            [0.18, 0.34, 0.56, 1.0],
            [0.42, 0.44, 0.46, 1.0],
        ];
        for i in 0..26 {
            let kind = if i % 9 == 0 {
                VehicleKind::ShuttleBus
            } else {
                VehicleKind::CivilianCar
            };
            let color = if matches!(kind, VehicleKind::ShuttleBus) {
                [0.92, 0.94, 0.96, 1.0]
            } else {
                car_palette[i % car_palette.len()]
            };
            vehicles.push(MovingVehicle {
                kind,
                loop_idx: 0,
                is_parkway_west: i % 2 == 0,
                is_parkway_east: i % 2 == 1,
                progress: i as f64 / 26.0,
                color,
            });
        }

        // Ramp crew marshaller directly ahead of the parked C172 on the real Terminal B apron!
        pedestrians.push(Pedestrian {
            start: DVec3::new(201.0, 0.0, 236.0),
            end: DVec3::new(201.0, 0.0, 236.0),
            phase: 0.0,
            speed: 0.0,
            vest_color: [0.84, 0.96, 0.16, 1.0],
            is_marshaller: true,
        });

        // Walking ramp crew on the real Terminal B / C aprons
        let crew_routes = [
            (DVec3::new(172.0, 0.0, 218.0), DVec3::new(212.0, 0.0, 256.0), [0.98, 0.52, 0.10, 1.0]),
            (DVec3::new(225.0, 0.0, 245.0), DVec3::new(260.0, 0.0, 275.0), [0.84, 0.96, 0.16, 1.0]),
            (DVec3::new(115.0, 0.0, 178.0), DVec3::new(165.0, 0.0, 184.0), [0.84, 0.96, 0.16, 1.0]),
            (DVec3::new(340.0, 0.0, 275.0), DVec3::new(395.0, 0.0, 295.0), [0.98, 0.52, 0.10, 1.0]),
        ];
        for (idx, (a, b, col)) in crew_routes.into_iter().enumerate() {
            pedestrians.push(Pedestrian {
                start: a,
                end: b,
                phase: idx as f64 * 0.27,
                speed: 0.11,
                vest_color: col,
                is_marshaller: false,
            });
        }

        // Travelers walking inside both Terminal B glass skybridges!
        for (idx, (a, b)) in scene.skybridge_paths.iter().enumerate() {
            for k in 0..8 {
                let off = (k as f64 - 3.5) * 1.4;
                pedestrians.push(Pedestrian {
                    start: *a + DVec3::new(off, 0.0, 0.0),
                    end: *b + DVec3::new(off, 0.0, 0.0),
                    phase: (k as f64 * 0.13 + idx as f64 * 0.4) % 1.0,
                    speed: 0.055 + (k % 3) as f64 * 0.012,
                    vest_color: [0.22 + (k % 4) as f32 * 0.16, 0.26, 0.36 + (k % 3) as f32 * 0.18, 1.0],
                    is_marshaller: false,
                });
            }
        }

        Self {
            vehicles,
            pedestrians,
        }
    }

    /// Emits multi-part articulated vehicle meshes, contact shadows, headlights, beacons & wands.
    pub fn emit_frame(
        &self,
        scene: &KlgaScene,
        time_s: f64,
        out_boxes: &mut Vec<BoxPart>,
        out_lights: &mut Vec<LightFixture>,
    ) {
        let tire_col = [0.09, 0.09, 0.10, 1.0];
        let glass_col = [0.14, 0.20, 0.26, 1.0];
        let steel_col = [0.68, 0.70, 0.74, 1.0];

        for v in &self.vehicles {
            let (loop_def, open_line): (&WaypointLoop, bool) = if v.is_parkway_west {
                (&scene.parkway_westbound, true)
            } else if v.is_parkway_east {
                (&scene.parkway_eastbound, true)
            } else {
                (&scene.apron_loops[v.loop_idx], false)
            };

            let (pos, yaw_deg) = sample_loop(loop_def, v.progress, time_s, open_line);
            let rad = yaw_deg.to_radians();
            let fwd = DVec3::new(rad.sin(), 0.0, -rad.cos());
            let right = DVec3::new(rad.cos(), 0.0, rad.sin());

            let (w, h, l) = match v.kind {
                VehicleKind::PushbackTug => (2.6, 1.45, 4.6),
                VehicleKind::BaggageTrain => (1.8, 1.4, 3.2),
                VehicleKind::FuelTanker => (2.7, 3.2, 10.6),
                VehicleKind::CateringTruck => (2.6, 3.4, 9.2),
                VehicleKind::ArffFireTruck => (2.9, 3.3, 10.4),
                VehicleKind::OpsSuv => (2.1, 1.85, 4.8),
                VehicleKind::ShuttleBus => (2.6, 3.0, 11.4),
                VehicleKind::CivilianCar => (1.9, 1.45, 4.5),
            };

            // Contact shadow quad
            out_boxes.push(BoxPart {
                center: DVec3::new(pos.x, pos.y + 0.03, pos.z),
                size: DVec3::new(w * 1.18, 0.02, l * 1.14),
                yaw_deg,
                color: [0.02, 0.02, 0.03, 0.45],
                roughness: 1.0,
                metallic: 0.0,
                material: MaterialId::Shadow,
            });

            // Multi-part vehicle body sculpting by type
            match v.kind {
                VehicleKind::FuelTanker => {
                    // Forward cab
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 3.8 + DVec3::new(0.0, 1.45, 0.0),
                        size: DVec3::new(2.5, 2.2, 2.4),
                        yaw_deg, color: [0.92, 0.93, 0.95, 1.0], roughness: 0.32, metallic: 0.25, material: MaterialId::Painted,
                    });
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 4.55 + DVec3::new(0.0, 1.85, 0.0),
                        size: DVec3::new(2.35, 0.85, 1.0),
                        yaw_deg, color: glass_col, roughness: 0.12, metallic: 0.6, material: MaterialId::GlassTerminal,
                    });
                    // Cylindrical fuel tank approximation (main + tapered top + stripe)
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.2 + DVec3::new(0.0, 1.85, 0.0),
                        size: DVec3::new(2.5, 2.0, 7.2),
                        yaw_deg, color: v.color, roughness: 0.28, metallic: 0.45, material: MaterialId::Steel,
                    });
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.2 + DVec3::new(0.0, 2.95, 0.0),
                        size: DVec3::new(1.75, 0.45, 7.0),
                        yaw_deg, color: steel_col, roughness: 0.32, metallic: 0.55, material: MaterialId::Steel,
                    });
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.2 + DVec3::new(0.0, 1.85, 0.0),
                        size: DVec3::new(2.56, 0.36, 6.2),
                        yaw_deg, color: [0.88, 0.22, 0.14, 1.0], roughness: 0.35, metallic: 0.2, material: MaterialId::Painted,
                    });
                }
                VehicleKind::CateringTruck => {
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 3.4 + DVec3::new(0.0, 1.35, 0.0),
                        size: DVec3::new(2.4, 2.0, 2.2),
                        yaw_deg, color: v.color, roughness: 0.36, metallic: 0.22, material: MaterialId::Painted,
                    });
                    // Raised scissor-lift box body
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.0 + DVec3::new(0.0, 2.45, 0.0),
                        size: DVec3::new(2.55, 2.6, 6.2),
                        yaw_deg, color: [0.95, 0.96, 0.97, 1.0], roughness: 0.40, metallic: 0.18, material: MaterialId::Painted,
                    });
                    // Dark scissor cross-frame underneath
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.0 + DVec3::new(0.0, 0.85, 0.0),
                        size: DVec3::new(1.4, 0.9, 3.6),
                        yaw_deg, color: tire_col, roughness: 0.65, metallic: 0.4, material: MaterialId::Steel,
                    });
                }
                VehicleKind::ArffFireTruck => {
                    out_boxes.push(BoxPart {
                        center: pos + DVec3::new(0.0, 1.75, 0.0),
                        size: DVec3::new(w, 2.4, l),
                        yaw_deg, color: v.color, roughness: 0.28, metallic: 0.25, material: MaterialId::Painted,
                    });
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 3.2 + DVec3::new(0.0, 2.3, 0.0),
                        size: DVec3::new(w * 0.9, 1.1, 2.8),
                        yaw_deg, color: glass_col, roughness: 0.10, metallic: 0.65, material: MaterialId::GlassTerminal,
                    });
                    // Roof water cannon turret
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 3.8 + DVec3::new(0.0, 3.25, 0.0),
                        size: DVec3::new(0.55, 0.55, 1.4),
                        yaw_deg, color: [0.85, 0.14, 0.10, 1.0], roughness: 0.4, metallic: 0.5, material: MaterialId::Steel,
                    });
                }
                VehicleKind::PushbackTug => {
                    out_boxes.push(BoxPart {
                        center: pos + DVec3::new(0.0, 0.72, 0.0),
                        size: DVec3::new(w, 1.1, l),
                        yaw_deg, color: v.color, roughness: 0.36, metallic: 0.28, material: MaterialId::Painted,
                    });
                    // Low towbarless cradle recess
                    out_boxes.push(BoxPart {
                        center: pos - fwd * 1.4 + DVec3::new(0.0, 0.45, 0.0),
                        size: DVec3::new(w * 0.78, 0.45, 1.6),
                        yaw_deg, color: tire_col, roughness: 0.7, metallic: 0.5, material: MaterialId::Steel,
                    });
                    out_boxes.push(BoxPart {
                        center: pos + fwd * 0.8 + DVec3::new(0.0, 1.45, 0.0),
                        size: DVec3::new(w * 0.72, 0.68, 1.6),
                        yaw_deg, color: glass_col, roughness: 0.12, metallic: 0.6, material: MaterialId::GlassTerminal,
                    });
                }
                VehicleKind::BaggageTrain => {
                    // Lead tug
                    out_boxes.push(BoxPart {
                        center: pos + DVec3::new(0.0, 0.72, 0.0),
                        size: DVec3::new(w, 1.1, l),
                        yaw_deg, color: v.color, roughness: 0.36, metallic: 0.25, material: MaterialId::Painted,
                    });
                    // 3 linked articulated baggage carts trailing smoothly along the loop!
                    for c_idx in 1..=3 {
                        let (cp, cyaw) = sample_loop(loop_def, v.progress, time_s - c_idx as f64 * 0.52, open_line);
                        out_boxes.push(BoxPart {
                            center: cp + DVec3::new(0.0, 0.78, 0.0),
                            size: DVec3::new(1.75, 1.25, 2.8),
                            yaw_deg: cyaw, color: [0.82, 0.84, 0.86, 1.0], roughness: 0.62, metallic: 0.25, material: MaterialId::Concrete,
                        });
                        // Stacked luggage tint
                        out_boxes.push(BoxPart {
                            center: cp + DVec3::new(0.0, 1.52, 0.0),
                            size: DVec3::new(1.35, 0.42, 1.9),
                            yaw_deg: cyaw, color: [0.32 + c_idx as f32 * 0.16, 0.24, 0.36, 1.0], roughness: 0.78, metallic: 0.05, material: MaterialId::Painted,
                        });
                    }
                }
                VehicleKind::ShuttleBus => {
                    out_boxes.push(BoxPart {
                        center: pos + DVec3::new(0.0, 1.55, 0.0),
                        size: DVec3::new(w, 2.5, l),
                        yaw_deg, color: v.color, roughness: 0.34, metallic: 0.22, material: MaterialId::Painted,
                    });
                    out_boxes.push(BoxPart {
                        center: pos + DVec3::new(0.0, 2.0, 0.0),
                        size: DVec3::new(w + 0.06, 0.85, l * 0.86),
                        yaw_deg, color: glass_col, roughness: 0.10, metallic: 0.65, material: MaterialId::GlassTerminal,
                    });
                }
                _ => {
                    // Civilian car / NYC yellow cab / Ops SUV
                    out_boxes.push(BoxPart {
                        center: DVec3::new(pos.x, pos.y + h * 0.52, pos.z),
                        size: DVec3::new(w, h * 0.78, l),
                        yaw_deg, color: v.color, roughness: 0.32, metallic: 0.28, material: MaterialId::Painted,
                    });
                    out_boxes.push(BoxPart {
                        center: DVec3::new(pos.x, pos.y + h * 1.02, pos.z) - fwd * (l * 0.08),
                        size: DVec3::new(w * 0.84, h * 0.46, l * 0.48),
                        yaw_deg, color: glass_col, roughness: 0.12, metallic: 0.62, material: MaterialId::GlassTerminal,
                    });
                }
            }

            // 4 dark wheels grounded on tarmac
            for sx in [-1.0_f64, 1.0_f64] {
                for sz in [-0.34_f64, 0.34_f64] {
                    out_boxes.push(BoxPart {
                        center: pos + right * (sx * (w * 0.48)) + fwd * (sz * l) + DVec3::new(0.0, 0.34, 0.0),
                        size: DVec3::new(0.32, 0.62, 0.62),
                        yaw_deg, color: tire_col, roughness: 0.88, metallic: 0.05, material: MaterialId::Rubber,
                    });
                }
            }

            // Headlights, taillights & subtle road-surface light pool!
            let hl = pos + fwd * (l * 0.52) + DVec3::new(0.0, 0.72, 0.0);
            let tl = pos - fwd * (l * 0.52) + DVec3::new(0.0, 0.78, 0.0);
            out_lights.push(LightFixture { pos: hl, color: [1.0, 0.96, 0.82], size: 0.58, emissive_strength: 3.8 });
            out_lights.push(LightFixture { pos: tl, color: [1.0, 0.14, 0.08], size: 0.48, emissive_strength: 3.0 });

            // Amber/red rotating beacons on airside service vehicles
            if !matches!(v.kind, VehicleKind::CivilianCar | VehicleKind::ShuttleBus) {
                let blink = ((time_s * 6.0 + v.progress * 20.0).sin() * 0.5 + 0.5) as f32;
                let bcol = if matches!(v.kind, VehicleKind::ArffFireTruck) {
                    [1.0, 0.18, 0.08]
                } else {
                    [1.0, 0.65, 0.08]
                };
                out_lights.push(LightFixture {
                    pos: DVec3::new(pos.x, pos.y + h + 0.75, pos.z),
                    color: bcol,
                    size: 0.46,
                    emissive_strength: 2.2 + blink * 5.8,
                });
            }
        }

        // VAT-skinned ramp crew contact shadows & marshaller glowing wands
        for p in &self.pedestrians {
            let (pos, yaw_deg, walk_phase) = if p.is_marshaller {
                (p.start, 212.0, time_s * 4.5)
            } else {
                let t_raw = (p.phase + time_s * p.speed) % 2.0;
                let (t, flip) = if t_raw <= 1.0 { (t_raw, 0.0) } else { (2.0 - t_raw, 180.0) };
                let pos = p.start.lerp(p.end, t);
                let dir = p.end - p.start;
                let yaw = dir.x.atan2(-dir.z).to_degrees() + flip;
                (pos, yaw, time_s * 6.2 + p.phase * 12.0)
            };

            let swing = (walk_phase.sin() * 0.18) as f64;
            let rad = yaw_deg.to_radians();
            let right = DVec3::new(rad.cos(), 0.0, rad.sin());

            out_boxes.push(BoxPart {
                center: DVec3::new(pos.x, pos.y + 0.025, pos.z),
                size: DVec3::new(0.85, 0.02, 0.85),
                yaw_deg,
                color: [0.02, 0.02, 0.03, 0.45],
                roughness: 1.0,
                metallic: 0.0,
                material: MaterialId::Shadow,
            });

            if p.is_marshaller {
                let wave = (time_s * 5.0).sin() * 0.28;
                for side in [-1.0, 1.0] {
                    let wp = DVec3::new(pos.x, pos.y + 1.88 + wave * side, pos.z) + right * (side * (0.48 + swing * 0.25));
                    out_lights.push(LightFixture {
                        pos: wp,
                        color: [1.0, 0.32, 0.06],
                        size: 0.26,
                        emissive_strength: 8.5,
                    });
                }
            }
        }
    }
}

fn sample_loop(loop_def: &WaypointLoop, start_progress: f64, time_s: f64, open_line: bool) -> (DVec3, f64) {
    let pts = &loop_def.points;
    let seg_count = if open_line { pts.len() - 1 } else { pts.len() };
    let mut total_len = 0.0;
    for i in 0..seg_count {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        total_len += (b - a).length();
    }
    let dist = ((start_progress * total_len + time_s * loop_def.speed_ms) % total_len + total_len) % total_len;
    let mut acc = 0.0;
    for i in 0..seg_count {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let seg_len = (b - a).length();
        if acc + seg_len >= dist {
            let t = (dist - acc) / seg_len.max(1e-5);
            let pos = a.lerp(b, t);
            let dir = b - a;
            let yaw = dir.x.atan2(-dir.z).to_degrees();
            return (pos, yaw);
        }
        acc += seg_len;
    }
    (pts[0], 0.0)
}
