//! Realistic IFR route from **KLGA (RWY 31)** to **KDTW (ILS RWY 22L)** (~436 NM).
//! Waypoints follow the standard westbound jet airway corridor (GAYEL -> LVZ -> SLT -> JHW -> CXR -> KDTW).

/// Active airport identifier for floating-origin local scenery swap.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirportId {
    Klga = 0,
    Kdtw = 1,
    Kbos = 2,
}

impl AirportId {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Kdtw,
            2 => Self::Kbos,
            _ => Self::Klga,
        }
    }

    pub fn icao(self) -> &'static str {
        match self {
            Self::Klga => "KLGA",
            Self::Kdtw => "KDTW",
            Self::Kbos => "KBOS",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RouteWaypoint {
    pub ident: &'static str,
    pub dist_nm: f64,
    pub alt_ft: f64,
    pub hdg_deg: f64,
    pub lat_deg: f64,
    pub lon_deg: f64,
}

pub const ROUTE_TOTAL_NM: f64 = 436.0;

/// Real-world KLGA -> KDTW high-altitude IFR corridor (cruise FL280, arrival ILS 22L).
pub const LGA_TO_DTW_ROUTE: &[RouteWaypoint] = &[
    RouteWaypoint { ident: "KLGA", dist_nm: 0.0, alt_ft: 21.0, hdg_deg: 302.15, lat_deg: 40.7769, lon_deg: -73.8740 },
    RouteWaypoint { ident: "GAYEL", dist_nm: 34.0, alt_ft: 11500.0, hdg_deg: 300.0, lat_deg: 41.1500, lon_deg: -74.3800 },
    RouteWaypoint { ident: "LVZ", dist_nm: 98.0, alt_ft: 24000.0, hdg_deg: 279.0, lat_deg: 41.2728, lon_deg: -75.6894 },
    RouteWaypoint { ident: "SLT", dist_nm: 192.0, alt_ft: 28000.0, hdg_deg: 278.0, lat_deg: 41.5142, lon_deg: -77.6194 },
    RouteWaypoint { ident: "JHW", dist_nm: 262.0, alt_ft: 28000.0, hdg_deg: 286.0, lat_deg: 42.1886, lon_deg: -79.1213 },
    RouteWaypoint { ident: "CXR", dist_nm: 348.0, alt_ft: 18500.0, hdg_deg: 256.0, lat_deg: 41.5170, lon_deg: -81.1632 },
    RouteWaypoint { ident: "CARTR", dist_nm: 408.0, alt_ft: 6800.0, hdg_deg: 222.0, lat_deg: 42.1500, lon_deg: -82.8500 },
    RouteWaypoint { ident: "KDTW", dist_nm: 436.0, alt_ft: 645.0, hdg_deg: 208.70, lat_deg: 42.2124, lon_deg: -83.3534 },
];

/// Interpolates `(lat_deg, lon_deg)` along the KLGA -> KDTW corridor for `dist_nm`.
pub fn sample_route_geo(dist_nm: f64) -> (f64, f64) {
    let d = dist_nm.clamp(0.0, ROUTE_TOTAL_NM);
    for w in LGA_TO_DTW_ROUTE.windows(2) {
        if d >= w[0].dist_nm && d <= w[1].dist_nm {
            let t = (d - w[0].dist_nm) / (w[1].dist_nm - w[0].dist_nm).max(1e-6);
            return (
                w[0].lat_deg + (w[1].lat_deg - w[0].lat_deg) * t,
                w[0].lon_deg + (w[1].lon_deg - w[0].lon_deg) * t,
            );
        }
    }
    (42.2124, -83.3534)
}

/// Interpolates `(target_alt_ft, next_fix_ident)` along the route for `dist_nm`.
pub fn sample_route(dist_nm: f64) -> (f64, &'static str, f64) {
    let d = dist_nm.clamp(0.0, ROUTE_TOTAL_NM);
    for w in LGA_TO_DTW_ROUTE.windows(2) {
        if d >= w[0].dist_nm && d <= w[1].dist_nm {
            let t = (d - w[0].dist_nm) / (w[1].dist_nm - w[0].dist_nm).max(1e-6);
            let alt = w[0].alt_ft + (w[1].alt_ft - w[0].alt_ft) * t;
            return (alt, w[1].ident, w[1].hdg_deg);
        }
    }
    (645.0, "KDTW", 208.70)
}
