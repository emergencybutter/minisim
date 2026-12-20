//! Real-world WGS84 Downtown Detroit & Windsor skyline + Detroit River bridges,
//! anchored to KDTW (`42.2124°N, -83.3534°W, 196.6 m`).

use glam::DVec3;
use sim_math::{GeoPoint, LocalOrigin};

use crate::{BoxPart, LightFixture, MaterialId};

const KDTW_LAT_DEG: f64 = 42.2124;
const KDTW_LON_DEG: f64 = -83.3534;
const KDTW_ELEV_M: f64 = 196.6;

struct DetLandmark {
    lat: f64,
    lon: f64,
    w: f64,
    d: f64,
    roof_h: f64,
    color: [f32; 4],
    kind: u8, // 0 = boxy/stepped, 1 = spire, 2 = RenCen cluster
}

const DETROIT_LANDMARKS: &[DetLandmark] = &[
    // GM Renaissance Center (Detroit Riverfront)
    DetLandmark { lat: 42.3289, lon: -83.0398, w: 46.0, d: 46.0, roof_h: 221.0, color: [0.34, 0.42, 0.50, 1.0], kind: 2 },
    // Hudson's Detroit Tower (209 m)
    DetLandmark { lat: 42.3338, lon: -83.0472, w: 42.0, d: 42.0, roof_h: 209.0, color: [0.44, 0.50, 0.58, 1.0], kind: 0 },
    // Ally Detroit Center (One Detroit Center)
    DetLandmark { lat: 42.3302, lon: -83.0445, w: 46.0, d: 40.0, roof_h: 189.0, color: [0.68, 0.62, 0.56, 1.0], kind: 1 },
    // Penobscot Building (172 m)
    DetLandmark { lat: 42.3304, lon: -83.0476, w: 44.0, d: 44.0, roof_h: 172.0, color: [0.74, 0.68, 0.58, 1.0], kind: 1 },
    // Comerica Tower / 150 West Jefferson
    DetLandmark { lat: 42.3292, lon: -83.0496, w: 44.0, d: 38.0, roof_h: 138.0, color: [0.56, 0.54, 0.52, 1.0], kind: 0 },
    // Guardian Building (Art Deco landmark)
    DetLandmark { lat: 42.3296, lon: -83.0462, w: 48.0, d: 28.0, roof_h: 151.0, color: [0.78, 0.54, 0.36, 1.0], kind: 0 },
    // Book Tower
    DetLandmark { lat: 42.3324, lon: -83.0504, w: 32.0, d: 32.0, roof_h: 145.0, color: [0.72, 0.67, 0.58, 1.0], kind: 0 },
    // First National Building / One Campus Martius
    DetLandmark { lat: 42.3318, lon: -83.0458, w: 62.0, d: 48.0, roof_h: 112.0, color: [0.58, 0.62, 0.68, 1.0], kind: 0 },
    // DTE Energy Plaza / MGM Grand Detroit
    DetLandmark { lat: 42.3338, lon: -83.0598, w: 58.0, d: 42.0, roof_h: 98.0, color: [0.52, 0.56, 0.62, 1.0], kind: 0 },
    // Fisher Building (New Center)
    DetLandmark { lat: 42.3692, lon: -83.0768, w: 56.0, d: 36.0, roof_h: 135.0, color: [0.76, 0.72, 0.64, 1.0], kind: 1 },
    // Caesars Windsor (across the Detroit River in Canada)
    DetLandmark { lat: 42.3204, lon: -83.0358, w: 48.0, d: 32.0, roof_h: 112.0, color: [0.48, 0.54, 0.62, 1.0], kind: 0 },
    DetLandmark { lat: 42.3186, lon: -83.0398, w: 38.0, d: 34.0, roof_h: 94.0, color: [0.52, 0.58, 0.64, 1.0], kind: 0 },
    DetLandmark { lat: 42.3198, lon: -83.0315, w: 36.0, d: 34.0, roof_h: 82.0, color: [0.56, 0.60, 0.66, 1.0], kind: 0 },
];

pub fn build_detroit_skyline(boxes: &mut Vec<BoxPart>, lights: &mut Vec<LightFixture>) {
    let origin = LocalOrigin::new(GeoPoint {
        lat_deg: KDTW_LAT_DEG,
        lon_deg: KDTW_LON_DEG,
        alt_m: KDTW_ELEV_M,
    });
    let base_y = -4.5;

    let mut push = |center: DVec3, size: DVec3, yaw: f64, color: [f32; 4], mat: MaterialId| {
        boxes.push(BoxPart {
            center,
            size,
            yaw_deg: yaw,
            color,
            roughness: if mat == MaterialId::Steel { 0.35 } else { 0.52 },
            metallic: if mat == MaterialId::Steel { 0.72 } else { 0.14 },
            material: mat,
        });
    };

    for lm in DETROIT_LANDMARKS {
        let p = origin.geo_to_local(GeoPoint {
            lat_deg: lm.lat,
            lon_deg: lm.lon,
            alt_m: KDTW_ELEV_M,
        });
        match lm.kind {
            2 => {
                // Iconic GM Renaissance Center central tower + 4 flanking towers
                push(
                    DVec3::new(p.x, base_y + lm.roof_h * 0.5, p.z),
                    DVec3::new(lm.w, lm.roof_h, lm.d),
                    30.0,
                    lm.color,
                    MaterialId::Skyscraper,
                );
                let ring_r = 56.0;
                for i in 0..4 {
                    let ang = (i as f64) * std::f64::consts::FRAC_PI_2 + 0.52;
                    let ox = p.x + ang.cos() * ring_r;
                    let oz = p.z + ang.sin() * ring_r;
                    push(
                        DVec3::new(ox, base_y + 79.5, oz),
                        DVec3::new(32.0, 159.0, 32.0),
                        30.0,
                        [0.36, 0.44, 0.52, 1.0],
                        MaterialId::Skyscraper,
                    );
                }
                lights.push(LightFixture {
                    pos: DVec3::new(p.x, base_y + lm.roof_h + 6.0, p.z),
                    color: [1.0, 0.14, 0.08],
                    size: 2.8,
                    emissive_strength: 10.0,
                });
            }
            1 => {
                let h1 = lm.roof_h * 0.78;
                let h2 = lm.roof_h * 0.22;
                push(
                    DVec3::new(p.x, base_y + h1 * 0.5, p.z),
                    DVec3::new(lm.w, h1, lm.d),
                    30.0,
                    lm.color,
                    MaterialId::Skyscraper,
                );
                push(
                    DVec3::new(p.x, base_y + h1 + h2 * 0.5, p.z),
                    DVec3::new(lm.w * 0.62, h2, lm.d * 0.62),
                    30.0,
                    lm.color,
                    MaterialId::Skyscraper,
                );
                push(
                    DVec3::new(p.x, base_y + lm.roof_h + 18.0, p.z),
                    DVec3::new(4.2, 36.0, 4.2),
                    0.0,
                    [0.86, 0.88, 0.92, 1.0],
                    MaterialId::Steel,
                );
                lights.push(LightFixture {
                    pos: DVec3::new(p.x, base_y + lm.roof_h + 38.0, p.z),
                    color: [1.0, 0.14, 0.08],
                    size: 2.6,
                    emissive_strength: 9.5,
                });
            }
            _ => {
                push(
                    DVec3::new(p.x, base_y + lm.roof_h * 0.5, p.z),
                    DVec3::new(lm.w, lm.roof_h, lm.d),
                    30.0,
                    lm.color,
                    MaterialId::Skyscraper,
                );
            }
        }
    }

    // Contextual downtown Detroit, Midtown, Corktown & Windsor infill towers (deterministic LCG)
    let mut seed: u64 = 0xD372_0170_CAFE_BABEu64;
    let mut next_f = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    // Dense Downtown Detroit / Greektown / Campus Martius core (85 blocks)
    for _ in 0..85 {
        let lat = 42.326 + next_f() * 0.020;
        let lon = -83.064 + next_f() * 0.028;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: KDTW_ELEV_M });
        let w = 24.0 + next_f() * 38.0;
        let d = 24.0 + next_f() * 38.0;
        let h = 24.0 + next_f().powf(1.55) * 102.0;
        let c = (0.36 + next_f() * 0.28) as f32;
        push(
            DVec3::new(p.x, base_y + h * 0.5, p.z),
            DVec3::new(w, h, d),
            30.0,
            [c, c * 1.03, c * 1.08, 1.0],
            MaterialId::Skyscraper,
        );
    }
    // Midtown / Woodward Corridor / Corktown low-to-mid-rise fabric (40 blocks)
    for _ in 0..40 {
        let lat = 42.342 + next_f() * 0.028;
        let lon = -83.080 + next_f() * 0.032;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: KDTW_ELEV_M });
        let w = 28.0 + next_f() * 42.0;
        let d = 24.0 + next_f() * 36.0;
        let h = 18.0 + next_f().powf(1.7) * 62.0;
        let c = (0.42 + next_f() * 0.22) as f32;
        push(
            DVec3::new(p.x, base_y + h * 0.5, p.z),
            DVec3::new(w, h, d),
            30.0,
            [c, c * 1.01, c * 1.04, 1.0],
            MaterialId::TerminalFacade,
        );
    }
    // Windsor waterfront & downtown across the Detroit River (28 blocks)
    for _ in 0..28 {
        let lat = 42.313 + next_f() * 0.008;
        let lon = -83.050 + next_f() * 0.026;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: KDTW_ELEV_M });
        let w = 24.0 + next_f() * 32.0;
        let d = 22.0 + next_f() * 30.0;
        let h = 22.0 + next_f().powf(1.5) * 68.0;
        let c = (0.40 + next_f() * 0.24) as f32;
        push(
            DVec3::new(p.x, base_y + h * 0.5, p.z),
            DVec3::new(w, h, d),
            24.0,
            [c, c * 1.02, c * 1.07, 1.0],
            MaterialId::Skyscraper,
        );
    }

    // Ambassador Bridge (Detroit <-> Windsor suspension bridge)
    let amb = origin.geo_to_local(GeoPoint { lat_deg: 42.3118, lon_deg: -83.0744, alt_m: KDTW_ELEV_M });
    push(DVec3::new(amb.x, 28.0, amb.z), DVec3::new(28.0, 4.5, 980.0), 34.0, [0.46, 0.48, 0.52, 1.0], MaterialId::Concrete);
    for off in [-285.0_f64, 285.0_f64] {
        let rad = (34.0_f64).to_radians();
        let tx = amb.x + off * rad.sin();
        let tz = amb.z + off * rad.cos();
        push(DVec3::new(tx, 52.0, tz), DVec3::new(34.0, 118.0, 12.0), 34.0, [0.60, 0.62, 0.65, 1.0], MaterialId::Steel);
        lights.push(LightFixture {
            pos: DVec3::new(tx, 114.0, tz),
            color: [1.0, 0.16, 0.08],
            size: 2.2,
            emissive_strength: 9.0,
        });
    }

    // Gordie Howe International Bridge (twin 220 m cable-stayed pylons)
    let ghb = origin.geo_to_local(GeoPoint { lat_deg: 42.2882, lon_deg: -83.0972, alt_m: KDTW_ELEV_M });
    push(DVec3::new(ghb.x, 34.0, ghb.z), DVec3::new(36.0, 5.2, 1250.0), 42.0, [0.54, 0.56, 0.60, 1.0], MaterialId::Concrete);
    for off in [-425.0_f64, 425.0_f64] {
        let rad = (42.0_f64).to_radians();
        let tx = ghb.x + off * rad.sin();
        let tz = ghb.z + off * rad.cos();
        push(DVec3::new(tx, 104.0, tz), DVec3::new(22.0, 220.0, 14.0), 42.0, [0.84, 0.85, 0.88, 1.0], MaterialId::Concrete);
        lights.push(LightFixture {
            pos: DVec3::new(tx, 218.0, tz),
            color: [1.0, 0.16, 0.08],
            size: 2.8,
            emissive_strength: 10.5,
        });
    }
}
