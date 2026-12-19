---
name: minisim-airport
description: >-
  End-to-end repeatable workflow for adding or upgrading a photorealistic airport
  in `minisim` (Rust + WebAssembly + WebGPU) using X-Plane Scenery Gateway `apt.dat`,
  Esri 2K orthoimagery, coastline water masking, real building footprints, hero
  sculpted terminals, ramp dressing, HDR/AgX lighting, native `sim-snapshot` visual
  verification, and mobile-safe WASM deployment. Use whenever the user asks to
  build, import, align, or upgrade an airport (e.g. KEWR, KJFK, KTEB, KHPN, KSFO)
  in `minisim`.
---

# minisim Airport Authoring Workflow

Repeatable end-to-end pipeline distilled from building **KLGA (LaGuardia Airport)**.
Prefer **Rust** everywhere inside the workspace (`sim-math`, `sim-core`, `sim-airport`, `sim-actors`, `sim-render`, `sim-web`, `sim-snapshot`); keep browser JS as a razor-thin shell.

---

## 1. Coordinate System & Source of Truth

Every dataset MUST pass through the exact same WGS84 ECEF → local ENU projection in `crates/sim-math/src/lib.rs`:

- **Frame:** right-handed Y-up (`+X = East`, `+Y = Up`, `+Z = South`, `North = -Z`).
- **Field deck elevation:** `Y = 0.0` local (anchored at `<ICAO>` `lat_deg`, `lon_deg`, `alt_m`).
- **Water surface:** `BAY_WATER_Y` below the deck (e.g. `-6.4 m` for KLGA coastal piers).
- **Critical rule:** Never hand-guess runway centers/headings or ortho lat/lon bounds. Derive **runways, taxiways, aprons, markings, lights, gates, windsocks, helipads, PAPI, wig-wags, signs, and spawn points** from the exact same `apt.dat` WGS84 coordinates.

---

## 2. Step-by-Step Pipeline

### Step 1 — Fetch Official `apt.dat` (X-Plane Scenery Gateway)
Download the latest approved scenery pack for `<ICAO>` from the X-Plane Scenery Gateway API (`https://gateway.x-plane.com/apiv1/airport/<ICAO>`) and save to `data/<icao>/<ICAO>_apt.dat`.

Every renderable record type to extract:

| Record | Meaning | Output Module / Target |
|---|---|---|
| `100` | Runways (thresholds, width, surface, lighting) | `sim-airport::add_runways_and_piers` + `sim-core` spawns |
| `102` | Helipads (name, lat/lon, heading, size) | `sim-render/src/apt_extras.rs` → painted pad + `H` + green edge LEDs |
| `110` | Pavement polygons (surface codes `1`, `20–35` asphalt; `2`, `50–51` concrete) + holes | `sim-render/src/apt_pavements.rs` (`CONCRETE_TRIS`, `ASPHALT_LIGHT_TRIS`, `ASPHALT_TRIS`) |
| `120` | Painted linear features (`1–9, 51–59` yellow; `4, 54` hold-short; `20–23, 70–71` white) | `sim-render/src/apt_pavements.rs` (`YELLOW_SEGS`, `HOLD_SEGS`, `WHITE_SEGS`) |
| `120` lights | `101/105/107/108` green centerline (`28 m`), `102` blue edge (`34 m`), `104` amber hold-short (`10 m`) | `sim-airport/src/taxi_lights.rs` |
| `19` | Windsocks (`lit` flag `0/1`) | `sim-render/src/apt_extras.rs` → ring + mast + orange/white cone |
| `20` | **ALL** taxiway signs (`{@R}` = mandatory red, else yellow direction/location) | `sim-render/src/apt_extras.rs` → `ALL_APT_SIGNS` |
| `21` | Types `2/3` = PAPI-4 glideslope boxes; type `6` = runway guard wig-wags (`WW`) | `sim-render/src/apt_extras.rs` → `PAPI_UNITS`, `WIGWAG_LIGHTS` |
| `1300` | Ramp starts / gates (with airline livery heuristics) | `sim-render/src/apt_data.rs` → parked jets + gate furniture |
| `1201`/`1202` | Taxi routing network (skip `runway` edges) | `sim-render/src/apt_extras.rs` → greedy forward-aligned `TAXI_ROUTE_*` |

### Step 2 — Bezier Tessellation & Triangulation Gotchas (`110` / `120`)
- `112`/`114`/`116` nodes store the outgoing control point `c_out`; compute `c_in = 2*p - c_out`.
- **Mandatory clamping (prevents self-intersecting WED loops):**
  - If a handle points backward relative to the segment chord (`sign * dot(h - anchor, dir) <= 0`), collapse it to `anchor`.
  - Clamp handle length to `<= 0.45 * chord`.
- **Holes:** Sort inner hole loops by rightmost `x` descending, merge via **Eberly hole-to-outer bridging**, then run ear-clipping triangulation.
- **Validation:** Check `abs(sum(tri_area) - (outer_area - sum(hole_areas))) / expected < 0.05` on every polygon (`bad_area = 0` before proceeding).
- **Winding:** Check `(p1 - p0).cross(p2 - p0).y >= 0.0` in Rust when emitting upward `+Y` pavement triangles.

### Step 3 — Strict Elevation Stack (Zero Z-Fighting / Zero Paint Bleed)
Keep every horizontal layer cleanly separated and keep `z_near = 0.95` in `sim-core`:

| Layer | Local `Y` | Notes |
|---|---|---|
| Ortho imagery | `-0.140 m` | `ORTHO_Y` in `sim-render/src/lib.rs` |
| Concrete aprons (`110` codes `2, 50, 51`) | `-0.055 m` | Warm bright concrete (`[0.49, 0.475, 0.445]`) |
| Weathered asphalt shoulders (`110` `27, 30, 31, 35`) | `-0.025 m` | Medium charcoal (`[0.215, 0.22, 0.23]`) |
| Main taxiways & flared fillets (`110` rest) | `-0.005 m` | Deep asphalt (`[0.135, 0.14, 0.15]`), **merges cleanly under runways** |
| Taxiway markings (`120`) | `+0.028..+0.036 m` | White `0.28 m`, yellow `0.44 m`, hold `1.00 m` — cleanly below runway top |
| Runway asphalt deck top | `+0.180 m` | Deep asphalt (`[0.115, 0.12, 0.13]`) |
| Runway markings (numerals, piano keys, TDZ) | `+0.230 m` | High-contrast white / yellow blast-pad chevrons |

### Step 4 — 2K Orthoimagery & Coastline Water Mask
1. Fetch a cloudless `2048×2048` tile from Esri `World_Imagery/MapServer/export` to `web/assets/<icao>/<icao>_ortho.jpg`.
2. **ArcGIS aspect-distortion trap:** Requesting `size=2048,2048` silently expands the shorter degree span to make a square bbox! Always record the **actual** returned extent and convert its corners into `ORTHO_MIN_X`, `ORTHO_MAX_X`, `ORTHO_MIN_Z`, `ORTHO_MAX_Z`.
3. **Verify pixel alignment immediately:** Write a quick Python overlay drawing `apt.dat` `100` runway rectangles onto `<icao>_ortho.jpg` and inspect it visually via `read_file`. **Do not proceed until both runways sit dead-on the satellite piano keys.**
4. For coastal airports, generate a speckle-free seeded BFS water mask `web/assets/<icao>/<icao>_water_mask.png` composited into ortho RGBA alpha in both `sim-snapshot` and `web/main.js`. `fs_ortho` discards water pixels so live Fresnel waves render right up to seawalls and piers.

### Step 5 — Real Building Footprints (Extruded + Hero Landmarks)
1. **Baseline footprints (`sim-render/src/nyc_footprints.rs` / `<city>_footprints.rs`):**
   - **Inside NYC:** Query NYC Open Data `5zhs-2jue` Socrata API in zone boxes around the airport (order by `shape_area DESC`, filter `height_roof`, deduplicate on a `4 m` grid, simplify edges `< 1.6 m`, ensure CCW winding).
   - **Outside NYC:** Use **Overture Maps** (`buildings`, `transportation`, `base`) or **Microsoft USBuildingFootprints**.
   - Extrude with `sim-render/src/extrude.rs` (outward CCW wall normals, separate flat roof material so roofs never get window grids, `hero_skip` bounding boxes around sculpted terminals).
2. **Hero sculpted landmarks (`sim-render/src/meshes.rs`):**
   - Model the unmistakable airport-eye-level structures procedurally: curved headhouses, concourses, skybridges, open-deck louvered parking garages, ATC tower (tapered shaft, dark flared collar, canted cab glass, rotating radar), historic terminals, barrel-arch hangars, and modular jetways.
3. **Regional skyline:** Embed real WGS84 landmark coordinates & heights (`crates/sim-airport/src/<city>_skyline.rs`) rather than relying on flaky live Overpass queries.

### Step 6 — Ramp Dressing, Airliners, Roads & Foliage
- **Parked airliners (`sim-render/src/airliners.rs`):** Snap ~50% active occupancy to `APT_GATES` (skipping player spawn radius & active runway strips) + 2–3 narrowbodies on `TAXI_ROUTE_*`.
- **Ramp dressing (`sim-render/src/ramp_dressing.rs`):**
  - High-mast floodlight towers (plinth, tapered steel mast, 4-panel LED rack) paired with cool-white `LightFixture` blooms in `sim-airport`.
  - Jet blast fences along highway/apron buffers (**tilt around Z** when the wall runs along Z!).
  - Gate furniture relative to occupied gates: yellow GPU cart, angled orange baggage belt loader, 4 orange safety cones.
  - Rooftop skylight strips, HVAC air handlers, and elevator penthouses.
- **Roads & bridges (`sim-render/src/roads.rs`):** Catmull-Rom multi-lane expressway ribbons, Jersey barriers, guardrails, sound walls, twin-arm streetlights, and arched water bridges with piers standing in live bay water.
- **Actors & crew:** Ground vehicles in `sim-actors` + 24-frame smooth VAT ramp crew/pedestrians in `sim-render/src/vat.rs`.

### Step 7 — Visual Quality Checklist (Sky, HDR, AgX)
- **Building facades (`shaders.wgsl`, `extrude.rs`):** True wall-tangent UVs (`dot(world_pos, tang)`) on `mat_id == 5u/6u/9u` (zero diagonal stretching), brick/masonry grain, recessed windows, sills, spandrels, dark ground-floor plinths, twinkling night apartment windows, Fresnel glass reflections, and deterministic per-building material/roof palettes.
- **Sky (`shaders.wgsl`):** Precision-safe arithmetic `hash21` (never `sin()*43758.5`), C2-continuous quintic `noise2`, 5-octave domain-warped FBM cumulus with sun self-shadowing & silver lining, plus high-altitude cirrus streaks.
- **Post (`post.wgsl`):** Linear `Rgba16Float` → half-res soft-threshold prefilter → 9-tap H/V Gaussian bloom → AgX Punchy tone map (`pow 1.16`, saturation `1.24`).

### Step 8 — Mandatory Verification & Deployment Loop
After **every** visual change:
1. Run native offscreen verification (RTX 4080 SUPER, ~0.7–1.0s):
   ```powershell
   cargo run -p sim-snapshot --release
   ```
   Require `wgpu_errors=0` and inspect the relevant `snapshots/*.png` files via `read_file` (overhead, runway pier, terminal/skybridge, ramp crew, golden hour, night apron, approach).
2. Rebuild WASM:
   ```powershell
   wasm-pack build crates/sim-web --target web --out-dir ../../web/pkg --dev
   ```
3. **Cache-bust rule (Android Chrome critical!):** Always bump `?v=N` in **all three** places:
   - `web/index.html` (`./main.js?v=N` and `./style.css?v=M` when CSS changes)
   - `web/main.js` (`import init, { MiniSim } from "./pkg/sim_web.js?v=N";`)
   - `web/main.js` (`await init({ module_or_path: "./pkg/sim_web_bg.wasm?v=N" });` — required because `wasm-bindgen`'s default `new URL('sim_web_bg.wasm', import.meta.url)` strips query strings!)

---

## 3. WebGPU & Mobile Compatibility Rules

- **Never bind a texture as both `TextureBinding` and `RenderAttachment` in the same render pass.** Keep `@group(0)` (`frame` + `vat_tex`) strictly separate from `@group(1)` (`shadow_cfg` for CSM shadow pass vs. `csm_tex` + `ortho_tex` for main pass).
- Pad `vat_tex` width to a multiple of `16` texels (256-byte row alignment).
- Keep `sky_pipeline` depth compare as `CompareFunction::Always`.
- Never use `patch` (reserved WGSL keyword) or other reserved identifiers in shaders.
- Keep `touch-action: none` on `#sim-canvas` and `overscroll-behavior: none` on `html, body`; use damped target angles in `sim-core` for smooth 1-finger orbit & 2-finger pinch-to-zoom.
- Remote WebGPU testing requires HTTPS (e.g. Tailscale Serve).
