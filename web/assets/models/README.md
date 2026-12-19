# Optional Drop-in `.glb` Aircraft Models

`minisim` ships with a built-in procedural American Airlines–inspired A320, and automatically checks for an optional glTF 2.0 binary model at:

- `web/assets/models/a320.glb`

If present, `sim-render`'s pure-Rust `gltf` loader (`crates/sim-render/src/gltf_loader.rs`) will automatically:
1. Parse the embedded binary buffer (no external `.bin` or texture files needed).
2. Normalize scale to `37.6 m` nose-to-tail and center horizontally.
3. Hot-swap the hero aircraft vertex/index buffers on the GPU.

## License Reminder
This is a public repository — only commit **CC0** or properly credited **CC-BY** models (or GPL-compatible models with full license notices). Do **not** commit Bluebell CSL `.obj`/`.png` binaries here.
