// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! GTA VI player position -> virtual iOS 27 CoreLocation bridge.
//!
//! Reads the player's live world position (`victory_mods::phone_bridge::player_pos`)
//! and warps GTA VI's compressed Leonida map onto real-world South Florida using
//! a smooth 2D Thin-Plate Spline (TPS) control mesh:
//! - Inside Vice City / Vice Beach (~2-3.5x urban scale):
//!   - South Pointe Pier  -> South Pointe Park Pier (25.7627, -80.1325)
//!   - Bayside / Ferris   -> Bayside Marketplace    (25.7785, -80.1865)
//!   - Vice Beach         -> Miami Beach / Ocean Dr (25.7814, -80.1300)
//! - Across Leonida (compressed regional Florida scale):
//!   - North Coast / Flamingo Island -> West Palm Beach (26.7153, -80.0534)
//!   - Vice City Intl Airport        -> MIA Airport     (25.7959, -80.2870)
//!   - Leonida Keys                  -> Key Largo / Key West
//!   - Grassrivers                   -> Everglades
//!   - Port Gellhorn                 -> Fort Myers / Gulf Coast
//!   - Lake Leonida                  -> Lake Okeechobee
//!
//! Optional overrides:
//! - `POCKET_GPS_ANCHOR="lat,lon"` + `POCKET_GPS_SCALE` switches to a simple linear anchor.
//! - `pocket_gps_anchors.txt` beside `larp.exe` appends/overrides TPS control points
//!   (`gta_x, gta_y, real_lat, real_lon` per line, `#` for comments).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::vphone_camera::vphoned_rpc_resp;

const MIN_PERIOD: Duration = Duration::from_millis(1500);
const HEARTBEAT: Duration = Duration::from_secs(20);
const RETRY: Duration = Duration::from_secs(6);
const MIN_MOVE_M: f32 = 2.5;

static BUSY: AtomicBool = AtomicBool::new(false);
/// Outcome of the last background send: 0 = none yet, 1 = delivered, 2 = failed.
static RESULT: AtomicU8 = AtomicU8::new(0);

/// Built-in `(gta_x, gta_y, real_lat, real_lon)` control mesh for Leonida -> South Florida.
/// Calibrated directly from live GTA VI landmarks along Vice Beach & Downtown Vice City:
const DEFAULT_TPS_POINTS: &[(f64, f64, f64, f64)] = &[
    (1870.0, -854.0, 25.7627, -80.1325),   // South Pointe Park Pier (south tip of Vice Beach)
    (1800.0, 100.0, 25.7980, -80.1295),    // South Beach / Ocean Drive
    (1735.0, 1000.0, 25.8318, -80.1275),   // Mid-Beach / Miami Beach
    (1600.0, 2850.0, 25.9010, -80.1225),   // Haulover Cut / Bal Harbour (north tip of Vice Beach)
    (396.0, -39.0, 25.7785, -80.1865),     // Bayside Marketplace / Ferris Wheel (Downtown Miami)
    (-1200.0, 300.0, 25.7959, -80.2870),   // Vice City Intl Airport -> MIA
    (-1200.0, -4500.0, 25.0865, -80.4473), // Leonida Keys -> Key Largo
    (-3500.0, -6500.0, 24.5551, -81.7800), // Southern Keys -> Key West
    (-3200.0, 800.0, 25.8600, -80.7800),   // Grassrivers -> Everglades
    (-4500.0, 2500.0, 26.6406, -81.8723),  // Port Gellhorn -> Fort Myers / Gulf Coast
];

/// True only for a real `HTTP 200` answer from vphoned (not an error body).
fn vphoned_ok(method: &str, params_json: &str) -> bool {
    vphoned_rpc_resp(method, params_json).is_some_and(|r| r.starts_with("HTTP/1.1 200"))
}

fn tps_rbf(r2: f64) -> f64 {
    if r2 < 1e-12 {
        0.0
    } else {
        0.5 * r2 * r2.ln()
    }
}

fn solve_tps_weights(xs: &[f64], ys: &[f64], zs: &[f64]) -> Vec<f64> {
    let n = xs.len();
    let m = n + 3;
    let mut a = vec![vec![0.0f64; m]; m];
    let mut b = vec![0.0f64; m];
    for i in 0..n {
        b[i] = zs[i];
        a[i][n] = 1.0;
        a[i][n + 1] = xs[i];
        a[i][n + 2] = ys[i];
        a[n][i] = 1.0;
        a[n + 1][i] = xs[i];
        a[n + 2][i] = ys[i];
        for j in 0..n {
            if i == j {
                a[i][j] = 1e-4; // tiny regularization prevents ringing
            } else {
                let dx = xs[i] - xs[j];
                let dy = ys[i] - ys[j];
                a[i][j] = tps_rbf(dx * dx + dy * dy);
            }
        }
    }
    // Gaussian elimination with partial pivoting
    for col in 0..m {
        let mut piv = col;
        let mut best = a[col][col].abs();
        for r in (col + 1)..m {
            let v = a[r][col].abs();
            if v > best {
                best = v;
                piv = r;
            }
        }
        if best < 1e-15 {
            continue;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        let div = a[col][col];
        for j in col..m {
            a[col][j] /= div;
        }
        b[col] /= div;
        for r in 0..m {
            if r != col {
                let f = a[r][col];
                if f != 0.0 {
                    for j in col..m {
                        a[r][j] -= f * a[col][j];
                    }
                    b[r] -= f * b[col];
                }
            }
        }
    }
    b
}

enum GpsMapper {
    Linear {
        lat0: f64,
        lon0: f64,
        scale: f64,
    },
    Tps {
        xs: Vec<f64>,
        ys: Vec<f64>,
        w_lat: Vec<f64>,
        w_lon: Vec<f64>,
    },
}

fn load_extra_tps_points() -> Vec<(f64, f64, f64, f64)> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let path = exe.with_file_name("pocket_gps_anchors.txt");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let nums: Vec<f64> = line
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() >= 4 && nums.iter().all(|v| v.is_finite()) {
            out.push((nums[0], nums[1], nums[2], nums[3]));
        }
    }
    out
}

fn mapper() -> &'static GpsMapper {
    static MAPPER: OnceLock<GpsMapper> = OnceLock::new();
    MAPPER.get_or_init(|| {
        if let Some((lat0, lon0)) = std::env::var("POCKET_GPS_ANCHOR")
            .ok()
            .and_then(|s| {
                let mut it = s.split(',').map(|v| v.trim().parse::<f64>().ok());
                Some((it.next()??, it.next()??))
            })
            .filter(|(la, lo)| la.abs() <= 90.0 && lo.abs() <= 180.0)
        {
            let scale = std::env::var("POCKET_GPS_SCALE")
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .filter(|v| *v > 0.0 && v.is_finite())
                .unwrap_or(1.85);
            return GpsMapper::Linear { lat0, lon0, scale };
        }
        let mut pts: Vec<(f64, f64, f64, f64)> = DEFAULT_TPS_POINTS.to_vec();
        pts.extend(load_extra_tps_points());
        let xs: Vec<f64> = pts.iter().map(|p| p.0 / 1000.0).collect();
        let ys: Vec<f64> = pts.iter().map(|p| p.1 / 1000.0).collect();
        let lats: Vec<f64> = pts.iter().map(|p| p.2).collect();
        let lons: Vec<f64> = pts.iter().map(|p| p.3).collect();
        let w_lat = solve_tps_weights(&xs, &ys, &lats);
        let w_lon = solve_tps_weights(&xs, &ys, &lons);
        GpsMapper::Tps { xs, ys, w_lat, w_lon }
    })
}

/// World metres (`x` east, `y` north) -> real-world South Florida `(latitude, longitude)`.
pub(crate) fn world_to_latlon(x: f32, y: f32) -> (f64, f64) {
    match mapper() {
        GpsMapper::Linear { lat0, lon0, scale } => {
            const M_PER_DEG_LAT: f64 = 111_320.0;
            let lat = lat0 + (y as f64 * scale) / M_PER_DEG_LAT;
            let lon = lon0 + (x as f64 * scale) / (M_PER_DEG_LAT * lat0.to_radians().cos());
            (lat.clamp(-89.9, 89.9), lon.clamp(-179.9, 179.9))
        }
        GpsMapper::Tps { xs, ys, w_lat, w_lon } => {
            let xk = (x as f64) / 1000.0;
            let yk = (y as f64) / 1000.0;
            let n = xs.len();
            let mut lat = w_lat[n] + w_lat[n + 1] * xk + w_lat[n + 2] * yk;
            let mut lon = w_lon[n] + w_lon[n + 1] * xk + w_lon[n + 2] * yk;
            for i in 0..n {
                let dx = xk - xs[i];
                let dy = yk - ys[i];
                let u = tps_rbf(dx * dx + dy * dy);
                lat += w_lat[i] * u;
                lon += w_lon[i] * u;
            }
            (lat.clamp(-89.9, 89.9), lon.clamp(-179.9, 179.9))
        }
    }
}

pub(crate) struct VPhoneGps {
    last_sent: Instant,
    last_try: Instant,
    last_pos: Option<[f32; 2]>,
    services_on: bool,
    in_flight_pos: [f32; 2],
}

impl VPhoneGps {
    pub(crate) fn new() -> Self {
        let long_ago = Instant::now() - Duration::from_secs(3600);
        Self {
            last_sent: long_ago,
            last_try: long_ago,
            last_pos: None,
            services_on: false,
            in_flight_pos: [0.0; 2],
        }
    }

    /// Called once per presented frame; cheap unless a send is due.
    pub(crate) fn tick(&mut self) {
        if BUSY.load(Ordering::Acquire) {
            return;
        }
        match RESULT.swap(0, Ordering::AcqRel) {
            1 => {
                self.services_on = true;
                self.last_sent = Instant::now();
                self.last_pos = Some(self.in_flight_pos);
            }
            2 => {
                self.services_on = false;
                self.last_try = Instant::now() + RETRY - MIN_PERIOD;
            }
            _ => {}
        }
        if !victory_mods::phone_bridge::world_ready() {
            return;
        }
        let Some(p) = victory_mods::phone_bridge::player_pos() else {
            return;
        };
        let now = Instant::now();
        if now.duration_since(self.last_try) < MIN_PERIOD {
            return;
        }
        let moved = self.last_pos.is_none_or(|q| {
            let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
            (dx * dx + dy * dy).sqrt() >= MIN_MOVE_M
        });
        let beat = now.duration_since(self.last_sent) >= HEARTBEAT;
        if !moved && !beat {
            return;
        }
        self.last_try = now;
        self.in_flight_pos = [p[0], p[1]];
        BUSY.store(true, Ordering::Release);
        let need_services = !self.services_on;
        let (lat, lon) = world_to_latlon(p[0], p[1]);
        std::thread::spawn(move || {
            let mut ok = true;
            if need_services {
                ok = vphoned_ok("location.services", "{\"enabled\":true}");
            }
            if ok {
                ok = vphoned_ok(
                    "location.set",
                    &format!("{{\"latitude\":{lat:.6},\"longitude\":{lon:.6}}}"),
                );
            }
            if ok {
                tracing::debug!(lat, lon, "vphone_gps: location pushed to iOS 27");
            }
            RESULT.store(if ok { 1 } else { 2 }, Ordering::Release);
            BUSY.store(false, Ordering::Release);
        });
    }
}
