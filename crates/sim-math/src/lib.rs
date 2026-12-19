//! Double-precision WGS84 geodetic math and floating-origin helpers.
//!
//! World simulation runs in an `f64` local ENU frame (East = +X, Up = +Y, South = +Z,
//! right-handed Y-up) anchored at the active airport reference point (`KLGA`).
//! Every render frame converts world coordinates to camera-relative `f32` to eliminate
//! precision jitter across planetary distances.

use glam::{DVec3, Vec3};

/// WGS84 ellipsoid semi-major axis in meters.
pub const WGS84_A: f64 = 6_378_137.0;
/// WGS84 ellipsoid flattening.
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared.
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

/// KLGA (LaGuardia Airport) reference coordinates.
pub const KLGA_LAT_DEG: f64 = 40.7769;
pub const KLGA_LON_DEG: f64 = -73.8740;
/// Field elevation in meters MSL (21 ft).
pub const KLGA_ELEV_M: f64 = 6.4;

/// A geodetic coordinate on WGS84.
#[derive(Clone, Copy, Debug)]
pub struct GeoPoint {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
}

impl GeoPoint {
    pub const KLGA: Self = Self {
        lat_deg: KLGA_LAT_DEG,
        lon_deg: KLGA_LON_DEG,
        alt_m: KLGA_ELEV_M,
    };

    /// Converts geodetic coordinates to Earth-Centered Earth-Fixed (ECEF) meters.
    pub fn to_ecef(self) -> DVec3 {
        let lat = self.lat_deg.to_radians();
        let lon = self.lon_deg.to_radians();
        let sin_lat = lat.sin();
        let cos_lat = lat.cos();
        let sin_lon = lon.sin();
        let cos_lon = lon.cos();
        let n = WGS84_A / (1.0 - WGS84_E2 * sin_lat * sin_lat).sqrt();
        DVec3::new(
            (n + self.alt_m) * cos_lat * cos_lon,
            (n + self.alt_m) * cos_lat * sin_lon,
            (n * (1.0 - WGS84_E2) + self.alt_m) * sin_lat,
        )
    }
}

/// Floating-origin anchor in ECEF with conversion into a right-handed Y-up local frame:
/// +X = East, +Y = Up, +Z = South (so North = -Z).
#[derive(Clone, Copy, Debug)]
pub struct LocalOrigin {
    pub anchor: GeoPoint,
    pub anchor_ecef: DVec3,
    east: DVec3,
    up: DVec3,
    south: DVec3,
}

impl LocalOrigin {
    pub fn new(anchor: GeoPoint) -> Self {
        let lat = anchor.lat_deg.to_radians();
        let lon = anchor.lon_deg.to_radians();
        let sin_lat = lat.sin();
        let cos_lat = lat.cos();
        let sin_lon = lon.sin();
        let cos_lon = lon.cos();

        let east = DVec3::new(-sin_lon, cos_lon, 0.0);
        let up = DVec3::new(cos_lat * cos_lon, cos_lat * sin_lon, sin_lat);
        let north = DVec3::new(-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat);
        let south = -north;

        Self {
            anchor,
            anchor_ecef: anchor.to_ecef(),
            east,
            up,
            south,
        }
    }

    pub fn klga() -> Self {
        Self::new(GeoPoint::KLGA)
    }

    /// Converts a WGS84 point into local `f64` meters (+X East, +Y Up, +Z South).
    pub fn geo_to_local(&self, p: GeoPoint) -> DVec3 {
        let d = p.to_ecef() - self.anchor_ecef;
        DVec3::new(d.dot(self.east), d.dot(self.up), d.dot(self.south))
    }

    /// Converts a local `f64` position into camera-relative `f32` space.
    #[inline]
    pub fn to_camera_relative(pos: DVec3, camera_pos: DVec3) -> Vec3 {
        (pos - camera_pos).as_vec3()
    }
}

/// Converts a compass heading in degrees (0 = North/-Z, 90 = East/+X) to a horizontal unit direction.
#[inline]
pub fn heading_to_dir(heading_deg: f64) -> DVec3 {
    let rad = heading_deg.to_radians();
    DVec3::new(rad.sin(), 0.0, -rad.cos())
}

/// Converts a compass heading in degrees into a Y-axis yaw angle (radians) for local -Z forward meshes.
#[inline]
pub fn heading_to_yaw(heading_deg: f64) -> f64 {
    -heading_deg.to_radians()
}

/// Normalizes an angle to `[0, 360)`.
#[inline]
pub fn normalize_heading_deg(deg: f64) -> f64 {
    ((deg % 360.0) + 360.0) % 360.0
}
