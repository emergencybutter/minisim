import init, { MiniSim } from "./pkg/sim_web.js?v=44";

const canvas = document.getElementById("sim-canvas");
const overlay = document.getElementById("status-overlay");
const statusMsg = document.getElementById("status-message");

// Lightweight on-screen error banner for mobile browsers without DevTools
function showErrorBanner(text) {
  let el = document.getElementById("mobile-err-banner");
  if (!el) {
    el = document.createElement("pre");
    el.id = "mobile-err-banner";
    Object.assign(el.style, {
      position: "fixed",
      left: "12px",
      right: "12px",
      top: "50%",
      transform: "translateY(-50%)",
      zIndex: "50",
      background: "rgba(127, 29, 29, 0.92)",
      color: "#fef2f2",
      border: "1px solid rgba(248, 113, 113, 0.6)",
      borderRadius: "10px",
      padding: "12px",
      fontSize: "11px",
      whiteSpace: "pre-wrap",
      maxHeight: "45vh",
      overflow: "auto",
      fontFamily: "ui-monospace, monospace",
    });
    document.body.appendChild(el);
  }
  el.textContent += (el.textContent ? "\n---\n" : "") + text;
}
const origConsoleError = console.error.bind(console);
console.error = (...args) => {
  origConsoleError(...args);
  showErrorBanner(args.map((a) => (typeof a === "string" ? a : String(a))).join(" "));
};
window.addEventListener("error", (e) => showErrorBanner(e.message || String(e.error)));
window.addEventListener("unhandledrejection", (e) => showErrorBanner(String(e.reason)));

const hudIas = document.getElementById("hud-ias");
const hudAlt = document.getElementById("hud-alt");
const hudHdg = document.getElementById("hud-hdg");
const hudThr = document.getElementById("hud-thr");
const hudFps = document.getElementById("hud-fps");
const hudIcao = document.getElementById("hud-icao");
const hudWarp = document.getElementById("hud-warp");
const hudFix = document.getElementById("hud-fix");
const hudRouteBar = document.getElementById("hud-route-bar");
const hudNm = document.getElementById("hud-nm");
const hudOrig = document.getElementById("hud-orig");
const hudDest = document.getElementById("hud-dest");

const todSlider = document.getElementById("tod-slider");
const todReadout = document.getElementById("tod-readout");
const wetSlider = document.getElementById("wet-slider");
const wetReadout = document.getElementById("wet-readout");

function formatHours(h) {
  const hh = Math.floor(h) % 24;
  const mm = Math.floor((h - Math.floor(h)) * 60);
  return `${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}`;
}

function syncCanvasSize(sim) {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(1, Math.floor(window.innerWidth * dpr));
  const h = Math.max(1, Math.floor(window.innerHeight * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    if (sim) sim.resize(w, h);
  }
}

async function boot() {
  if (!("gpu" in navigator)) {
    statusMsg.textContent =
      "WebGPU is not available in this browser. Please open in Chrome, Edge, or a WebGPU-enabled browser.";
    return;
  }

  try {
    await init({ module_or_path: "./pkg/sim_web_bg.wasm?v=44" });
    syncCanvasSize(null);
    const sim = await MiniSim.create(canvas);
    syncCanvasSize(sim);
    overlay.classList.add("hidden");

    // Pre-cache ortho textures for seamless KLGA <-> KDTW route swap
    let loadedIcao = "KLGA";
    const orthoCache = {};
    async function loadAirportOrtho(icao) {
      if (orthoCache[icao]) {
        const o = orthoCache[icao];
        sim.set_ortho_texture(o.w, o.h, o.data);
        return;
      }
      try {
        const folder = icao.toLowerCase();
        const orthoRes = await fetch(`./assets/${folder}/${folder}_ortho.jpg?v=6`);
        if (!orthoRes.ok) return;
        const orthoBmp = await createImageBitmap(await orthoRes.blob());
        const off = document.createElement("canvas");
        off.width = orthoBmp.width;
        off.height = orthoBmp.height;
        const ctx = off.getContext("2d");
        ctx.drawImage(orthoBmp, 0, 0);
        const img = ctx.getImageData(0, 0, orthoBmp.width, orthoBmp.height);
        orthoBmp.close();
        if (icao === "KLGA") {
          const maskRes = await fetch("./assets/klga/klga_water_mask.png?v=6");
          if (maskRes.ok) {
            const maskBmp = await createImageBitmap(await maskRes.blob());
            const mOff = document.createElement("canvas");
            mOff.width = img.width;
            mOff.height = img.height;
            const mCtx = mOff.getContext("2d");
            mCtx.drawImage(maskBmp, 0, 0, img.width, img.height);
            const mData = mCtx.getImageData(0, 0, img.width, img.height).data;
            for (let i = 0; i < img.data.length; i += 4) img.data[i + 3] = mData[i];
            maskBmp.close();
          }
        }
        orthoCache[icao] = { w: img.width, h: img.height, data: img.data };
        if (loadedIcao === icao) {
          sim.set_ortho_texture(img.width, img.height, img.data);
        }
      } catch (e) {
        console.warn(`${icao} ortho load skipped:`, e);
      }
    }
    loadAirportOrtho("KLGA");
    loadAirportOrtho("KDTW");

    // Load coarse NE US / Great Lakes continental ortho for FL280 cruise (NY -> PA -> Lake Erie -> DTW)
    (async () => {
      try {
        const res = await fetch("./assets/region/ne_corridor.jpg?v=1");
        if (!res.ok) return;
        const bmp = await createImageBitmap(await res.blob());
        const off = document.createElement("canvas");
        off.width = bmp.width;
        off.height = bmp.height;
        const ctx = off.getContext("2d");
        ctx.drawImage(bmp, 0, 0);
        const img = ctx.getImageData(0, 0, bmp.width, bmp.height);
        bmp.close();
        sim.set_region_texture(img.width, img.height, img.data);
      } catch (e) {
        console.warn("Regional ortho load skipped:", e);
      }
    })();

    // Load 3D NYC / Long Island / NJ Palisades coastline & elevation ortho
    (async () => {
      try {
        const res = await fetch("./assets/region/nyc_metro_ortho.jpg?v=1");
        if (!res.ok) return;
        const bmp = await createImageBitmap(await res.blob());
        const off = document.createElement("canvas");
        off.width = bmp.width;
        off.height = bmp.height;
        const ctx = off.getContext("2d");
        ctx.drawImage(bmp, 0, 0);
        const img = ctx.getImageData(0, 0, bmp.width, bmp.height);
        bmp.close();
        sim.set_nyc_terrain_texture(img.width, img.height, img.data);
      } catch (e) {
        console.warn("NYC terrain ortho load skipped:", e);
      }
    })();

    // Load 3D Detroit Metro / Detroit River / Lake Erie / Lake St. Clair terrain ortho
    (async () => {
      try {
        const res = await fetch("./assets/region/detroit_metro_ortho.jpg?v=1");
        if (!res.ok) return;
        const bmp = await createImageBitmap(await res.blob());
        const off = document.createElement("canvas");
        off.width = bmp.width;
        off.height = bmp.height;
        const ctx = off.getContext("2d");
        ctx.drawImage(bmp, 0, 0);
        const img = ctx.getImageData(0, 0, bmp.width, bmp.height);
        bmp.close();
        sim.set_detroit_terrain_texture(img.width, img.height, img.data);
      } catch (e) {
        console.warn("Detroit terrain ortho load skipped:", e);
      }
    })();

    // Load CC BY 4.0 textured amvlab A320.glb hero aircraft (decodes embedded JPEG via createImageBitmap)
    (async () => {
      try {
        const res = await fetch("./assets/models/a320.glb?v=1");
        if (!res.ok) return;
        const arr = await res.arrayBuffer();
        const bytes = new Uint8Array(arr);
        const dv = new DataView(arr);
        let tw = 1, th = 1, rgba = new Uint8Array([225, 228, 232, 255]);
        if (dv.getUint32(0, true) === 0x46546c67) {
          const jsonLen = dv.getUint32(12, true);
          const jsonStr = new TextDecoder().decode(new Uint8Array(arr, 20, jsonLen));
          const gltf = JSON.parse(jsonStr);
          const binStart = 20 + jsonLen + 8;
          const imgInfo = gltf.images && gltf.images[0];
          if (imgInfo && imgInfo.bufferView !== undefined) {
            const bv = gltf.bufferViews[imgInfo.bufferView];
            const imgSlice = new Uint8Array(arr, binStart + (bv.byteOffset || 0), bv.byteLength);
            const blob = new Blob([imgSlice], { type: imgInfo.mimeType || "image/jpeg" });
            const bmp = await createImageBitmap(blob);
            const off = document.createElement("canvas");
            off.width = bmp.width;
            off.height = bmp.height;
            const ctx = off.getContext("2d");
            ctx.drawImage(bmp, 0, 0);
            const imgData = ctx.getImageData(0, 0, bmp.width, bmp.height);
            tw = imgData.width;
            th = imgData.height;
            rgba = imgData.data;
            bmp.close();
          }
        }
        const tris = sim.load_aircraft_glb_textured(bytes, tw, th, rgba, 37.6, Math.PI / 2);
        console.info(`Loaded textured a320.glb (${tris} tris, ${tw}x${th})`);
      } catch (e) {
        console.warn("a320.glb load skipped:", e);
      }
    })();

    window.addEventListener("resize", () => syncCanvasSize(sim));

    window.addEventListener("keydown", (e) => {
      if (e.code === "Space" || e.code.startsWith("Arrow")) e.preventDefault();
      sim.set_key(e.code, true);
    });
    window.addEventListener("keyup", (e) => {
      sim.set_key(e.code, false);
    });

    // Smooth multi-pointer drag (1-finger orbit) & pinch-to-zoom (2-finger zoom)
    const activePointers = new Map();
    let lastPinchDist = null;
    const pinchDist = () => {
      const pts = [...activePointers.values()];
      if (pts.length < 2) return null;
      return Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y);
    };
    const clearPointer = (e) => {
      activePointers.delete(e.pointerId);
      if (activePointers.size < 2) lastPinchDist = null;
    };

    canvas.addEventListener("pointerdown", (e) => {
      activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      canvas.setPointerCapture(e.pointerId);
      if (activePointers.size === 2) {
        lastPinchDist = pinchDist();
      }
    });
    canvas.addEventListener("pointermove", (e) => {
      const prev = activePointers.get(e.pointerId);
      if (!prev) return;
      const dx = e.clientX - prev.x;
      const dy = e.clientY - prev.y;
      prev.x = e.clientX;
      prev.y = e.clientY;
      if (activePointers.size === 1) {
        sim.on_mouse_drag(dx, dy);
      } else if (activePointers.size === 2) {
        const d = pinchDist();
        if (d !== null && lastPinchDist !== null) {
          sim.on_wheel((lastPinchDist - d) * 3.2);
        }
        lastPinchDist = d;
      }
    });
    canvas.addEventListener("pointerup", clearPointer);
    canvas.addEventListener("pointercancel", clearPointer);
    canvas.addEventListener("pointerleave", clearPointer);
    canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        sim.on_wheel(e.deltaY);
      },
      { passive: false }
    );

    const camButtons = [...document.querySelectorAll("[data-cam]")];
    const setActiveCam = (idx) => {
      camButtons.forEach((b) => b.classList.toggle("active", Number(b.dataset.cam) === idx));
      sim.set_camera_mode(idx);
    };
    camButtons.forEach((btn) => {
      btn.addEventListener("click", () => setActiveCam(Number(btn.dataset.cam)));
    });

    document.getElementById("spawn-final").addEventListener("click", () => {
      sim.respawn_final_31();
      setActiveCam(0);
    });
    document.getElementById("spawn-rwy").addEventListener("click", () => {
      sim.respawn_runway_31();
      setActiveCam(0);
    });
    document.getElementById("spawn-dtw").addEventListener("click", () => {
      sim.respawn_kdtw_approach();
      setActiveCam(0);
    });
    document.getElementById("spawn-rev").addEventListener("click", () => {
      sim.respawn_kdtw_to_klga();
      setActiveCam(0);
    });
    document.getElementById("spawn-bos").addEventListener("click", () => {
      sim.respawn_kbos_approach();
      setActiveCam(0);
    });
    document.getElementById("spawn-ramp").addEventListener("click", () => {
      sim.respawn_ramp();
      setActiveCam(2);
    });

    todSlider.addEventListener("input", () => {
      const val = parseFloat(todSlider.value);
      todReadout.textContent = formatHours(val);
      sim.set_time_of_day(val);
    });
    wetSlider.addEventListener("input", () => {
      const val = parseFloat(wetSlider.value);
      wetReadout.textContent = `${Math.round(val * 100)}%`;
      sim.set_wetness(val);
    });

    // Manual time-warp selector (Auto / 1x / 5x / 20x)
    const warpBtns = Array.from(document.querySelectorAll("button[data-warp]"));
    warpBtns.forEach((btn) => {
      btn.addEventListener("click", () => {
        const val = parseFloat(btn.dataset.warp || "0");
        sim.set_time_scale_override(val);
        warpBtns.forEach((b) => b.classList.toggle("active", b === btn));
      });
    });

    // Weather preset selector (Clear / Golden / Overcast / Wet Dusk)
    const wxDefs = [
      { tod: 13.5, wet: 0.0 },
      { tod: 16.85, wet: 0.18 },
      { tod: 15.2, wet: 0.42 },
      { tod: 18.35, wet: 0.85 },
    ];
    const wxBtns = Array.from(document.querySelectorAll("button[data-wx]"));
    wxBtns.forEach((btn) => {
      btn.addEventListener("click", () => {
        const idx = parseInt(btn.dataset.wx || "1", 10);
        sim.set_weather_preset(idx);
        const def = wxDefs[idx] || wxDefs[1];
        todSlider.value = String(def.tod);
        todReadout.textContent = formatHours(def.tod);
        wetSlider.value = String(def.wet);
        wetReadout.textContent = `${Math.round(def.wet * 100)}%`;
        wxBtns.forEach((b) => b.classList.toggle("active", b === btn));
      });
    });

    // Arrival summary overlay & replay actions
    const arrivalOverlay = document.getElementById("arrival-overlay");
    const pfdCanvas = document.getElementById("pfd-canvas");
    const pfdCtx = pfdCanvas ? pfdCanvas.getContext("2d") : null;
    function drawPFD(ias, alt, hdg, pitch, roll, vsFpm, activeIcao) {
      if (!pfdCtx || !pfdCanvas) return;
      const w = pfdCanvas.width;
      const h = pfdCanvas.height;
      const cx = w * 0.5;
      const cy = h * 0.48;
      pfdCtx.clearRect(0, 0, w, h);

      // Artificial horizon clipped inside central rounded frame
      pfdCtx.save();
      pfdCtx.beginPath();
      pfdCtx.roundRect(cx - 82, cy - 72, 164, 144, 12);
      pfdCtx.clip();
      pfdCtx.translate(cx, cy);
      pfdCtx.rotate((-roll * Math.PI) / 180);
      const pitchPx = Math.max(-65, Math.min(65, pitch * 2.6));
      pfdCtx.fillStyle = "#1d6fa5";
      pfdCtx.fillRect(-160, -180 + pitchPx, 320, 180);
      pfdCtx.fillStyle = "#6e4728";
      pfdCtx.fillRect(-160, pitchPx, 320, 180);
      pfdCtx.strokeStyle = "rgba(255,255,255,0.92)";
      pfdCtx.lineWidth = 2;
      pfdCtx.beginPath();
      pfdCtx.moveTo(-140, pitchPx);
      pfdCtx.lineTo(140, pitchPx);
      pfdCtx.stroke();
      pfdCtx.lineWidth = 1.2;
      for (const deg of [-20, -10, 10, 20]) {
        const y = pitchPx - deg * 2.6;
        pfdCtx.beginPath();
        pfdCtx.moveTo(-18, y);
        pfdCtx.lineTo(18, y);
        pfdCtx.stroke();
      }
      pfdCtx.restore();

      // Horizon frame border + aircraft datum wings
      pfdCtx.strokeStyle = "rgba(226,232,240,0.55)";
      pfdCtx.lineWidth = 1.4;
      pfdCtx.beginPath();
      pfdCtx.roundRect(cx - 82, cy - 72, 164, 144, 12);
      pfdCtx.stroke();
      pfdCtx.strokeStyle = "#fbbf24";
      pfdCtx.lineWidth = 2.6;
      pfdCtx.beginPath();
      pfdCtx.moveTo(cx - 30, cy);
      pfdCtx.lineTo(cx - 9, cy);
      pfdCtx.lineTo(cx - 9, cy + 5);
      pfdCtx.moveTo(cx + 30, cy);
      pfdCtx.lineTo(cx + 9, cy);
      pfdCtx.lineTo(cx + 9, cy + 5);
      pfdCtx.moveTo(cx - 2, cy);
      pfdCtx.lineTo(cx + 2, cy);
      pfdCtx.stroke();

      // Left IAS tape readout
      pfdCtx.fillStyle = "rgba(15,23,42,0.82)";
      pfdCtx.fillRect(6, cy - 13, 46, 26);
      pfdCtx.strokeStyle = "#38bdf8";
      pfdCtx.lineWidth = 1.2;
      pfdCtx.strokeRect(6, cy - 13, 46, 26);
      pfdCtx.fillStyle = "#4ade80";
      pfdCtx.font = "bold 12px monospace";
      pfdCtx.textAlign = "center";
      pfdCtx.fillText(String(Math.round(ias)), 29, cy + 4);
      pfdCtx.fillStyle = "rgba(203,213,225,0.72)";
      pfdCtx.font = "9px monospace";
      pfdCtx.fillText("IAS KT", 29, cy - 22);

      // Right ALT tape readout + VS FPM
      pfdCtx.fillStyle = "rgba(15,23,42,0.82)";
      pfdCtx.fillRect(w - 54, cy - 13, 48, 26);
      pfdCtx.strokeStyle = "#38bdf8";
      pfdCtx.strokeRect(w - 54, cy - 13, 48, 26);
      pfdCtx.fillStyle = "#4ade80";
      pfdCtx.font = "bold 12px monospace";
      pfdCtx.fillText(String(Math.round(alt)), w - 30, cy + 4);
      pfdCtx.fillStyle = "rgba(203,213,225,0.72)";
      pfdCtx.font = "9px monospace";
      pfdCtx.fillText("ALT FT", w - 30, cy - 22);
      pfdCtx.fillStyle = Math.abs(vsFpm) > 150 ? "#fef08a" : "#cbd5e1";
      pfdCtx.fillText(`${vsFpm >= 0 ? "+" : ""}${Math.round(vsFpm)} FPM`, w - 30, cy + 28);

      // Bottom HDG box + ILS mode hint
      pfdCtx.fillStyle = "rgba(15,23,42,0.88)";
      pfdCtx.fillRect(cx - 32, h - 34, 64, 22);
      pfdCtx.strokeStyle = "#fbbf24";
      pfdCtx.strokeRect(cx - 32, h - 34, 64, 22);
      pfdCtx.fillStyle = "#f8fafc";
      pfdCtx.font = "bold 12px monospace";
      pfdCtx.fillText(`${String(Math.round(hdg) % 360).padStart(3, "0")}°`, cx, h - 19);

      if (alt < 3500) {
        pfdCtx.fillStyle = "#e879f9";
        pfdCtx.font = "bold 10px monospace";
        pfdCtx.fillText(`ILS ${activeIcao}`, cx, 18);
      } else {
        pfdCtx.fillStyle = "#38bdf8";
        pfdCtx.font = "bold 10px monospace";
        pfdCtx.fillText("FL280 CRZ", cx, 18);
      }
    }
    const arrivalReplay = document.getElementById("arrival-replay");
    const arrivalDtw = document.getElementById("arrival-dtw");
    if (arrivalReplay) {
      arrivalReplay.addEventListener("click", () => {
        sim.respawn_runway_31();
        if (arrivalOverlay) arrivalOverlay.style.display = "none";
      });
    }
    if (arrivalDtw) {
      arrivalDtw.addEventListener("click", () => {
        sim.respawn_kdtw_approach();
        if (arrivalOverlay) arrivalOverlay.style.display = "none";
      });
    }

    // Touch-only flight controls (visible on mobile/tablet devices)
    const touchControls = document.getElementById("touch-controls");
    if (touchControls && window.matchMedia && window.matchMedia("(pointer: coarse)").matches) {
      touchControls.style.display = "flex";
      touchControls.querySelectorAll("button[data-key]").forEach((btn) => {
        const code = btn.dataset.key;
        const press = (e) => { e.preventDefault(); sim.set_key(code, true); };
        const release = (e) => { e.preventDefault(); sim.set_key(code, false); };
        btn.addEventListener("pointerdown", press);
        btn.addEventListener("pointerup", release);
        btn.addEventListener("pointercancel", release);
        btn.addEventListener("pointerleave", release);
      });
    }

    // Procedural Web Audio API engine soundscape (zero external files!)
    let audioCtx = null;
    let audioOn = false;
    let jetGain = null;
    let whineOsc = null;
    let whineGain = null;
    let windGain = null;
    const btnAudio = document.getElementById("btn-audio");
    function initAudio() {
      if (audioCtx) return;
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      audioCtx = new AC();
      const bufSize = audioCtx.sampleRate * 2;
      const noiseBuf = audioCtx.createBuffer(1, bufSize, audioCtx.sampleRate);
      const data = noiseBuf.getChannelData(0);
      for (let i = 0; i < bufSize; i++) data[i] = Math.random() * 2 - 1;

      const jetSrc = audioCtx.createBufferSource();
      jetSrc.buffer = noiseBuf;
      jetSrc.loop = true;
      const jetFilter = audioCtx.createBiquadFilter();
      jetFilter.type = "lowpass";
      jetFilter.frequency.value = 340;
      jetGain = audioCtx.createGain();
      jetGain.gain.value = 0.0;
      jetSrc.connect(jetFilter);
      jetFilter.connect(jetGain);
      jetGain.connect(audioCtx.destination);
      jetSrc.start();

      const windSrc = audioCtx.createBufferSource();
      windSrc.buffer = noiseBuf;
      windSrc.loop = true;
      const windFilter = audioCtx.createBiquadFilter();
      windFilter.type = "bandpass";
      windFilter.frequency.value = 920;
      windFilter.Q.value = 0.7;
      windGain = audioCtx.createGain();
      windGain.gain.value = 0.0;
      windSrc.connect(windFilter);
      windFilter.connect(windGain);
      windGain.connect(audioCtx.destination);
      windSrc.start();

      whineOsc = audioCtx.createOscillator();
      whineOsc.type = "triangle";
      whineOsc.frequency.value = 220;
      whineGain = audioCtx.createGain();
      whineGain.gain.value = 0.0;
      whineOsc.connect(whineGain);
      whineGain.connect(audioCtx.destination);
      whineOsc.start();
    }
    if (btnAudio) {
      btnAudio.addEventListener("click", () => {
        initAudio();
        if (!audioCtx) return;
        audioOn = !audioOn;
        if (audioOn && audioCtx.state === "suspended") audioCtx.resume();
        btnAudio.textContent = audioOn ? "🔊 Audio" : "🔇 Audio";
        btnAudio.classList.toggle("active", audioOn);
      });
    }

    let lastTime = performance.now();
    let fpsAccum = 0;
    let fpsFrames = 0;
    let fpsValue = 60;

    function frame(now) {
      const dt = Math.min((now - lastTime) / 1000, 0.05);
      lastTime = now;

      sim.tick(dt);

      fpsAccum += dt;
      fpsFrames += 1;
      if (fpsAccum >= 0.4) {
        fpsValue = Math.round(fpsFrames / fpsAccum);
        fpsAccum = 0;
        fpsFrames = 0;
      }

      hudIas.textContent = String(Math.round(sim.airspeed_kt()));
      hudAlt.textContent = String(Math.round(sim.altitude_ft()));
      hudHdg.textContent = `${String(Math.round(sim.heading_deg()) % 360).padStart(3, "0")}°`;
      hudThr.textContent = `${Math.round(sim.throttle_pct())}%`;
      hudFps.textContent = String(fpsValue);
      const icao = sim.active_icao();
      if (icao !== loadedIcao) {
        loadedIcao = icao;
        loadAirportOrtho(icao);
      }
      if (hudIcao) hudIcao.textContent = icao;
      const tScale = sim.time_scale();
      if (hudWarp) {
        if (tScale > 1.05) {
          hudWarp.textContent = `${Math.round(tScale)}× SPEED`;
          hudWarp.style.display = "inline-block";
        } else {
          hudWarp.style.display = "none";
        }
      }
      if (hudFix) {
        const rem = Math.round(sim.route_nm_remaining());
        hudFix.textContent = `${sim.next_fix()}`;
        if (hudNm) hudNm.textContent = `${rem} NM`;
        if (hudRouteBar) {
          const pct = Math.max(0, Math.min(100, ((436 - rem) / 436) * 100));
          hudRouteBar.style.width = `${pct.toFixed(1)}%`;
        }
        const rev = sim.route_reversed();
        if (hudOrig) hudOrig.textContent = rev ? "KDTW" : "KLGA";
        if (hudDest) hudDest.textContent = rev ? "KLGA" : "KDTW";
      }
      if (arrivalOverlay) {
        arrivalOverlay.style.display = sim.flight_complete() ? "flex" : "none";
      }
      if (pfdCanvas) {
        const showPfd = sim.camera_mode() === 3;
        pfdCanvas.style.display = showPfd ? "block" : "none";
        if (showPfd) {
          drawPFD(
            sim.airspeed_kt(),
            sim.altitude_ft(),
            sim.heading_deg(),
            sim.pitch_deg(),
            sim.roll_deg(),
            sim.vertical_speed_fpm(),
            icao
          );
        }
      }
      if (audioOn && audioCtx && jetGain && whineOsc && whineGain && windGain) {
        const thr = Math.max(0, Math.min(1, sim.throttle_pct() / 100));
        const ias = Math.max(0, Math.min(350, sim.airspeed_kt()));
        const nowT = audioCtx.currentTime;
        jetGain.gain.setTargetAtTime(0.03 + thr * 0.14 + (sim.on_ground() && ias > 12 ? 0.05 : 0.0), nowT, 0.08);
        whineOsc.frequency.setTargetAtTime(190 + thr * 420, nowT, 0.12);
        whineGain.gain.setTargetAtTime(0.008 + thr * 0.025, nowT, 0.08);
        windGain.gain.setTargetAtTime((ias / 300) * 0.055, nowT, 0.12);
      }

      requestAnimationFrame(frame);
    }

    requestAnimationFrame(frame);
  } catch (err) {
    console.error(err);
    statusMsg.textContent = `Initialization error: ${err}`;
  }
}

boot();
