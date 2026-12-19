# minisim (KLGA) — Visual Realism TODO

## Completed
- [x] **Native RTX 4080 SUPER visual feedback loop (`crates/sim-snapshot`)**: 7 fixed inspection cameras + stitched `snapshots/contact_sheet.png` in ~0.7s with `wgpu_errors=0`.
- [x] **Cloudless 2K Esri KLGA orthoimagery + exact alignment**: pixel-aligned Runways `13/31` & `04/22`, Terminals A/B/C, both Terminal B arched glass skybridges, parking garage, ATC Tower, West Hangar, and curved Grand Central Parkway traffic lanes.
- [x] **#1 — Coastline water mask**: speckle-free `web/assets/klga/klga_water_mask.png` composited into ortho alpha channel so Bowery Bay, Flushing Bay, and the East River show 100% live animated Fresnel waves + shoreline foam right up to the seawalls and runway piers.
- [x] **#2 — Real WGS84 NYC skyline (`crates/sim-airport/src/nyc_skyline.rs`)**: 27 sculpted iconic landmarks (One WTC, Empire State, Chrysler, Central Park Tower, One Vanderbilt, 432 Park Ave, 270 Park Ave, 30 Hudson Yards, LIC waterfront) + 145 contextual towers on the real 29° Manhattan grid with FAA obstruction strobes.
- [x] **#3 — HDR (`Rgba16Float`) + Separable Bloom + AgX + Runway Numerals**: half-res Gaussian bloom, photographic AgX tone mapping, painted FAA-proportioned **`13`/`31` & `04`/`22`** numerals, TDZ paired bars, aiming points, and yellow blast-pad chevrons.
- [x] **873 real NYC Open Data (`5zhs-2jue`) building footprints + 5 Hero Sculpted KLGA Models**: Terminal A Art Deco rotunda, Terminal B headhouse + open-deck louvered garage + dual concourses + both arched glass skybridges + modular jetways, Terminal C canopies, ATC Tower + rotating radar, West Hangars, interior parallax glass.
- [x] **3D Roads, Terminal B Viaduct & Rikers Island Bridge (`roads.rs`)**: curved 3+3 lane Grand Central Parkway (Jersey barrier, guardrails, sound walls, twin-arm streetlights), arched elevated Rikers Island Bridge with piers in animated bay water, and Terminal B departure viaduct.
- [x] **Multi-part ground vehicles & richer traffic (`sim-actors`)**: cylindrical fuel tankers, pushback tugs with cradles, linked 3-cart baggage trains, catering scissor lifts, lime-yellow ARFF fire trucks with roof turrets, airport shuttle buses, NYC yellow cabs, grounded wheels, and flashing amber/red beacons.
- [x] **Smooth 24-frame VAT ramp crew & pedestrians (`vat.rs`)**: boots, utility belt, high-vis vest with reflective silver stripes, hard hat, earmuffs, gloves, and smooth 24-frame `Walk` / `Marshal` / `Idle` clips.
- [x] **Instanced foliage & runway depth precision**: multi-tier trees lining GCP, Queens parks & Rikers Island; `z_near = 0.95` + clean pier/asphalt/marking vertical separation eliminating far-altitude z-fighting; red mandatory hold-short signs.

- [x] **X-Plane Scenery Gateway `KLGA_apt.dat` (`sceneryId: 105427`)**: downloaded & parsed 110 real gates, 241 taxiway signs, 134 pavements, 1,060 markings, and taxi routing graph into `apt_data.rs` (`15 KB`).
- [x] **Parked airliners at real KLGA gates + 120 lighted taxiway signs (`airliners.rs`)**: ~44 narrowbody/regional jets with Delta, American, United, JetBlue & Southwest tail liveries casting full CSM shadows.
- [x] **Real curved `110` Bezier pavements & `120` painted lines (`apt_pavements.rs`, `taxiways.rs`)**: all 137 pavement polygons (including 12 with holes, `bad_area=0`, 2,981 triangles) + 5,684 painted line segments extracted directly from `data/klga/KLGA_apt.dat`.
- [x] **Exact `KLGA_apt.dat` runway alignment (`sim-airport`, `sim-core`)**: snapped RWY `13/31` (`2132.96 × 46.02 m`, `122.15°`) and RWY `04/22` (`2133.14 × 46.02 m`, `32.15°`) pixel-perfectly to both the 2K ortho and curved taxiway fillets; re-centered `RWY 31` & `Final 31` spawns.
- [x] **Smooth mobile touch camera (`sim-core`, `web/main.js`, `web/style.css`)**: exponential damping, `touch-action: none`, 1-finger orbit & 2-finger pinch-to-zoom.
- [x] **Ramp & apron dressing (`ramp_dressing.rs`, `sim-airport`)**: 16 high-mast apron floodlight towers with cool-white night blooms, jet blast fences with vertical I-beam posts, gate ground-support furniture (GPU carts, baggage belt loaders, safety cones) at occupied gates, and Terminal B/C rooftop HVAC/penthouses/skylights.
- [x] **Real curved `apt.dat` taxiway lights (`taxi_lights.rs`, `sim-airport`)**: 1,272 lights (`990` green centerline, `163` blue edge, `119` amber runway hold-short guard lights) sampled along every curved `120` Bezier segment from `KLGA_apt.dat`.
- [x] **Complete `KLGA_apt.dat` detail parity (`apt_extras.rs`, `airliners.rs`)**: 4 lighted windsocks (`19`), Helipad H1 (`102`, painted `H` + ring + green LEDs), 4 PAPI-4 glideslope boxes (`21`), 64 runway guard wig-wag fixtures (`21` type 6), all **241** lighted taxiway signs (`20`), and active narrowbodies snapped to real `1201`/`1202` taxiway routes (`TAXI_ROUTE_0..2`).
- [x] **Soft FBM cumulus & cirrus sky (`shaders.wgsl`)**: precision-safe arithmetic `hash21`, C2-continuous quintic `noise2`, 5-octave warped FBM cumulus with sun self-shadowing & silver lining, high-altitude cirrus streaks, and richer aerial sky gradient.
- [x] **Expanded NYC Open Data (`5zhs-2jue`) building footprints (`nyc_footprints.rs`)**: expanded from `873` to **`2,326`** unique real-height footprints covering KLGA core, Rikers Island, Astoria & Ditmars, East Elmhurst / Jackson Heights, Flushing / Corona / Willets, and College Point.
- [x] **Ground contrast & AgX Punchy polish (`taxiways.rs`, `sim-airport`, `post.wgsl`)**: deeper runway (`0.115`) & taxiway (`0.135`) asphalt vs. warm concrete aprons (`0.49`), sharper yellow/white markings, and AgX Punchy contrast (`pow 1.16`, saturation `1.24`).
- [x] **Procedural architectural facades & Fresnel glass (`shaders.wgsl`, `extrude.rs`)**: true wall-tangent UVs (no diagonal stretching), recessed brick/limestone/concrete window grids, stone sills, floor spandrels, dark ground-floor plinths, twinkling night apartment windows across all 2,326 Queens/Astoria/Flushing/Rikers buildings, and deterministic per-building material/roof variation.

---

## Remaining (Later)
- [ ] **Remaining `apt.dat` / OSM precision data**:
  - Use the **`1201`/`1202` taxi routing graph** from `data/klga/KLGA_apt.dat` for live taxiing jets under the Terminal B skybridges.
  - **Local Geofabrik OSM `new-york-latest.osm.pbf` extract** for exact `aeroway=jet_bridge` & `building:part` heights.
  - **FAA ADIP / eNASR** surveyed threshold/lighting verification.
- [ ] **Expand building footprint coverage**:
  - Inside NYC: pull additional **NYC Open Data (`5zhs-2jue`)** tiles for Astoria, East Elmhurst, Flushing, Jackson Heights, and College Point to fill out the full 2K ortho footprint with measured `height_roof` values.
  - Outside NYC (regional airports like KEWR, KTEB, KHPN, KFRG): add **Microsoft USBuildingFootprints / GlobalMLBuildingFootprints** ingestion into `sim-render::extrude` as a fallback dataset where municipal open data isn't available.
  - **Overture Maps (`overturemaps.org`) unified pipeline**: use Overture GeoParquet (`buildings`, `transportation`, `base` water/land) as the single conflated regional/global data backbone via an offline bake step (feeding `sim-render::extrude`, `sim-render::roads`, and water masks without Overpass rate limits). Keep NYC Open Data `5zhs-2jue` as the high-precision NYC override.
- [ ] **Custom aircraft `.glb` loader hook** *(once ready to swap out the procedural C172)*.
