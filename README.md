# minisim — In-Browser KLGA Flight Simulator (Rust + WebGPU)

A pure-Rust (WebAssembly + WebGPU via `wgpu 31.0`) in-browser flight simulator starting with **KLGA (LaGuardia Airport)** and a flyable **Cessna 172 Skyhawk**.

## Run Locally

From `c:\Users\arnau\Desktop\Projects\minisim`:

```powershell
# Serve web/ over HTTP (required for ES modules & WASM)
npx serve web -l 8080
# or with Python:
python -m http.server 8080 --directory web
```

Then open **http://localhost:8080** in **Chrome** or **Edge** (WebGPU enabled).

## Rebuild WASM

```powershell
wasm-pack build crates/sim-web --target web --out-dir ../../web/pkg --dev
# Release build:
wasm-pack build crates/sim-web --target web --out-dir ../../web/pkg --release
```

## Controls

- `W` / `S` (or `↑` / `↓`): Pitch down / up (move forward/back in Free / Ramp Walk)
- `A` / `D` (or `←` / `→`): Bank / steer (strafe in Free / Ramp Walk)
- `Q` / `E`: Rudder (down/up in Free Cam)
- `R` / `F`: Throttle up / down
- `Space`: Wheel brakes (on ground)
- Mouse drag: Orbit / look around
- Scroll wheel: Zoom
- Top-right buttons: Switch cameras (**Chase**, **Tower**, **Ramp Walk**, **Pilot**, **Free**) and spawn points (**Final 31**, **RWY 31**, **Ramp & Crew**)
- Bottom-left sliders: **Time of Day** (dawn → noon → golden hour → dusk → night) and **Surface Wetness** (wet-runway reflections)
