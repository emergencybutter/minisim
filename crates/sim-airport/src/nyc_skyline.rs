//! Real-world WGS84 New York City skyline (Midtown, Hudson Yards, Lower Manhattan, Long Island City).
//!
//! Uses exact real-world lat/lon coordinates and CTBUH heights converted directly through
//! `sim_math::LocalOrigin::klga().geo_to_local(...)` so every tower sits at its true bearing
//! and distance across the East River from KLGA.

use glam::DVec3;
use sim_math::{GeoPoint, LocalOrigin};

use crate::{BoxPart, LightFixture, MaterialId};

/// Manhattan street grid rotation (degrees clockwise from North).
const MANHATTAN_GRID_YAW: f64 = 29.0;

#[derive(Clone, Copy)]
struct Landmark {
    lat: f64,
    lon: f64,
    w: f64,
    d: f64,
    roof_h: f64,
    spire_h: f64,
    color: [f32; 4],
    kind: LandmarkKind,
}

#[derive(Clone, Copy)]
enum LandmarkKind {
    EmpireState,
    OneWtc,
    Chrysler,
    CitiSlant,
    Stepped,
    GlassBox,
}

const LANDMARKS: &[Landmark] = &[
    // --- Iconic Supertalls (exact WGS84 lat/lon & heights in meters) ---
    Landmark {
        lat: 40.7127, lon: -74.0134, w: 62.0, d: 62.0, roof_h: 417.0, spire_h: 541.0,
        color: [0.46, 0.56, 0.68, 1.0], kind: LandmarkKind::OneWtc,
    },
    Landmark {
        lat: 40.7484, lon: -73.9857, w: 62.0, d: 98.0, roof_h: 381.0, spire_h: 443.0,
        color: [0.58, 0.56, 0.52, 1.0], kind: LandmarkKind::EmpireState,
    },
    Landmark {
        lat: 40.7516, lon: -73.9755, w: 48.0, d: 48.0, roof_h: 282.0, spire_h: 319.0,
        color: [0.64, 0.62, 0.58, 1.0], kind: LandmarkKind::Chrysler,
    },
    Landmark {
        lat: 40.7663, lon: -73.9810, w: 50.0, d: 52.0, roof_h: 472.0, spire_h: 472.0,
        color: [0.42, 0.52, 0.64, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7649, lon: -73.9776, w: 22.0, d: 28.0, roof_h: 435.0, spire_h: 435.0,
        color: [0.56, 0.52, 0.46, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7530, lon: -73.9785, w: 56.0, d: 56.0, roof_h: 397.0, spire_h: 427.0,
        color: [0.48, 0.58, 0.68, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7616, lon: -73.9718, w: 29.0, d: 29.0, roof_h: 426.0, spire_h: 426.0,
        color: [0.70, 0.69, 0.66, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7558, lon: -73.9752, w: 58.0, d: 52.0, roof_h: 423.0, spire_h: 423.0,
        color: [0.36, 0.34, 0.33, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7538, lon: -74.0011, w: 54.0, d: 54.0, roof_h: 387.0, spire_h: 387.0,
        color: [0.40, 0.50, 0.62, 1.0], kind: LandmarkKind::CitiSlant,
    },
    Landmark {
        lat: 40.7556, lon: -73.9849, w: 52.0, d: 52.0, roof_h: 288.0, spire_h: 366.0,
        color: [0.48, 0.56, 0.62, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7585, lon: -73.9690, w: 48.0, d: 48.0, roof_h: 279.0, spire_h: 279.0,
        color: [0.74, 0.76, 0.78, 1.0], kind: LandmarkKind::CitiSlant,
    },
    Landmark {
        lat: 40.7536, lon: -73.9765, w: 80.0, d: 42.0, roof_h: 246.0, spire_h: 246.0,
        color: [0.62, 0.60, 0.56, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7587, lon: -73.9787, w: 48.0, d: 64.0, roof_h: 259.0, spire_h: 259.0,
        color: [0.64, 0.62, 0.58, 1.0], kind: LandmarkKind::Stepped,
    },
    // Hudson Yards cluster
    Landmark {
        lat: 40.7549, lon: -74.0005, w: 52.0, d: 46.0, roof_h: 308.0, spire_h: 308.0,
        color: [0.48, 0.56, 0.66, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7518, lon: -73.9985, w: 52.0, d: 48.0, roof_h: 304.0, spire_h: 304.0,
        color: [0.42, 0.52, 0.64, 1.0], kind: LandmarkKind::GlassBox,
    },
    // Billionaires' Row / Midtown West
    Landmark {
        lat: 40.7651, lon: -73.9794, w: 38.0, d: 38.0, roof_h: 306.0, spire_h: 306.0,
        color: [0.44, 0.52, 0.64, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7600, lon: -73.9800, w: 46.0, d: 46.0, roof_h: 245.0, spire_h: 245.0,
        color: [0.50, 0.56, 0.64, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7545, lon: -73.9968, w: 46.0, d: 46.0, roof_h: 325.0, spire_h: 325.0,
        color: [0.40, 0.48, 0.58, 1.0], kind: LandmarkKind::GlassBox,
    },
    // Lower Manhattan extras
    Landmark {
        lat: 40.7105, lon: -74.0112, w: 48.0, d: 48.0, roof_h: 329.0, spire_h: 329.0,
        color: [0.44, 0.52, 0.62, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7069, lon: -74.0096, w: 42.0, d: 42.0, roof_h: 283.0, spire_h: 283.0,
        color: [0.58, 0.56, 0.50, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7124, lon: -74.0083, w: 44.0, d: 44.0, roof_h: 241.0, spire_h: 241.0,
        color: [0.72, 0.70, 0.66, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7110, lon: -74.0055, w: 38.0, d: 38.0, roof_h: 265.0, spire_h: 265.0,
        color: [0.52, 0.58, 0.64, 1.0], kind: LandmarkKind::GlassBox,
    },
    // Long Island City (Queens) waterfront skyline — prominent just west of KLGA!
    Landmark {
        lat: 40.7473, lon: -73.9438, w: 40.0, d: 40.0, roof_h: 237.0, spire_h: 237.0,
        color: [0.46, 0.56, 0.66, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7471, lon: -73.9442, w: 38.0, d: 38.0, roof_h: 201.0, spire_h: 201.0,
        color: [0.50, 0.60, 0.70, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7495, lon: -73.9408, w: 36.0, d: 36.0, roof_h: 230.0, spire_h: 230.0,
        color: [0.52, 0.58, 0.66, 1.0], kind: LandmarkKind::Stepped,
    },
    Landmark {
        lat: 40.7508, lon: -73.9392, w: 38.0, d: 38.0, roof_h: 196.0, spire_h: 196.0,
        color: [0.46, 0.54, 0.64, 1.0], kind: LandmarkKind::GlassBox,
    },
    Landmark {
        lat: 40.7458, lon: -73.9492, w: 34.0, d: 34.0, roof_h: 185.0, spire_h: 185.0,
        color: [0.54, 0.60, 0.68, 1.0], kind: LandmarkKind::GlassBox,
    },
];

pub fn populate_nyc_skyline(boxes: &mut Vec<BoxPart>, lights: &mut Vec<LightFixture>) {
    let origin = LocalOrigin::klga();

    let mut push = |center: DVec3, size: DVec3, yaw: f64, color: [f32; 4], mat: MaterialId| {
        boxes.push(BoxPart {
            center,
            size,
            yaw_deg: yaw,
            color,
            roughness: 0.28,
            metallic: 0.52,
            material: mat,
        });
    };

    // 1. Place every real iconic landmark at its exact WGS84 position!
    for lm in LANDMARKS {
        let p = origin.geo_to_local(GeoPoint {
            lat_deg: lm.lat,
            lon_deg: lm.lon,
            alt_m: 0.0,
        });
        let base_y = -6.0;

        match lm.kind {
            LandmarkKind::EmpireState => {
                // Classic Art Deco setbacks + crown + mast spire
                let h1 = lm.roof_h * 0.42;
                let h2 = lm.roof_h * 0.36;
                let h3 = lm.roof_h * 0.22;
                push(DVec3::new(p.x, base_y + h1 * 0.5, p.z), DVec3::new(lm.w, h1, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + h1 + h2 * 0.5, p.z), DVec3::new(lm.w * 0.72, h2, lm.d * 0.68), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + h1 + h2 + h3 * 0.5, p.z), DVec3::new(lm.w * 0.44, h3, lm.d * 0.44), MANHATTAN_GRID_YAW, [0.70, 0.68, 0.62, 1.0], MaterialId::Skyscraper);
                let mast_h = lm.spire_h - lm.roof_h;
                push(DVec3::new(p.x, base_y + lm.roof_h + mast_h * 0.5, p.z), DVec3::new(6.0, mast_h, 6.0), MANHATTAN_GRID_YAW, [0.88, 0.88, 0.90, 1.0], MaterialId::Steel);
            }
            LandmarkKind::OneWtc => {
                // Tapered chamfered glass tower + iconic needle spire
                let h1 = lm.roof_h * 0.55;
                let h2 = lm.roof_h * 0.45;
                push(DVec3::new(p.x, base_y + h1 * 0.5, p.z), DVec3::new(lm.w, h1, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + h1 + h2 * 0.5, p.z), DVec3::new(lm.w * 0.78, h2, lm.d * 0.78), MANHATTAN_GRID_YAW + 45.0, [0.54, 0.64, 0.76, 1.0], MaterialId::Skyscraper);
                let mast_h = lm.spire_h - lm.roof_h;
                push(DVec3::new(p.x, base_y + lm.roof_h + mast_h * 0.5, p.z), DVec3::new(4.8, mast_h, 4.8), 0.0, [0.90, 0.92, 0.95, 1.0], MaterialId::Steel);
            }
            LandmarkKind::Chrysler => {
                // Iconic silver Art Deco terraced crown + spire
                push(DVec3::new(p.x, base_y + lm.roof_h * 0.45, p.z), DVec3::new(lm.w, lm.roof_h * 0.90, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + lm.roof_h * 0.95, p.z), DVec3::new(lm.w * 0.62, lm.roof_h * 0.14, lm.d * 0.62), MANHATTAN_GRID_YAW, [0.84, 0.86, 0.90, 1.0], MaterialId::Steel);
                let mast_h = lm.spire_h - lm.roof_h + 18.0;
                push(DVec3::new(p.x, base_y + lm.roof_h + mast_h * 0.5 - 6.0, p.z), DVec3::new(4.2, mast_h, 4.2), 0.0, [0.92, 0.94, 0.96, 1.0], MaterialId::Steel);
            }
            LandmarkKind::CitiSlant => {
                push(DVec3::new(p.x, base_y + lm.roof_h * 0.46, p.z), DVec3::new(lm.w, lm.roof_h * 0.92, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + lm.roof_h * 0.94, p.z), DVec3::new(lm.w * 0.86, lm.roof_h * 0.14, lm.d * 0.56), MANHATTAN_GRID_YAW, [0.80, 0.84, 0.88, 1.0], MaterialId::Steel);
            }
            LandmarkKind::Stepped => {
                let h1 = lm.roof_h * 0.62;
                let h2 = lm.roof_h * 0.38;
                push(DVec3::new(p.x, base_y + h1 * 0.5, p.z), DVec3::new(lm.w, h1, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                push(DVec3::new(p.x, base_y + h1 + h2 * 0.5, p.z), DVec3::new(lm.w * 0.72, h2, lm.d * 0.72), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
                if lm.spire_h > lm.roof_h + 5.0 {
                    let mast_h = lm.spire_h - lm.roof_h;
                    push(DVec3::new(p.x, base_y + lm.roof_h + mast_h * 0.5, p.z), DVec3::new(4.2, mast_h, 4.2), 0.0, [0.88, 0.90, 0.94, 1.0], MaterialId::Steel);
                }
            }
            LandmarkKind::GlassBox => {
                push(DVec3::new(p.x, base_y + lm.roof_h * 0.5, p.z), DVec3::new(lm.w, lm.roof_h, lm.d), MANHATTAN_GRID_YAW, lm.color, MaterialId::Skyscraper);
            }
        }

        // FAA red aviation obstruction beacon on every supertall!
        if lm.spire_h > 220.0 {
            lights.push(LightFixture {
                pos: DVec3::new(p.x, base_y + lm.spire_h + 4.0, p.z),
                color: [1.0, 0.14, 0.08],
                size: 8.5,
                emissive_strength: 10.5,
            });
        }
    }

    // 2. Dense Manhattan & LIC contextual high-rise massing aligned strictly to real lat/lon bounds
    let mut seed = 0x5EED_CAFE_1234_u64;
    let mut next_f = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 40) as f64) / ((1u64 << 24) as f64)
    };

    // Midtown density band (40.742..40.768, -74.000..-73.968)
    for _ in 0..85 {
        let lat = 40.742 + next_f() * 0.026;
        let lon = -74.000 + next_f() * 0.032;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: 0.0 });
        let w = 32.0 + next_f() * 44.0;
        let d = 32.0 + next_f() * 44.0;
        let h = 80.0 + next_f().powf(1.6) * 185.0;
        let c = (0.34 + next_f() * 0.24) as f32;
        push(
            DVec3::new(p.x, h * 0.5 - 6.0, p.z),
            DVec3::new(w, h, d),
            MANHATTAN_GRID_YAW,
            [c, c * 1.06, c * 1.18, 1.0],
            MaterialId::Skyscraper,
        );
    }

    // Lower Manhattan / Financial District density band (40.703..40.718, -74.016..-74.002)
    for _ in 0..38 {
        let lat = 40.703 + next_f() * 0.015;
        let lon = -74.016 + next_f() * 0.014;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: 0.0 });
        let w = 34.0 + next_f() * 42.0;
        let d = 34.0 + next_f() * 42.0;
        let h = 85.0 + next_f().powf(1.5) * 175.0;
        let c = (0.34 + next_f() * 0.22) as f32;
        push(
            DVec3::new(p.x, h * 0.5 - 6.0, p.z),
            DVec3::new(w, h, d),
            MANHATTAN_GRID_YAW,
            [c, c * 1.04, c * 1.16, 1.0],
            MaterialId::Skyscraper,
        );
    }

    // Long Island City (Queens) high-rise band (40.742..40.756, -73.954..-73.936)
    for _ in 0..32 {
        let lat = 40.742 + next_f() * 0.015;
        let lon = -73.954 + next_f() * 0.020;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: 0.0 });
        let w = 28.0 + next_f() * 34.0;
        let d = 28.0 + next_f() * 34.0;
        let h = 55.0 + next_f().powf(1.4) * 140.0;
        let c = (0.40 + next_f() * 0.20) as f32;
        push(
            DVec3::new(p.x, h * 0.5 - 6.0, p.z),
            DVec3::new(w, h, d),
            MANHATTAN_GRID_YAW,
            [c, c * 1.06, c * 1.18, 1.0],
            MaterialId::Skyscraper,
        );
    }

    // Grounded Manhattan Island landmass + Queens/LIC waterfront slabs so zero towers ever float!
    let mid_land = origin.geo_to_local(GeoPoint { lat_deg: 40.756, lon_deg: -73.982, alt_m: 0.0 });
    push(
        DVec3::new(mid_land.x, -3.2, mid_land.z),
        DVec3::new(2600.0, 6.2, 6200.0),
        MANHATTAN_GRID_YAW,
        [0.24, 0.25, 0.27, 1.0],
        MaterialId::Concrete,
    );
    let fidi_land = origin.geo_to_local(GeoPoint { lat_deg: 40.710, lon_deg: -74.008, alt_m: 0.0 });
    push(
        DVec3::new(fidi_land.x, -3.2, fidi_land.z),
        DVec3::new(2100.0, 6.2, 3400.0),
        MANHATTAN_GRID_YAW,
        [0.23, 0.24, 0.26, 1.0],
        MaterialId::Concrete,
    );
    let lic_land = origin.geo_to_local(GeoPoint { lat_deg: 40.750, lon_deg: -73.944, alt_m: 0.0 });
    push(
        DVec3::new(lic_land.x, -3.4, lic_land.z),
        DVec3::new(2600.0, 6.0, 4400.0),
        MANHATTAN_GRID_YAW,
        [0.26, 0.28, 0.27, 1.0],
        MaterialId::Grass,
    );

    // Extra dense Midtown/Hudson Yards/East Side low-to-mid-rise infill base
    for _ in 0..45 {
        let lat = 40.735 + next_f() * 0.036;
        let lon = -74.006 + next_f() * 0.034;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: 0.0 });
        let w = 42.0 + next_f() * 52.0;
        let d = 42.0 + next_f() * 52.0;
        let h = 48.0 + next_f().powf(1.3) * 105.0;
        let c = (0.36 + next_f() * 0.20) as f32;
        push(
            DVec3::new(p.x, h * 0.5 - 6.0, p.z),
            DVec3::new(w, h, d),
            MANHATTAN_GRID_YAW,
            [c, c * 1.05, c * 1.14, 1.0],
            MaterialId::Skyscraper,
        );
    }
}
