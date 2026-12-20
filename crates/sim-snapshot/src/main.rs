//! Headless native RTX 4080 SUPER snapshot suite for `minisim` (KLGA).
//!
//! Renders 7 deterministic inspection cameras + a stitched `contact_sheet.png` into `snapshots/`,
//! running the exact same `sim-render`, `shaders.wgsl`, `csm.rs`, `meshes.rs`, `vat.rs`,
//! `sim-airport`, `sim-actors`, and `web/assets/klga/klga_ortho.jpg` used by WASM/WebGPU.

use glam::DVec3;
use image::{ImageBuffer, Rgba, RgbaImage};
use sim_actors::ActorWorld;
use sim_airport::KlgaScene;
use sim_core::{CameraMode, SimState};
use sim_render::OffscreenRenderer;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Instant;

const SHOT_W: u32 = 960;
const SHOT_H: u32 = 540;

struct Shot {
    filename: &'static str,
    setup: fn(&mut SimState),
}

fn main() {
    let t0 = Instant::now();
    let out_dir = Path::new("snapshots");
    std::fs::create_dir_all(out_dir).expect("create snapshots dir");

    let mut renderer = pollster::block_on(OffscreenRenderer::new(SHOT_W, SHOT_H))
        .expect("init OffscreenRenderer");

    // Load exact same 2K Esri KLGA orthoimagery + coastline water mask served to the browser
    let ortho_path = Path::new("web/assets/klga/klga_ortho.jpg");
    let mask_path = Path::new("web/assets/klga/klga_water_mask.png");
    if ortho_path.exists() {
        let mut img = image::open(ortho_path).expect("decode klga_ortho.jpg").to_rgba8();
        if mask_path.exists() {
            let mask = image::open(mask_path).expect("decode klga_water_mask.png").to_luma8();
            if mask.dimensions() == img.dimensions() {
                for (px, m) in img.pixels_mut().zip(mask.pixels()) {
                    px[3] = m[0];
                }
                println!("[sim-snapshot] Composited coastline water mask: {}x{}", mask.width(), mask.height());
            }
        }
        renderer.set_ortho_texture(img.width(), img.height(), img.as_raw());
        println!("[sim-snapshot] Loaded ortho: {}x{}", img.width(), img.height());
    } else {
        eprintln!("[sim-snapshot] WARNING: {:?} not found", ortho_path);
    }

    // Load 3D NYC / Long Island / NJ Palisades coastline & elevation ortho
    let nyc_ortho_path = Path::new("web/assets/region/nyc_metro_ortho.jpg");
    if nyc_ortho_path.exists() {
        let img = image::open(nyc_ortho_path).expect("decode nyc_metro_ortho.jpg").to_rgba8();
        renderer.set_nyc_terrain_texture(img.width(), img.height(), img.as_raw());
        println!("[sim-snapshot] Loaded NYC terrain ortho: {}x{}", img.width(), img.height());
    }

    // Load 3D Detroit Metro / Detroit River / Lake Erie / Lake St. Clair ortho
    let detroit_ortho_path = Path::new("web/assets/region/detroit_metro_ortho.jpg");
    if detroit_ortho_path.exists() {
        let img = image::open(detroit_ortho_path).expect("decode detroit_metro_ortho.jpg").to_rgba8();
        renderer.set_detroit_terrain_texture(img.width(), img.height(), img.as_raw());
        println!("[sim-snapshot] Loaded Detroit terrain ortho: {}x{}", img.width(), img.height());
    }

    // Load textured amvlab A320.glb (CC BY 4.0) if present
    let glb_path = Path::new("web/assets/models/a320.glb");
    if glb_path.exists() {
        let glb_bytes = std::fs::read(glb_path).expect("read a320.glb");
        let parsed = sim_render::load_glb_textured(&glb_bytes, 37.6, std::f32::consts::FRAC_PI_2).expect("parse a320.glb");
        let (tw, th, rgba) = if let Some(img_bytes) = &parsed.image_bytes {
            let img = image::load_from_memory(img_bytes).expect("decode embedded GLB texture").to_rgba8();
            let (w, h) = img.dimensions();
            (w, h, img.into_raw())
        } else {
            (1, 1, vec![225, 228, 232, 255])
        };
        let tris = renderer
            .set_hero_aircraft_glb_textured(&glb_bytes, tw, th, &rgba, 37.6, std::f32::consts::FRAC_PI_2)
            .expect("upload a320.glb");
        println!("[sim-snapshot] Loaded a320.glb: {tris} tris, tex {tw}x{th}, min_y={:.2}", parsed.min_y);
    }

    let scene = KlgaScene::build();
    let actors = ActorWorld::new(&scene);

    let shots: &[Shot] = &[
        Shot {
            filename: "01_final_31.png",
            setup: |s| {
                s.respawn_final_31();
                s.time_of_day_hours = 16.5;
                s.wetness = 0.15;
                s.elapsed_s = 1.2;
            },
        },
        Shot {
            filename: "02_overhead_klga.png",
            setup: |s| {
                s.respawn_runway_31();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(150.0, 1850.0, 80.0);
                s.free_cam_yaw = 0.0;
                s.free_cam_pitch = -1.52;
                s.time_of_day_hours = 13.0;
                s.wetness = 0.0;
            },
        },
        Shot {
            filename: "03_rwy31_pier.png",
            setup: |s| {
                s.respawn_runway_31();
                s.camera_mode = CameraMode::Chase;
                s.orbit_yaw = 0.55;
                s.orbit_pitch = 0.16;
                s.orbit_dist = 38.0;
                s.time_of_day_hours = 15.8;
                s.wetness = 0.25;
            },
        },
        Shot {
            filename: "04_terminal_b_skybridge.png",
            setup: |s| {
                s.respawn_ramp();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(195.0, 10.5, 292.0);
                s.free_cam_yaw = -1.72;
                s.free_cam_pitch = 0.08;
                s.time_of_day_hours = 16.2;
                s.wetness = 0.20;
            },
        },
        Shot {
            filename: "05_ramp_crew_closeup.png",
            setup: |s| {
                s.respawn_ramp();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(207.0, 3.8, 224.0);
                s.free_cam_yaw = -2.68;
                s.free_cam_pitch = -0.10;
                s.time_of_day_hours = 16.0;
                s.wetness = 0.18;
                s.elapsed_s = 0.6;
            },
        },
        Shot {
            filename: "06_golden_hour_manhattan.png",
            setup: |s| {
                s.respawn_final_31();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(350.0, 120.0, -450.0);
                s.free_cam_yaw = -1.68;
                s.free_cam_pitch = -0.04;
                s.time_of_day_hours = 17.65;
                s.wetness = 0.35;
            },
        },
        Shot {
            filename: "07_night_apron.png",
            setup: |s| {
                s.respawn_ramp();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(240.0, 62.0, 75.0);
                s.free_cam_yaw = 2.95;
                s.free_cam_pitch = -0.24;
                s.time_of_day_hours = 22.5;
                s.wetness = 0.55;
            },
        },
        Shot {
            filename: "08_gcp_and_bridge.png",
            setup: |s| {
                s.respawn_ramp();
                s.camera_mode = CameraMode::Free;
                s.free_cam_pos = DVec3::new(-1180.0, 68.0, 120.0);
                s.free_cam_yaw = -0.45;
                s.free_cam_pitch = -0.22;
                s.time_of_day_hours = 16.4;
                s.wetness = 0.25;
            },
        },
    ];

    let mut images: Vec<RgbaImage> = Vec::with_capacity(shots.len());

    for shot in shots {
        let mut sim = SimState::new();
        sim.aspect = SHOT_W as f32 / SHOT_H as f32;
        (shot.setup)(&mut sim);

        let rgba = renderer
            .render_to_rgba(&sim, &scene, &actors)
            .expect("render snapshot");

        let mean_luma = rgba
            .chunks_exact(4)
            .map(|p| 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64)
            .sum::<f64>()
            / (SHOT_W * SHOT_H) as f64;

        let img: RgbaImage =
            ImageBuffer::from_raw(SHOT_W, SHOT_H, rgba).expect("build RgbaImage");
        let path = out_dir.join(shot.filename);
        img.save(&path).expect("save PNG");
        println!(
            "[sim-snapshot] Saved {:30}  mean_luma={:5.1}",
            shot.filename, mean_luma
        );
        images.push(img);
    }

    // Render wide NYC / Hudson / NJ Palisades 3D elevation & coastline verification shot
    {
        let mut s = SimState::new();
        s.aspect = SHOT_W as f32 / SHOT_H as f32;
        s.time_of_day_hours = 16.4;
        s.camera_mode = CameraMode::Free;
        // High over East River / Midtown looking NW across Manhattan & Hudson to NJ Palisades cliffs
        s.free_cam_pos = DVec3::new(-4500.0, 1450.0, 2600.0);
        s.free_cam_yaw = -0.95;
        s.free_cam_pitch = -0.18;
        let rgba = renderer
            .render_to_rgba(&s, &scene, &actors)
            .expect("render NYC Palisades snapshot");
        let img = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba).expect("build NYC Palisades img");
        img.save(out_dir.join("12_nyc_hudson_palisades.png")).expect("save NYC Palisades PNG");
        println!("[sim-snapshot] Saved 12_nyc_hudson_palisades.png");
    }

    // Stitch 2x4 contact sheet (480x270 per tile -> 1920x540)
    let tile_w = 480u32;
    let tile_h = 270u32;
    let mut sheet = RgbaImage::from_pixel(tile_w * 4, tile_h * 2, Rgba([12, 16, 24, 255]));
    for (idx, img) in images.iter().enumerate() {
        let thumb = image::imageops::resize(img, tile_w, tile_h, image::imageops::FilterType::Triangle);
        let ox = (idx as u32 % 4) * tile_w;
        let oy = (idx as u32 / 4) * tile_h;
        image::imageops::overlay(&mut sheet, &thumb, ox as i64, oy as i64);
    }
    let sheet_path = out_dir.join("contact_sheet.png");
    sheet.save(&sheet_path).expect("save contact sheet");

    // Render KDTW verification snapshots (overhead + ILS 22L approach)
    let kdtw_ortho_path = Path::new("web/assets/kdtw/kdtw_ortho.jpg");
    if kdtw_ortho_path.exists() {
        let img = image::open(kdtw_ortho_path).expect("decode kdtw_ortho.jpg").to_rgba8();
        renderer.set_ortho_texture(img.width(), img.height(), img.as_raw());
    }
    let kdtw_scene = KlgaScene::build_kdtw();
    for (filename, overhead) in [("09_kdtw_overhead.png", true), ("10_kdtw_approach_22l.png", false)] {
        let mut s = SimState::new();
        s.aspect = SHOT_W as f32 / SHOT_H as f32;
        s.time_of_day_hours = 14.5;
        s.respawn_kdtw_approach();
        if overhead {
            s.camera_mode = CameraMode::Free;
            s.free_cam_pos = DVec3::new(0.0, 4200.0, 120.0);
            s.free_cam_yaw = 0.0;
            s.free_cam_pitch = -1.52;
        }
        let rgba = renderer
            .render_to_rgba(&s, &kdtw_scene, &actors)
            .expect("render kdtw snapshot");
        let img = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba).expect("build kdtw img");
        let path = out_dir.join(filename);
        img.save(&path).expect("save kdtw PNG");
        println!("[sim-snapshot] Saved {:30}", filename);
    }

    // Render wide Detroit River / Grosse Ile / Windsor / Lake Erie 3D terrain shot
    {
        let mut s = SimState::new();
        s.aspect = SHOT_W as f32 / SHOT_H as f32;
        s.time_of_day_hours = 16.0;
        s.respawn_kdtw_approach();
        s.camera_mode = CameraMode::Free;
        // High east of KDTW looking NE across Grosse Ile, Detroit River, Windsor & Lake St. Clair
        s.free_cam_pos = DVec3::new(11500.0, 2100.0, 6000.0);
        s.free_cam_yaw = 0.62;
        s.free_cam_pitch = -0.17;
        let rgba = renderer
            .render_to_rgba(&s, &kdtw_scene, &actors)
            .expect("render Detroit River snapshot");
        let img = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba).expect("build Detroit River img");
        img.save(out_dir.join("13_detroit_river_coastline.png")).expect("save Detroit River PNG");
        println!("[sim-snapshot] Saved 13_detroit_river_coastline.png");

        // Close-up golden-hour shot of Downtown Detroit RenCen & Windsor across the Detroit River
        let mut s2 = SimState::new();
        s2.aspect = SHOT_W as f32 / SHOT_H as f32;
        s2.set_weather_preset(1);
        s2.respawn_kdtw_approach();
        s2.camera_mode = CameraMode::Free;
        // Windsor riverfront looking NW across Detroit River at GM RenCen & Downtown Detroit skyline
        s2.free_cam_pos = DVec3::new(26600.0, 420.0, -11200.0);
        s2.free_cam_yaw = -0.35;
        s2.free_cam_pitch = -0.09;
        let rgba2 = renderer
            .render_to_rgba(&s2, &kdtw_scene, &actors)
            .expect("render Detroit RenCen snapshot");
        let img2 = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba2).expect("build Detroit RenCen img");
        img2.save(out_dir.join("14_detroit_rencen_bridge.png")).expect("save Detroit RenCen PNG");
        println!("[sim-snapshot] Saved 14_detroit_rencen_bridge.png");
    }

    // Render KBOS (Boston Logan International) overhead + RWY 33L approach toward Downtown Boston
    let kbos_ortho_path = Path::new("web/assets/kbos/kbos_ortho.jpg");
    if kbos_ortho_path.exists() {
        let img = image::open(kbos_ortho_path).expect("decode kbos_ortho.jpg").to_rgba8();
        renderer.set_ortho_texture(img.width(), img.height(), img.as_raw());
    }
    let kbos_scene = KlgaScene::build_kbos();
    for (filename, overhead) in [("15_kbos_overhead.png", true), ("16_kbos_approach_33l.png", false)] {
        let mut s = SimState::new();
        s.aspect = SHOT_W as f32 / SHOT_H as f32;
        s.time_of_day_hours = 16.4;
        s.respawn_kbos_approach();
        if overhead {
            s.camera_mode = CameraMode::Free;
            s.free_cam_pos = DVec3::new(-100.0, 4200.0, 200.0);
            s.free_cam_yaw = 0.0;
            s.free_cam_pitch = -1.52;
        }
        let rgba = renderer
            .render_to_rgba(&s, &kbos_scene, &actors)
            .expect("render kbos snapshot");
        let img = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba).expect("build kbos img");
        img.save(out_dir.join(filename)).expect("save kbos PNG");
        println!("[sim-snapshot] Saved {:30}", filename);
    }

    // Render FL280 cruise snapshot over Lake Erie & NE US regional ortho
    let region_path = Path::new("web/assets/region/ne_corridor.jpg");
    if region_path.exists() {
        let img = image::open(region_path).expect("decode ne_corridor.jpg").to_rgba8();
        renderer.set_region_texture(img.width(), img.height(), img.as_raw());
        let mut s = SimState::new();
        s.aspect = SHOT_W as f32 / SHOT_H as f32;
        s.time_of_day_hours = 15.6;
        s.route_nm = 290.0; // Over Lake Erie / western NY approaching Cleveland
        s.active_airport = sim_core::AirportId::Kdtw;
        s.aircraft.pos = DVec3::new(0.0, 28_000.0 * 0.3048, 0.0);
        s.aircraft.heading_deg = 262.0;
        s.aircraft.pitch_deg = 0.0;
        s.aircraft.on_ground = false;
        s.orbit_yaw = -0.35;
        s.orbit_pitch = 0.24;
        s.orbit_dist = 64.0;
        let rgba = renderer
            .render_to_rgba(&s, &kdtw_scene, &actors)
            .expect("render FL280 snapshot");
        let img = RgbaImage::from_raw(SHOT_W, SHOT_H, rgba).expect("build FL280 img");
        img.save(out_dir.join("11_cruise_fl280_corridor.png")).expect("save FL280 PNG");
        println!("[sim-snapshot] Saved 11_cruise_fl280_corridor.png");
    }

    let errs = renderer.error_count.load(Ordering::SeqCst);
    println!(
        "[sim-snapshot] Done in {:.2}s | contact_sheet.png ready | wgpu_errors={}",
        t0.elapsed().as_secs_f32(),
        errs
    );
    if errs > 0 {
        std::process::exit(1);
    }
}
