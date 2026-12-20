//! Real-world WGS84 Downtown Boston, Back Bay & Seaport skyline across Boston Harbor,
//! anchored to KBOS (`42.3656°N, -71.0096°W, 6.1 m`).

use glam::DVec3;
use sim_math::{GeoPoint, LocalOrigin};

use crate::{BoxPart, LightFixture, MaterialId};

const KBOS_LAT_DEG: f64 = 42.3656;
const KBOS_LON_DEG: f64 = -71.0096;
const KBOS_ELEV_M: f64 = 6.1;

struct BosLandmark {
    lat: f64,
    lon: f64,
    w: f64,
    d: f64,
    h: f64,
    color: [f32; 4],
    spire: bool,
}

const BOSTON_LANDMARKS: &[BosLandmark] = &[
    // 200 Clarendon (John Hancock Tower)
    BosLandmark { lat: 42.3493, lon: -71.0753, w: 34.0, d: 78.0, h: 241.0, color: [0.34, 0.48, 0.62, 1.0], spire: false },
    // Prudential Tower
    BosLandmark { lat: 42.3472, lon: -71.0825, w: 48.0, d: 48.0, h: 228.0, color: [0.58, 0.64, 0.70, 1.0], spire: true },
    // One Dalton (Four Seasons)
    BosLandmark { lat: 42.3458, lon: -71.0842, w: 42.0, d: 42.0, h: 226.0, color: [0.46, 0.54, 0.62, 1.0], spire: false },
    // Millennium Tower
    BosLandmark { lat: 42.3556, lon: -71.0596, w: 40.0, d: 40.0, h: 209.0, color: [0.48, 0.56, 0.64, 1.0], spire: false },
    // Winthrop Center
    BosLandmark { lat: 42.3554, lon: -71.0574, w: 48.0, d: 38.0, h: 211.0, color: [0.52, 0.58, 0.66, 1.0], spire: false },
    // Federal Reserve Bank of Boston
    BosLandmark { lat: 42.3524, lon: -71.0542, w: 58.0, d: 28.0, h: 187.0, color: [0.68, 0.70, 0.72, 1.0], spire: false },
    // One International Place
    BosLandmark { lat: 42.3558, lon: -71.0522, w: 46.0, d: 46.0, h: 183.0, color: [0.74, 0.68, 0.62, 1.0], spire: false },
    // One Financial Center
    BosLandmark { lat: 42.3527, lon: -71.0558, w: 44.0, d: 44.0, h: 180.0, color: [0.62, 0.66, 0.70, 1.0], spire: false },
    // One Boston Place
    BosLandmark { lat: 42.3586, lon: -71.0580, w: 42.0, d: 42.0, h: 183.0, color: [0.44, 0.48, 0.52, 1.0], spire: false },
    // Custom House Tower (historic Boston landmark)
    BosLandmark { lat: 42.3591, lon: -71.0536, w: 24.0, d: 24.0, h: 151.0, color: [0.78, 0.74, 0.64, 1.0], spire: true },
    // Exchange Place
    BosLandmark { lat: 42.3582, lon: -71.0566, w: 46.0, d: 34.0, h: 155.0, color: [0.40, 0.46, 0.54, 1.0], spire: false },
    // One Congress (Bulfinch Crossing)
    BosLandmark { lat: 42.3627, lon: -71.0589, w: 48.0, d: 42.0, h: 183.0, color: [0.54, 0.62, 0.70, 1.0], spire: false },
];

pub fn build_boston_skyline(boxes: &mut Vec<BoxPart>, lights: &mut Vec<LightFixture>) {
    let origin = LocalOrigin::new(GeoPoint {
        lat_deg: KBOS_LAT_DEG,
        lon_deg: KBOS_LON_DEG,
        alt_m: KBOS_ELEV_M,
    });
    let base_y = -4.5;

    let mut push = |center: DVec3, size: DVec3, yaw: f64, color: [f32; 4], mat: MaterialId| {
        boxes.push(BoxPart {
            center,
            size,
            yaw_deg: yaw,
            color,
            roughness: if mat == MaterialId::Steel { 0.34 } else { 0.50 },
            metallic: if mat == MaterialId::Steel { 0.72 } else { 0.16 },
            material: mat,
        });
    };

    for lm in BOSTON_LANDMARKS {
        let p = origin.geo_to_local(GeoPoint { lat_deg: lm.lat, lon_deg: lm.lon, alt_m: KBOS_ELEV_M });
        push(DVec3::new(p.x, base_y + lm.h * 0.5, p.z), DVec3::new(lm.w, lm.h, lm.d), 18.0, lm.color, MaterialId::Skyscraper);
        if lm.spire {
            push(DVec3::new(p.x, base_y + lm.h + 20.0, p.z), DVec3::new(4.0, 40.0, 4.0), 0.0, [0.88, 0.90, 0.94, 1.0], MaterialId::Steel);
            lights.push(LightFixture {
                pos: DVec3::new(p.x, base_y + lm.h + 42.0, p.z),
                color: [1.0, 0.14, 0.08],
                size: 2.6,
                emissive_strength: 10.0,
            });
        }
    }

    // Contextual Financial District, Seaport & Back Bay towers
    let mut seed: u64 = 0xB057_041A_BEEF_1234u64;
    let mut next_f = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    for _ in 0..85 {
        let lat = 42.346 + next_f() * 0.020;
        let lon = -71.068 + next_f() * 0.024;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: KBOS_ELEV_M });
        let w = 24.0 + next_f() * 36.0;
        let d = 24.0 + next_f() * 36.0;
        let h = 28.0 + next_f().powf(1.5) * 112.0;
        let c = (0.38 + next_f() * 0.26) as f32;
        push(DVec3::new(p.x, base_y + h * 0.5, p.z), DVec3::new(w, h, d), 18.0, [c, c * 1.02, c * 1.06, 1.0], MaterialId::Skyscraper);
    }
    // Seaport District modern mid-rises
    for _ in 0..24 {
        let lat = 42.346 + next_f() * 0.008;
        let lon = -71.050 + next_f() * 0.016;
        let p = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: KBOS_ELEV_M });
        let w = 32.0 + next_f() * 38.0;
        let d = 24.0 + next_f() * 30.0;
        let h = 24.0 + next_f() * 48.0;
        let c = (0.50 + next_f() * 0.20) as f32;
        push(DVec3::new(p.x, base_y + h * 0.5, p.z), DVec3::new(w, h, d), 12.0, [c, c * 1.02, c * 1.06, 1.0], MaterialId::GlassTerminal);
    }
}
