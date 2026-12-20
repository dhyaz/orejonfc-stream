/* ============================================================
   OREJONA FC · OVERLAY 16:9
   Lee los datos del repo en modo solo lectura (copias locales)
   y pinta el marcador, la tabla, el XI y los eventos.
   Expone window.OREGONA_OVERLAY para conectar una API luego.
   ============================================================ */
(() => {
  "use strict";

  /* ── datos base ─────────────────────────────────────────── */
  const D = window.OREGONA_DATA || {};
  const TEAMS = Object.fromEntries((D.teams || []).map(t => [t.id, t]));
  const COMPS = Object.fromEntries((D.comps || []).map(c => [c.id, c]));
  const KITS = window.OREGONA_KITS || {};
  const SQUADS = window.OREGONA_SQUADS || {};
  const FORMATIONS = window.OREGONA_FORMATIONS || {};
  const ROLES = ["POR", "LI", "DFC", "DFC", "LD", "MC", "MC", "MC", "EI", "DC", "ED"];
  const EUROPEAN = new Set(["champions", "europa", "conference"]);
  const COMP_DISPLAY = {
    laliga: "LALIGA EA SPORTS",
    premier: "PREMIER LEAGUE",
    seriea: "SERIE A",
    bundesliga: "BUNDESLIGA",
    ligue1: "LIGUE 1",
    champions: "UEFA CHAMPIONS LEAGUE",
    europa: "UEFA EUROPA LEAGUE",
    conference: "UEFA CONFERENCE LEAGUE"
  };
  const VENUES = {
    barcelona: "SPOTIFY CAMP NOU",
    "real-madrid": "SANTIAGO BERNABÉU",
    "atletico-madrid": "RIYADH AIR METROPOLITANO",
    "athletic-club": "SAN MAMÉS",
    "real-sociedad": "REALE ARENA",
    villarreal: "ESTADIO DE LA CERÁMICA",
    "real-betis": "BENITO VILLAMARÍN",
    sevilla: "RAMÓN SÁNCHEZ-PIZJUÁN",
    valencia: "MESTALLA",
    "manchester-city": "ETIHAD STADIUM",
    arsenal: "EMIRATES STADIUM",
    "bayern-munchen": "ALLIANZ ARENA",
    psg: "PARC DES PRINCES",
    inter: "GIUSEPPE MEAZZA",
    "ac-milan": "GIUSEPPE MEAZZA",
    juventus: "ALLIANZ STADIUM",
    napoli: "DIEGO ARMANDO MARADONA"
  };
  const CODES = {
    barcelona: "BAR", "real-madrid": "RMA", "atletico-madrid": "ATM", "athletic-club": "ATH",
    "real-sociedad": "RSO", villarreal: "VIL", "real-betis": "BET", sevilla: "SEV", valencia: "VAL",
    celta: "CEL", "rayo-vallecano": "RAY", osasuna: "OSA", getafe: "GET", espanyol: "ESP",
    alaves: "ALA", levante: "LEV", elche: "ELC", "deportivo-la-coruna": "DEP", malaga: "MGA",
    "racing-santander": "RAC", "manchester-city": "MCI", arsenal: "ARS", liverpool: "LIV",
    chelsea: "CHE", "manchester-united": "MUN", tottenham: "TOT", newcastle: "NEW",
    "aston-villa": "AVL", "west-ham": "WHU", everton: "EVE", brighton: "BHA",
    "bayern-munchen": "FCB", "borussia-dortmund": "BVB", "bayer-leverkusen": "B04",
    "rb-leipzig": "RBL", "eintracht-frankfurt": "SGE", psg: "PSG", marseille: "OM",
    monaco: "ASM", lyon: "OL", lille: "LIL", nice: "NIC", lens: "RCL", rennes: "REN",
    inter: "INT", "ac-milan": "MIL", juventus: "JUV", napoli: "NAP", roma: "ROM",
    lazio: "LAZ", atalanta: "ATA", fiorentina: "FIO", bologna: "BOL"
  };
  const POWER = {
    "real-madrid": 100, barcelona: 99, "manchester-city": 98, "bayern-munchen": 97,
    psg: 96, arsenal: 95, liverpool: 94, inter: 93, "atletico-madrid": 92,
    "ac-milan": 90, juventus: 89, napoli: 88, "borussia-dortmund": 87,
    "bayer-leverkusen": 86, chelsea: 85, "manchester-united": 84,
    tottenham: 83, newcastle: 82, atalanta: 81, roma: 80, lazio: 79,
    sevilla: 78, "real-sociedad": 77, "athletic-club": 76, villarreal: 75,
    "real-betis": 74, valencia: 73, "eintracht-frankfurt": 72,
    "rb-leipzig": 71, marseille: 70, monaco: 69, lyon: 68, lille: 67,
    "aston-villa": 66, "west-ham": 65, celta: 64, "rayo-vallecano": 63,
    osasuna: 62, getafe: 61, espanyol: 60, alaves: 59, levante: 58, elche: 57
  };
  const DEMO_POINTS = [38, 36, 34, 31, 30, 28, 27, 25, 24, 22, 21, 20, 18, 17, 15, 14, 12, 11, 9, 7];
  const DEMO_DG = [26, 21, 18, 14, 12, 10, 8, 7, 5, 4, 2, 1, 0, -1, -3, -4, -6, -8, -11, -15];
  const DEFAULT_KIT = { a: "#8a1c2b", sleeve: "#8a1c2b", trim: "#f1e4bd", num: "#fff7dc" };
  const GK_KIT = { a: "#2fae52", sleeve: "#2fae52", trim: "#0f4d22", num: "#fff7dc" };
  const IVORY = "#f1e4bd";

  /* ── utilidades ─────────────────────────────────────────── */
  const $ = id => document.getElementById(id);
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const nat = img => [img.naturalWidth || img.width || 100, img.naturalHeight || img.height || 100];
  const wait = ms => new Promise(res => setTimeout(res, ms));
  const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const normTxt = s => String(s ?? "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().trim();
  const teamOf = id => TEAMS[id] || null;
  const teamName = id => (teamOf(id)?.short || teamOf(id)?.name || id || "").toUpperCase();
  const fullName = id => (teamOf(id)?.name || teamOf(id)?.short || id || "").toUpperCase();
  const codeOf = id => {
    const t = teamOf(id);
    if (!t) return "—";
    if (CODES[id]) return CODES[id];
    const words = t.name.replace(/[^A-Za-zÀ-ÿ ]/g, "").split(/\s+/).filter(Boolean);
    return (words.map(w => w[0]).join("").slice(0, 3) || t.short.slice(0, 3)).toUpperCase();
  };
  const COMP_EXTRA = { id: null, name: "", logo: "" };
  const compLabel = id => COMP_DISPLAY[id]
    || (COMP_EXTRA.id === id && COMP_EXTRA.name)
    || COMPS[id]?.name || COMPS[id]?.label || "COMPETICIÓN";
  const shortPlayer = name => {
    const parts = String(name || "").trim().split(/\s+/);
    if (parts.length <= 1) return parts[0] || "";
    return parts.slice(-2).join(" ");
  };
  function hash(str) {
    let h = 2166136261;
    for (let i = 0; i < str.length; i++) { h ^= str.charCodeAt(i); h = Math.imul(h, 16777619); }
    return Math.abs(h);
  }
  function fmtClock(sec) {
    const s = Math.max(0, Math.ceil(sec));
    return String(Math.floor(s / 60)).padStart(2, "0") + ":" + String(s % 60).padStart(2, "0");
  }

  /* ── imágenes ───────────────────────────────────────────── */
  const images = new Map();
  function loadImg(src) {
    if (!src) return Promise.resolve(null);
    if (images.has(src)) return images.get(src);
    const p = new Promise(resolve => {
      const img = new Image();
      let done = false;
      const finish = v => { if (!done) { done = true; resolve(v); } };
      img.onload = () => finish(img);
      img.onerror = () => {
        // No cachear el fallo para siempre: se reintenta más tarde.
        setTimeout(() => { if (images.get(src) === p) images.delete(src); }, 20000);
        finish(null);
      };
      setTimeout(() => {
        if (!done) {
          if (images.get(src) === p) images.delete(src);
          finish(null);
        }
      }, 8000);
      img.referrerPolicy = "no-referrer";
      img.src = assetUrl(src);
    });
    images.set(src, p);
    return p;
  }

  /* Escudo de respaldo (monograma) para clubes ad-hoc o feed sin logo. */
  function monogramSvg(team, fallbackId) {
    const raw = team?.short || team?.name || fallbackId || "?";
    const label = String(raw).replace(/[^A-Za-z0-9]/g, "").slice(0, 3).toUpperCase() || "?";
    const hue = hash(team?.id || fallbackId || label) % 360;
    const fs = label.length > 2 ? 19 : 22;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${hue},48%,36%)"/><stop offset="1" stop-color="hsl(${hue},48%,15%)"/></linearGradient></defs><circle cx="32" cy="32" r="29" fill="url(#g)" stroke="#f1e4bd" stroke-width="2.6"/><circle cx="32" cy="32" r="24" fill="none" stroke="rgba(241,228,189,.35)" stroke-width="1"/><text x="32" y="33" text-anchor="middle" dominant-baseline="central" font-family="Manrope,Segoe UI,Arial,sans-serif" font-weight="800" font-size="${fs}" fill="#f1e4bd" letter-spacing=".5">${esc(label)}</text></svg>`;
  }
  function monogramDataUri(team, fallbackId) {
    return "data:image/svg+xml;charset=utf-8," + encodeURIComponent(monogramSvg(team, fallbackId));
  }
  const crestSrc = (team, fallbackId) => (team && team.src) ? assetUrl(team.src) : monogramDataUri(team, fallbackId);
  function wireImgFallbacks(root) {
    if (!root) return;
    root.querySelectorAll("img[data-mono]").forEach(img => {
      img.addEventListener("error", () => {
        if (img.dataset.fb === "1") return;
        img.dataset.fb = "1";
        img.src = img.dataset.mono;
      });
    });
  }
  function setImgCrest(img, team, fallbackId) {
    if (!img) return;
    img.dataset.mono = monogramDataUri(team, fallbackId);
    img.dataset.fb = "";
    img.src = crestSrc(team, fallbackId);
    if (img.dataset.wired === "1") return;
    img.dataset.wired = "1";
    img.addEventListener("error", () => {
      if (img.dataset.fb === "1") return;
      img.dataset.fb = "1";
      img.src = img.dataset.mono;
    });
  }
  const crestCache = new Map();
  async function crestCanvasFor(teamId, size) {
    const team = teamOf(teamId);
    const key = `${teamId}|${size}|${team?.src || ""}`;
    let entry = crestCache.get(key);
    if (!entry) {
      entry = (async () => {
        let img = await loadImg(team?.src);
        if (!img) img = await loadImg(monogramDataUri(team, teamId));
        if (!img) return null;
        return crestCanvas(img, size);
      })();
      crestCache.set(key, entry);
    }
    const canvas = await entry;
    return canvas ? copyCanvas(canvas) : null;
  }

  /* ── motor 3D de Orejona FC (adaptado de plantilla-11.html) ─ */
  function makeCanvas(w, h) {
    const c = document.createElement("canvas");
    c.width = Math.max(2, Math.round(w));
    c.height = Math.max(2, Math.round(h));
    return c;
  }
  function copyCanvas(src) {
    const c = makeCanvas(src.width, src.height);
    c.getContext("2d").drawImage(src, 0, 0);
    c.style.cssText = src.style.cssText;
    return c;
  }
  function tinted(src, w, h, color, alpha = 1) {
    const c = makeCanvas(w, h);
    const x = c.getContext("2d");
    x.drawImage(src, 0, 0, w, h);
    x.globalCompositeOperation = "source-in";
    x.globalAlpha = alpha;
    x.fillStyle = color;
    x.fillRect(0, 0, w, h);
    return c;
  }
  function shaded(face, w, h, amount) {
    const c = makeCanvas(w, h);
    const x = c.getContext("2d");
    x.drawImage(face, 0, 0);
    x.globalCompositeOperation = "source-atop";
    x.fillStyle = `rgba(8,6,3,${amount})`;
    x.fillRect(0, 0, w, h);
    return c;
  }
  function equalFit(nw, nh, boxW, boxH) {
    const ratio = nw / nh;
    const size = Math.min(boxW, boxH) * 0.9;
    let w = size * Math.sqrt(ratio);
    let h = size / Math.sqrt(ratio);
    const k = Math.min(1, (boxW * 1.05) / w, (boxH * 1.09) / h);
    w *= k; h *= k;
    return { x: (boxW - w) / 2, y: (boxH - h) / 2, w, h };
  }
  function render3d(drawFace, fit, boxW, boxH, with3d, opt = {}) {
    const s = opt.scale ?? 2;
    const pad = opt.pad ?? 14;
    const W = Math.round((boxW + pad * 2) * s);
    const H = Math.round((boxH + pad * 2) * s);
    const out = makeCanvas(W, H);
    const ctx = out.getContext("2d");
    const fw = Math.max(2, Math.round(fit.w * s));
    const fh = Math.max(2, Math.round(fit.h * s));
    const ox = Math.round((pad + fit.x) * s);
    const oy = Math.round((pad + fit.y) * s);

    const face = makeCanvas(fw, fh);
    const f = face.getContext("2d");
    f.imageSmoothingQuality = "high";
    drawFace(f, fw, fh);

    if (!with3d) {
      ctx.save();
      ctx.shadowColor = "rgba(0,0,0,.55)";
      ctx.shadowBlur = 10 * s;
      ctx.shadowOffsetY = 6 * s;
      ctx.drawImage(face, ox, oy);
      ctx.restore();
      return out;
    }

    const minSide = Math.min(fit.w, fit.h);
    const depth = Math.max(opt.minDepth ?? 4, Math.round(minSide * (opt.depthK ?? 0.06))) * s;
    const black = tinted(face, fw, fh, "#000");

    ctx.save();
    ctx.shadowColor = "rgba(0,0,0,.7)";
    ctx.shadowBlur = 9 * s;
    ctx.shadowOffsetX = W * 3;
    ctx.shadowOffsetY = depth + 4 * s;
    ctx.drawImage(black, ox - W * 3, oy);
    ctx.shadowColor = "rgba(0,0,0,.5)";
    ctx.shadowBlur = 3 * s;
    ctx.shadowOffsetY = depth + 1.5 * s;
    ctx.drawImage(black, ox - W * 3, oy);
    ctx.restore();

    const deep = shaded(face, fw, fh, 0.78);
    const mid = shaded(face, fw, fh, 0.55);
    const step = depth > 8 ? 2 : 1;
    for (let i = depth; i >= 1; i -= step) {
      ctx.drawImage(i > depth * 0.35 ? deep : mid, ox, oy + i);
    }
    ctx.drawImage(tinted(face, fw, fh, opt.lip ?? "#f1e4bd", 0.85), ox, oy + Math.max(1, Math.round(1.2 * s)));

    const rim = Math.max(2, Math.round(minSide * 0.016 * s * (opt.rim ?? 1)));
    const bevel = (color, dx, dy, alpha) => {
      const layer = tinted(face, fw, fh, color);
      const lx = layer.getContext("2d");
      lx.globalCompositeOperation = "destination-out";
      lx.drawImage(black, dx, dy);
      f.save();
      f.globalCompositeOperation = "source-atop";
      f.globalAlpha = alpha * (opt.bevel ?? 1) * (color === "#000" ? (opt.dark ?? 1) : 1);
      f.drawImage(layer, 0, 0);
      f.restore();
    };
    bevel("#fff", rim * 2, rim * 2, 0.16);
    bevel("#fff", rim, rim, 0.5);
    bevel("#000", -rim * 2, -rim * 2, 0.22);
    bevel("#000", -rim, -rim, 0.5);

    f.save();
    f.globalCompositeOperation = "source-atop";
    const g = f.createLinearGradient(0, 0, fw * 0.62, fh);
    g.addColorStop(0, "rgba(255,255,255,0.46)");
    g.addColorStop(0.26, "rgba(255,255,255,0.12)");
    g.addColorStop(0.46, "rgba(255,255,255,0)");
    g.addColorStop(1, `rgba(0,0,0,${opt.shade ?? 0.34})`);
    f.fillStyle = g;
    f.fillRect(0, 0, fw, fh);
    const dome = f.createRadialGradient(fw * 0.32, fh * 0.16, 0, fw * 0.32, fh * 0.16, Math.max(fw, fh) * 0.5);
    dome.addColorStop(0, `rgba(255,255,255,${0.3 * (opt.bevel ?? 1)})`);
    dome.addColorStop(1, "rgba(255,255,255,0)");
    f.fillStyle = dome;
    f.fillRect(0, 0, fw, fh);
    f.restore();

    ctx.save();
    ctx.shadowColor = opt.glow ?? "rgba(241,228,189,0.35)";
    ctx.shadowBlur = 2 * s;
    ctx.drawImage(face, ox, oy);
    ctx.restore();
    return out;
  }

  function crestCanvas(img, size) {
    const pad = Math.max(7, Math.round(size * 0.2), 18);
    const [nw, nh] = nat(img);
    const c = render3d(
      (f, fw, fh) => f.drawImage(img, 0, 0, fw, fh),
      equalFit(nw, nh, size, size),
      size, size, true,
      { minDepth: Math.max(4, Math.round(size * 0.06)), depthK: 0, scale: 2, pad, rim: 1 }
    );
    c.style.width = (size + pad * 2) + "px";
    c.style.height = (size + pad * 2) + "px";
    return c;
  }
  function markCanvas(img, maxHeight = 84, maxWidth = 112) {
    const pad = 16;
    const [nw, nh] = nat(img);
    const k = Math.min(maxWidth / nw, maxHeight / nh);
    const w = Math.max(2, nw * k), h = Math.max(2, nh * k);
    const c = render3d(
      (f, fw, fh) => f.drawImage(img, 0, 0, fw, fh),
      { x: 0, y: 0, w, h }, w, h, true,
      { minDepth: 4, depthK: 0.05, scale: 2, pad, rim: 0.9 }
    );
    c.style.width = Math.round(w + pad * 2) + "px";
    c.style.height = Math.round(h + pad * 2) + "px";
    return c;
  }
  function logoCanvas(img, height, crop = 1) {
    const pad = 6;
    const [nw, nh] = nat(img);
    const srcH = Math.max(2, nh * crop);
    const h = height, w = h * nw / srcH;
    const c = render3d(
      (f, fw, fh) => f.drawImage(img, 0, 0, nw, srcH, 0, 0, fw, fh),
      { x: 0, y: 0, w, h }, w, h, true,
      { minDepth: 4, depthK: 0.05, scale: 2, pad, rim: 1.05 }
    );
    c.style.width = Math.round(w + pad * 2) + "px";
    c.style.height = Math.round(h + pad * 2) + "px";
    return c;
  }

  /* Recorte 3D de una parte del logo (cresta o wordmark) para poder
     recomponer el lockup horizontal sin duplicar el lettering. */
  function sliceCanvas(img, sx, sy, sw, sh, height) {
    const pad = 6;
    const h = height, w = h * sw / sh;
    const c = render3d(
      (f, fw, fh) => f.drawImage(img, sx, sy, sw, sh, 0, 0, fw, fh),
      { x: 0, y: 0, w, h }, w, h, true,
      { minDepth: 4, depthK: 0.05, scale: 2, pad, rim: 1.05 }
    );
    c.style.width = Math.round(w + pad * 2) + "px";
    c.style.height = Math.round(h + pad * 2) + "px";
    return c;
  }

  /* ── texto 3D real (mismo motor que los escudos) ─────────── */  function paintText3d(el, opt = {}) {
    if (!el || !el.isConnected) return null;
    const cs = getComputedStyle(el);
    if (cs.display === "none" || cs.visibility === "hidden") return null;
    let text = String(el.dataset.txt ?? el.textContent ?? "").trim();
    if (!text) return null;
    if (cs.textTransform === "uppercase") text = text.toUpperCase();
    const size = parseFloat(cs.fontSize) || 16;
    const family = cs.fontFamily;
    const weight = cs.fontWeight || "400";
    const spacing = parseFloat(cs.letterSpacing) || 0;
    const boxW = Math.round(el.clientWidth);
    const boxH = Math.round(el.clientHeight);
    if (boxW < 5 || boxH < 5) return null;
    const align = opt.align || (cs.textAlign === "right" ? "right" : cs.textAlign === "center" ? "center" : "left");

    const fontOf = s => `${weight} ${s}px ${family}`;
    const meter = makeCanvas(8, 8).getContext("2d");
    meter.font = fontOf(size);
    const chars = [...text];
    const gaps = spacing ? spacing * Math.max(0, chars.length - 1) : 0;
    const fontW = meter.measureText(text).width + gaps;
    let fitSize = size;
    if (fontW > boxW - 2) fitSize = Math.max(6, size * ((boxW - 2) / fontW));

    const sig = [text, size, fitSize, boxW, boxH, align, family, weight, spacing].join("|");
    const current = [...el.children].find(c => c.classList && c.classList.contains("t3d-canvas"));
    if (el.dataset.t3dsig === sig && current) return current;
    el.dataset.t3dsig = sig;

    const m = Math.max(4, Math.round(size * 0.18));
    const pad = Math.max(m, Math.round(size * 0.26), 18);
    const fit = { x: -m, y: -m, w: boxW + m * 2, h: boxH + m * 2 };

    const canvas = render3d((f, fw, fh) => {
      f.scale(fw / fit.w, fh / fit.h);
      f.font = fontOf(fitSize);
      f.fillStyle = IVORY;
      f.textBaseline = "middle";
      const y = m + boxH / 2;
      if (spacing) {
        const ws = chars.map(ch => f.measureText(ch).width);
        const total = ws.reduce((a, b) => a + b, 0) + spacing * Math.max(0, chars.length - 1);
        let x = align === "right" ? m + boxW - total : align === "center" ? m + (boxW - total) / 2 : m;
        f.textAlign = "left";
        chars.forEach((ch, i) => { f.fillText(ch, x, y); x += ws[i] + spacing; });
      } else {
        f.textAlign = align;
        const x = align === "right" ? m + boxW : align === "center" ? m + boxW / 2 : m;
        f.fillText(text, x, y);
      }
    }, fit, boxW, boxH, true, {
      minDepth: opt.minDepth ?? Math.max(2, Math.round(size * 0.13)),
      depthK: opt.depthK ?? 0.035,
      scale: opt.scale ?? 2,
      pad,
      rim: opt.rim ?? 1,
      shade: opt.shade ?? 0.3
    });

    canvas.className = "t3d-canvas" + (opt.cls ? " " + opt.cls : "");
    canvas.style.left = (-pad) + "px";
    canvas.style.top = (-pad) + "px";
    canvas.style.width = (boxW + pad * 2) + "px";
    canvas.style.height = (boxH + pad * 2) + "px";
    if (current) current.replaceWith(canvas);
    else el.appendChild(canvas);
    el.classList.add("is-3d");
    return canvas;
  }

  function paintDisplayTexts() {
    paintText3d($("homeName"), { align: "left" });
    paintText3d($("awayName"), { align: "right" });
    paintText3d($("scoreHome"), { align: "center" });
    paintText3d($("scoreAway"), { align: "center" });
    const colon = document.querySelector(".sb-score > i");
    if (colon) paintText3d(colon, { align: "center", minDepth: 5 });
    paintText3d($("sbMinute"), { align: "center", minDepth: 5 });
    paintText3d($("compName"), { align: "left" });
    paintText3d($("tableComp"), { align: "left" });
    paintText3d($("lnName"), { align: "left" });
  }

  function jerseyFace(k) {
    return (f, fw, fh) => {
      const X = x => (x + 72) / 144 * fw, Y = y => y / 118 * fh, body = new Path2D();
      [[-22, 0], [-46, 8], [-72, 36], [-57, 58], [-42, 45], [-42, 118], [42, 118], [42, 45], [57, 58], [72, 36], [46, 8], [22, 0]]
        .forEach(([x, y], i) => i ? body.lineTo(X(x), Y(y)) : body.moveTo(X(x), Y(y)));
      body.quadraticCurveTo(X(0), Y(24), X(-22), Y(0));
      body.closePath();
      f.save(); f.clip(body);
      if (k.stripes) {
        const n = k.stripes;
        for (let i = 0; i < n; i++) { f.fillStyle = i % 2 ? k.b : k.a; f.fillRect(fw * i / n - 1, 0, fw / n + 2, fh); }
      } else { f.fillStyle = k.a; f.fillRect(0, 0, fw, fh); }
      f.fillStyle = k.sleeve || k.a; f.strokeStyle = k.trim; f.lineWidth = fw * .03;
      [-1, 1].forEach(s => {
        f.beginPath();
        [[46, 8], [72, 36], [57, 58], [42, 45]].forEach(([x, y], i) => i ? f.lineTo(X(s * x), Y(y)) : f.moveTo(X(s * x), Y(y)));
        f.closePath(); f.fill();
        f.beginPath(); f.moveTo(X(s * 72), Y(36)); f.lineTo(X(s * 57), Y(58)); f.stroke();
      });
      let gr = f.createLinearGradient(0, 0, fw, 0);
      gr.addColorStop(0, "rgba(0,0,0,.44)"); gr.addColorStop(.16, "rgba(0,0,0,.12)");
      gr.addColorStop(.34, "rgba(255,255,255,.22)"); gr.addColorStop(.52, "rgba(255,255,255,0)");
      gr.addColorStop(.84, "rgba(0,0,0,.16)"); gr.addColorStop(1, "rgba(0,0,0,.48)");
      f.fillStyle = gr; f.fillRect(0, 0, fw, fh);
      gr = f.createLinearGradient(0, Y(30), 0, fh);
      gr.addColorStop(0, "rgba(0,0,0,0)"); gr.addColorStop(1, "rgba(0,0,0,.3)");
      f.fillStyle = gr; f.fillRect(0, Y(30), fw, fh);
      f.lineCap = "round";
      [-1, 1].forEach(s => {
        f.strokeStyle = "rgba(0,0,0,.42)"; f.lineWidth = fw * .035;
        f.shadowColor = "rgba(0,0,0,.5)"; f.shadowBlur = fw * .04;
        f.beginPath(); f.moveTo(X(s * 46), Y(8)); f.lineTo(X(s * 42), Y(45)); f.lineTo(X(s * 42), Y(76)); f.stroke();
        f.shadowBlur = 0;
        f.strokeStyle = "rgba(255,255,255,.38)"; f.lineWidth = fw * .022;
        f.beginPath(); f.moveTo(X(s * 24), Y(3)); f.lineTo(X(s * 46), Y(10)); f.stroke();
        [[30, 52, 36, 100], [18, 64, 22, 106]].forEach(([x0, y0, x1, y1], j) => {
          f.strokeStyle = j ? "rgba(255,255,255,.13)" : "rgba(0,0,0,.17)";
          f.lineWidth = fw * .03;
          f.beginPath(); f.moveTo(X(s * x0), Y(y0));
          f.quadraticCurveTo(X(s * (x0 + 8)), Y((y0 + y1) / 2), X(s * x1), Y(y1)); f.stroke();
        });
      });
      f.strokeStyle = "rgba(0,0,0,.35)"; f.lineWidth = fw * .05;
      f.shadowColor = "rgba(0,0,0,.5)"; f.shadowBlur = fw * .05;
      f.beginPath(); f.moveTo(X(-18), Y(5)); f.quadraticCurveTo(X(0), Y(30), X(18), Y(5)); f.stroke();
      f.shadowBlur = 0;
      f.fillStyle = "rgba(0,0,0,.2)"; f.fillRect(0, Y(108), fw, fh);
      f.fillStyle = "rgba(255,255,255,.18)"; f.fillRect(0, Y(107), fw, fh * .012);
      f.restore();
      f.strokeStyle = k.trim; f.lineWidth = fw * .04; f.lineCap = "round";
      f.beginPath(); f.moveTo(X(-22), Y(0)); f.quadraticCurveTo(X(0), Y(24), X(22), Y(0)); f.stroke();
    };
  }
  function jerseyCanvas(kit, size = 58) {
    const pad = 8;
    const c = render3d(
      jerseyFace(kit),
      { x: 0, y: 2, w: size, h: size * 0.86 },
      size, size, true,
      { minDepth: 2, depthK: 0, scale: 2, pad, shade: .4, bevel: 1.1, rim: 1.2, dark: 1.2, lip: kit.a, glow: "rgba(255,247,220,.18)" }
    );
    c.style.width = (size + pad * 2) + "px";
    c.style.height = (size + pad * 2) + "px";
    return c;
  }
  // Las imágenes DLS son 160×160 con la camiseta centrada en una caja fija.
  // Recortamos ese margen transparente (12,17 · 136×128) para que la prenda
  // ocupe el espacio real y no parezca pequeña dentro del XI.
  const KIT_CROP = { x: 12 / 160, y: 17 / 160, w: 136 / 160, h: 128 / 160 };
  function kitImageCanvas(img, size = 58) {
    const pad = 6;
    const [nw, nh] = nat(img);
    const sx = Math.round(nw * KIT_CROP.x);
    const sy = Math.round(nh * KIT_CROP.y);
    const sw = Math.max(2, Math.round(nw * KIT_CROP.w));
    const sh = Math.max(2, Math.round(nh * KIT_CROP.h));
    const aspect = sw / sh;
    const boxW = size * 1.04, boxH = size;
    let w = boxW, h = w / aspect;
    if (h > boxH) { h = boxH; w = h * aspect; }
    const fit = { x: (boxW - w) / 2, y: (boxH - h) / 2, w, h };
    const c = render3d(
      (f, fw, fh) => f.drawImage(img, sx, sy, sw, sh, 0, 0, fw, fh),
      fit, boxW, boxH, true,
      { minDepth: 2, depthK: 0, scale: 2, pad, shade: .26, bevel: .8, rim: .7, dark: .9, lip: "#f1e4bd", glow: "rgba(255,247,220,.16)" }
    );
    c.style.width = Math.round(boxW + pad * 2) + "px";
    c.style.height = Math.round(boxH + pad * 2) + "px";
    return c;
  }
  function kitFromCrest(img) {
    try {
      const c = makeCanvas(40, 40), x = c.getContext("2d", { willReadFrequently: true });
      x.drawImage(img, 0, 0, 40, 40);
      const d = x.getImageData(0, 0, 40, 40).data, m = new Map();
      for (let i = 0; i < d.length; i += 4) {
        if (d[i + 3] < 200) continue;
        const r = d[i], g = d[i + 1], b = d[i + 2];
        const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
        if (mn > 225 || mx < 45) continue;
        const k = (r >> 5) + "," + (g >> 5) + "," + (b >> 5);
        const e = m.get(k) || [0, 0, 0, 0, mx - mn];
        e[0] += r; e[1] += g; e[2] += b; e[3]++; m.set(k, e);
      }
      const top = [...m.values()].sort((p, q) => q[3] * (1 + q[4] / 128) - p[3] * (1 + p[4] / 128));
      const col = e => [Math.round(e[0] / e[3]), Math.round(e[1] / e[3]), Math.round(e[2] / e[3])];
      if (!top.length) throw 0;
      const a = col(top[0]), b = top[1] ? col(top[1]) : [241, 228, 189];
      const lum = .299 * a[0] + .587 * a[1] + .114 * a[2];
      return { a: `rgb(${a})`, sleeve: `rgb(${a})`, trim: `rgb(${b})`, num: lum > 150 ? "#14110a" : "#fff7dc" };
    } catch (e) { return DEFAULT_KIT; }
  }

  /* ── estado ─────────────────────────────────────────────── */
  const q = new URLSearchParams(location.search);
  /* Backend en vivo: mismo origen si lo sirve server.py; en GitHub Pages
     (https) apunta al backend local, o al indicado con ?backend=… */
  const backendBase = (() => {
    const raw = (q.get("backend") || "").replace(/\/+$/, "");
    if (raw) return raw;
    try {
      const saved = (localStorage.getItem("orejona.backend") || "").replace(/\/+$/, "");
      if (saved) return saved;
    } catch (e) { /* sin almacenamiento */ }
    if (/^https?:$/.test(location.protocol) && !/^(127\.0\.0\.1|localhost)$/.test(location.hostname)) return "http://127.0.0.1:8124";
    return "";
  })();
  const assetUrl = u => {
    const s = String(u || "");
    return (backendBase && s.startsWith("/api/")) ? backendBase + s : s;
  };
  const pickTeam = id => (id && TEAMS[id] ? id : null);

  let homeId = pickTeam(q.get("home")) || "barcelona";
  let awayId = pickTeam(q.get("away")) || "real-madrid";
  if (homeId === awayId) awayId = homeId === "real-madrid" ? "barcelona" : "real-madrid";

  const homeTeam = teamOf(homeId);
  const defaultComp = (homeTeam?.leagues || []).find(l => COMPS[l]) || "laliga";
  const compId = COMPS[q.get("comp")] ? q.get("comp") : defaultComp;
  const isEuro = EUROPEAN.has(compId);
  const defaultRound = isEuro ? 5 : 14;

  function parseScore(v, fallback) {
    if (Array.isArray(v)) return [Math.max(0, +v[0] || 0), Math.max(0, +v[1] || 0)];
    const m = String(v || "").match(/(\d+)\D+(\d+)/);
    return m ? [+m[1], +m[2]] : fallback.slice();
  }
  function parsePens(v) {
    if (v === null || v === undefined || v === "" || v === false) return null;
    if (Array.isArray(v)) return [+v[0] || 0, +v[1] || 0];
    const m = String(v).match(/(\d+)\D+(\d+)/);
    return m ? [+m[1], +m[2]] : null;
  }

  const qRoundRaw = q.get("round");
  const initRound = qRoundRaw === null ? defaultRound
    : (qRoundRaw.trim() === "" ? null : (parseInt(qRoundRaw, 10) > 0 ? parseInt(qRoundRaw, 10) : null));
  let addedLock = null;      // tiempo añadido manual: { half, base, activeAt }
  const STATE = {
    comp: compId,
    home: homeId,
    away: awayId,
    score: parseScore(q.get("score"), [2, 1]),
    minute: clamp(parseInt(q.get("min"), 10) || 67, 0, 120),
    added: clamp(parseInt(q.get("added"), 10) || 0, 0, 30),
    addedMax: clamp(parseInt(q.get("addedMax"), 10) || 20, 1, 30),
    pens: parsePens(q.get("pens")),
    round: initRound,
    phase: (q.get("phase") || "").toUpperCase(),
    phaseShort: (q.get("phaseShort") || "").toUpperCase(),
    date: (q.get("date") || "06 DIC 2026").toUpperCase(),
    kickoff: q.get("kickoff") || "21:00",
    venue: (q.get("venue") || VENUES[homeId] || "SEDE POR CONFIRMAR").toUpperCase(),
    status: (q.get("status") || "LIVE").toUpperCase(),
    homeKit: q.get("kitHome") || "home",
    awayKit: q.get("kitAway") || "away",
    rotate: Math.max(0, parseInt(q.get("rotate"), 10) || 120),
    tick: q.get("tick") !== "0",
    events: null,
    stats: null,
    table: null,
    noTable: false,
    noStats: false,
    clock: null,
    live: false,
    customEvents: false,
    customStats: false
  };
  if (q.get("compName")) {
    COMP_EXTRA.id = STATE.comp;
    COMP_EXTRA.name = q.get("compName").toUpperCase();
    COMP_EXTRA.logo = q.get("compLogo") || "";
  }
  if (STATE.added > 0) {
    const initMax = STATE.minute > 45 ? STATE.addedMax : Math.min(10, STATE.addedMax);
    STATE.added = Math.min(STATE.added, initMax);
    addedLock = { half: clockHalfForState(), base: STATE.added, activeAt: null };
  }
  let activeSide = q.get("side") === "away" ? "away" : "home";
  let rotateLeft = STATE.rotate;
  let rotating = false;
  let clockTimer = 0;
  let manualAt = 0;        // última vez que el panel tomó control manual
  let backendPaused = false; // SSE: seguimiento en pausa desde el panel

  /* ── datos de demostración ──────────────────────────────── */
  function isClassic() {
    return (STATE.home === "barcelona" && STATE.away === "real-madrid") ||
           (STATE.home === "real-madrid" && STATE.away === "barcelona");
  }
  function classicEvents() {
    const swap = STATE.home === "real-madrid";
    const h = swap ? "away" : "home", a = swap ? "home" : "away";
    return [
      { min: 23, type: "goal", side: h, player: "Lamine Yamal", detail: "Asist. Pedri" },
      { min: 41, type: "pen", side: a, player: "Kylian Mbappé", detail: "Penalti" },
      { min: 54, type: "yellow", side: h, player: "Pedri", detail: "Falta táctica" },
      { min: 58, type: "goal", side: h, player: "Raphinha", detail: "Asist. Balde" },
      { min: 62, type: "disallowed", side: a, player: "Kylian Mbappé", detail: "Gol anulado" },
      { min: 63, type: "var", side: a, player: "VAR", detail: "Fuera de juego" },
      { min: 66, type: "red", side: a, player: "Aurélien Tchouaméni", detail: "Roja directa" }
    ];
  }
  function squadPlayer(id, idx) {
    const sq = SQUADS[id];
    if (!sq) return teamOf(id)?.short || "GOL";
    const num = sq.xi[Math.min(idx, sq.xi.length - 1)];
    const p = sq.p.find(x => x[0] === num);
    return p ? p[1] : (teamOf(id)?.short || "GOL");
  }
  function demoEvents() {
    if (isClassic()) return classicEvents();
    const evs = [];
    const [sh, sa] = STATE.score;
    const times = [12, 27, 38, 51, 64, 78, 86];
    let ti = 0;
    for (let i = 0; i < sh; i++) evs.push({ min: times[ti++] || 20 + i * 9, type: "goal", side: "home", player: squadPlayer(STATE.home, 8 + i), detail: "" });
    for (let i = 0; i < sa; i++) evs.push({ min: times[ti++] || 33 + i * 11, type: "goal", side: "away", player: squadPlayer(STATE.away, 8 + i), detail: "" });
    if (evs.length < 6) {
      evs.push({ min: 36, type: "yellow", side: "home", player: squadPlayer(STATE.home, 5), detail: "Falta táctica" });
      evs.push({ min: 61, type: "yellow", side: "away", player: squadPlayer(STATE.away, 5), detail: "Falta táctica" });
      evs.push({ min: 71, type: "sub", side: "home", player: squadPlayer(STATE.home, 6), detail: "Entra por " + squadPlayer(STATE.home, 7) });
    }
    return evs.filter(e => e.min <= STATE.minute).sort((a, b) => a.min - b.min).slice(0, 7);
  }
  function demoStats() {
    if (isClassic()) {
      return { possession: [57, 43], shots: [13, 9], onTarget: [6, 3], corners: [5, 4], fouls: [9, 12], xg: [1.84, 0.92] };
    }
    const seed = hash(STATE.home + STATE.away + STATE.comp);
    const pos = 48 + seed % 13;
    return {
      possession: [pos, 100 - pos],
      shots: [8 + seed % 8, 7 + (seed >> 3) % 7],
      onTarget: [3 + (seed >> 5) % 4, 2 + (seed >> 7) % 4],
      corners: [2 + (seed >> 9) % 5, 2 + (seed >> 11) % 5],
      fouls: [7 + (seed >> 13) % 8, 7 + (seed >> 15) % 8],
      xg: [+(0.6 + (seed % 160) / 100).toFixed(2), +(0.4 + ((seed >> 4) % 120) / 100).toFixed(2)]
    };
  }
  function compTeams(comp) {
    return (D.teams || []).filter(t => (t.leagues || []).includes(comp));
  }
  function demoTable() {
    const comp = STATE.comp;
    let list = compTeams(comp);
    if (!list.length) list = (D.teams || []).slice();
    const rank = t => POWER[t.id] ?? (50 - t.name.length / 1000);
    list = list.slice().sort((a, b) => rank(b) - rank(a) || a.name.localeCompare(b.name, "es"));
    if (list.length > 20) {
      list = list.slice(0, 20);
      [STATE.home, STATE.away].forEach(id => {
        if (list.some(t => t.id === id)) return;
        const t = teamOf(id);
        if (t && (t.leagues || []).includes(comp)) list[19] = t;
      });
      list = list.sort((a, b) => rank(b) - rank(a) || a.name.localeCompare(b.name, "es")).slice(0, 20);
    }
    return list.map((t, i) => {
      const zone = i < 4 ? "ucl" : i < 6 ? "uel" : i < 7 ? "uecl" : (i >= list.length - 3 ? "rel" : "");
      return {
        team: t.id,
        pj: STATE.round,
        dg: DEMO_DG[i] ?? 0,
        pts: DEMO_POINTS[i] ?? 0,
        zone
      };
    });
  }

  /* ── helpers de partido ─────────────────────────────────── */
  let liveClockTimer = 0;
  /* Tiempo añadido manual: { half, base, activeAt }. Mientras esté activo en
     su tramo, el contador suma minutos sobre `base` sin tocar el minuto. */
  const ADDED_MAX = () => clamp(parseInt(STATE.addedMax, 10) || 20, 1, 30);
  const halfCap = half => half === "1H" ? 45 : half === "ET" ? 120 : 90;
  const maxAddedFor = half => half === "1H" ? Math.min(10, ADDED_MAX()) : ADDED_MAX();
  function clockHalfForState() {
    const c = STATE.clock;
    if (c && (c.half === "1H" || c.half === "2H" || c.half === "ET")) return c.half;
    if (STATE.minute > 90) return "ET";
    if (STATE.minute > 45 || STATE.status === "FT" || STATE.status === "PEN" || STATE.status === "PENS" || STATE.status === "PENALTIS") return "2H";
    return "1H";
  }
  function addedLockValue(lock) {
    if (!lock.activeAt) return lock.base;
    const ticks = Math.max(0, Math.floor((Date.now() - lock.activeAt) / 60000));
    return clamp(lock.base + ticks, 0, maxAddedFor(lock.half));
  }
  function liveClockParts() {
    const c = STATE.clock;
    if (!c) return null;
    const rawHalf = String(c.half || "").toUpperCase();
    let half = (rawHalf === "1H" || rawHalf === "2H" || rawHalf === "ET") ? rawHalf : "";
    const baseMinute = clamp(+c.minute || 0, 0, 120);
    if (!half) half = baseMinute <= 45 ? "1H" : baseMinute <= 90 ? "2H" : "ET";
    const cap = halfCap(half);
    const baseAdded = Math.max(0, +c.added || 0);
    if (!c.running) {
      return { minute: Math.min(baseMinute, cap), added: clamp(baseAdded, 0, maxAddedFor(half)), half };
    }
    const extra = Math.max(0, Math.floor((Date.now() - (+c.at || Date.now())) / 60000));
    const raw = baseMinute + extra;
    if (raw <= cap) return { minute: Math.max(0, raw), added: Math.min(baseAdded, maxAddedFor(half)), half };
    return { minute: cap, added: clamp(baseAdded + (raw - cap), 0, maxAddedFor(half)), half };
  }
  function setText(el, text) {
    if (!el) return false;
    const v = String(text ?? "");
    if (el.dataset.txt === v) return false;
    el.dataset.txt = v;
    el.textContent = v;
    return true;
  }
  function repaintClock() {
    const label = clockLabel();
    if (setText($("sbMinute"), label)) paintText3d($("sbMinute"), { align: "center", minDepth: 5 });
    setText($("footMinute"), label);
    setText($("sbPeriod"), period());
  }
  function tickLiveClock() {
    const p = liveClockParts();
    if (!p) return;
    if (STATE.status === "PRE" || STATE.status === "FT" || STATE.status === "PEN" || STATE.status === "PENS" || STATE.status === "PENALTIS") return;
    let minute = p.minute, added = p.added;
    if (addedLock) {
      if (addedLock.half !== p.half) addedLock = null;
      else if (p.minute >= halfCap(p.half)) {
        if (!addedLock.activeAt) addedLock.activeAt = Date.now();
        minute = halfCap(p.half);
        added = addedLockValue(addedLock);
      }
    }
    if (minute === STATE.minute && added === STATE.added) return;
    STATE.minute = minute;
    STATE.added = added;
    repaintClock();
  }
  function startLiveClock() {
    if (!liveClockTimer) liveClockTimer = setInterval(tickLiveClock, 1000);
    tickLiveClock();
  }
  const clockLabel = () => {
    if (STATE.status === "PRE") return STATE.kickoff || "--:--";
    return `${STATE.minute}${STATE.added > 0 ? "+" + STATE.added : ""}'`;
  };
  const period = () => {
    const st = STATE.status;
    if (st === "PRE") return "PROGRAMADO";
    if (st === "HT") return "DESCANSO";
    if (st === "PEN" || st === "PENS" || st === "PENALTIS") return "PENALTIS";
    if (st === "FT") return STATE.pens ? "FINAL · PENALTIS" : "FINAL";
    if (STATE.pens) return "PENALTIS";
    if (st === "ET" || STATE.minute > 90) return "PRÓRROGA";
    if (STATE.minute <= 45) return "1ª PARTE";
    return "2ª PARTE";
  };
  const statusBadge = () => {
    const st = STATE.status;
    if (st === "PRE") return { label: "PROGRAMADO", final: false };
    if (st === "HT") return { label: "DESCANSO", final: false };
    if (st === "FT") return { label: "FINAL", final: true };
    if (st === "PEN" || st === "PENS" || st === "PENALTIS") return { label: "PENALTIS", final: true };
    if (st === "ET") return { label: "PRÓRROGA", final: false };
    return { label: "EN VIVO", final: false };
  };
  function paintStatus() {
    const { label, final } = statusBadge();
    [document.querySelector(".brand-live"), document.querySelector(".sb-live")].forEach(el => {
      if (!el) return;
      el.classList.toggle("final", final);
      el.innerHTML = `<i></i> ${label}`;
    });
    const eyebrow = document.querySelector(".standings .eyebrow");
    if (eyebrow) eyebrow.innerHTML = `<i class="live-dot"></i> ${final ? "CLASIFICACIÓN FINAL" : "CLASIFICACIÓN EN VIVO"}`;
  }
  const hasRound = () => Number.isFinite(STATE.round) && STATE.round > 0;
  const phaseText = () => String(STATE.phase || "").toUpperCase();
  const phaseShortText = () => {
    const s = String(STATE.phaseShort || "").toUpperCase();
    if (s) return s;
    const full = phaseText();
    if (!full) return "";
    const parts = full.split(/\s*·\s*/).filter(Boolean);
    return (parts[parts.length - 1] || "").slice(0, 12);
  };
  const roundShort = () => hasRound() ? (EUROPEAN.has(STATE.comp) ? "F" : "J") + STATE.round : phaseShortText();
  const roundFull = () => hasRound() ? (EUROPEAN.has(STATE.comp) ? "FASE DE LIGA " : "JORNADA ") + STATE.round : phaseText();
  const shortOf = id => (teamOf(id)?.short || teamOf(id)?.name || "").toUpperCase();
  const isGoalType = t => t === "goal" || t === "pen" || t === "own" || t === "penalty";
  // En el feed de Flashscore el incidente ya viene con el equipo beneficiado
  // (el propio gol en propia puerta también cuenta para ese lado).
  const goalSide = e => e.side;
  const scorerLine = side => {
    const goals = (STATE.events || []).filter(e => isGoalType(e.type) && goalSide(e) === side);
    if (!goals.length) return "—";
    const txt = goals.slice(0, 3).map(e => `${shortPlayer(e.player)} ${e.min}'${e.type === "own" || e.type === "og" ? " (pp)" : ""}`).join(" · ");
    return txt + (goals.length > 3 ? ` +${goals.length - 3}` : "");
  };

  /* ── render: marcador ───────────────────────────────────── */
  function setName(el, name) {
    name = String(name ?? "");
    setText(el, name);
    el.classList.toggle("long", name.length > 14 && name.length <= 20);
    el.classList.toggle("xlong", name.length > 20);
  }
  function renderScoreboard(changed = {}) {
    let scoreChanged = false;
    setText($("sbComp"), [compLabel(STATE.comp), roundShort()].filter(Boolean).join(" · "));
    setText($("sbDate"), `${STATE.date} · ${STATE.kickoff}`);
    setName($("homeName"), fullName(STATE.home));
    setName($("awayName"), fullName(STATE.away));
    const hs = scorerLine("home"), as = scorerLine("away");
    setText($("homeScorers"), hs);
    setText($("awayScorers"), as);
    paintStatus();
    setText($("sbMinute"), clockLabel());
    setText($("sbPeriod"), period());
    setText($("footMinute"), clockLabel());
    const pensEl = $("sbPens");
    if (pensEl) {
      pensEl.hidden = !STATE.pens;
      if (STATE.pens) {
        const pensHtml = `<span>PENALTIS</span><b>${STATE.pens[0]}</b><i>–</i><b>${STATE.pens[1]}</b>`;
        if (pensEl.dataset.html !== pensHtml) { pensEl.dataset.html = pensHtml; pensEl.innerHTML = pensHtml; }
      }
    }
    setText($("compName"), compLabel(STATE.comp));
    setText($("compMeta"), [roundFull(), STATE.date].filter(Boolean).join(" · "));
    setText($("compVenue"), STATE.venue || "SEDE POR CONFIRMAR");
    setText($("tableComp"), compLabel(STATE.comp));
    setText($("tableRound"), roundShort() || "—");

    const cm = $("compMark");
    const compKey = STATE.comp + "|" + compLabel(STATE.comp) + "|" + (COMP_EXTRA.id === STATE.comp ? (COMP_EXTRA.logo || "") : "");
    if (cm.dataset.comp !== compKey) {
      cm.dataset.comp = compKey;
      cm.replaceChildren();
      const src = COMPS[STATE.comp]?.src
        || (COMP_EXTRA.id === STATE.comp ? COMP_EXTRA.logo : null)
        || monogramDataUri({ id: STATE.comp, short: compLabel(STATE.comp).replace(/[^A-Za-z0-9]/g, "").slice(0, 3) || "OR" });
      loadImg(src).then(img => {
        if (img && cm.dataset.comp === compKey) cm.replaceChildren(markCanvas(img, 84, 112));
      });
    }

    ["home", "away"].forEach(side => {
      const el = $("score" + (side === "home" ? "Home" : "Away"));
      const val = String(STATE.score[side === "home" ? 0 : 1]);
      const textChanged = setText(el, val);
      if (textChanged || changed[side]) scoreChanged = true;
    });
    paintDisplayTexts();
    if (scoreChanged) {
      ["scoreHome", "scoreAway"].forEach(id => {
        const c = $(id)?.querySelector(".t3d-canvas");
        if (!c) return;
        c.classList.remove("bump");
        void c.offsetWidth;
        c.classList.add("bump");
      });
    }

    setText($("statHomeTag"), codeOf(STATE.home));
    setText($("statAwayTag"), codeOf(STATE.away));

    const hc = $("homeCrest"), ac = $("awayCrest");
    if (hc.dataset.team !== STATE.home) {
      hc.dataset.team = STATE.home;
      hc.replaceChildren();
      renderCrestInto(hc, STATE.home, 68);
    }
    if (ac.dataset.team !== STATE.away) {
      ac.dataset.team = STATE.away;
      ac.replaceChildren();
      renderCrestInto(ac, STATE.away, 68);
    }
  }

  let crestSeq = 0;
  async function renderCrestInto(slot, teamId, size) {
    const my = String(++crestSeq);
    slot.dataset.render = my;
    const canvas = await crestCanvasFor(teamId, size);
    if (slot.dataset.render !== my || slot.dataset.team !== teamId || !slot.isConnected) return;
    if (canvas) slot.replaceChildren(canvas);
  }

  /* ── render: tabla ──────────────────────────────────────── */
  const ZONE_ALIAS = { q1: "ucl", q2: "uel", q3: "uecl", q4: "uecl", p1: "ucl", p2: "uel", p3: "uecl", r1: "rel", r2: "rel", r3: "rel" };
  let lastTableSig = "";
  function renderTable() {
    const host = $("standingsRows");
    const real = Array.isArray(STATE.table) && STATE.table.length > 0;
    if (!real && (STATE.noTable || STATE.live)) {
      if (lastTableSig !== "empty") {
        lastTableSig = "empty";
        host.innerHTML = '<div class="tbl-empty">SIN CLASIFICACIÓN EN DIRECTO</div>';
      }
      $("tableCount").textContent = "—";
      return;
    }
    const rows = real
      ? STATE.table.slice().sort((a, b) => {
          const ra = Number(a.rank) || 999, rb = Number(b.rank) || 999;
          return ra - rb || (b.pts ?? 0) - (a.pts ?? 0);
        }).slice(0, 20)
      : demoTable();
    const sig = JSON.stringify([STATE.home, STATE.away, STATE.comp, STATE.round,
      rows.map(r => [r.team, r.rank, r.pj, r.dg, r.pts, r.zone, r.zoneColor])]);
    if (sig === lastTableSig) return;
    lastTableSig = sig;
    host.innerHTML = rows.map((r, i) => {
      const t = teamOf(r.team) || {
        id: r.team, name: String(r.team || "").replace(/-/g, " "),
        short: String(r.team || "?").slice(0, 3).toUpperCase(), src: ""
      };
      const side = r.team === STATE.home ? "home" : r.team === STATE.away ? "away" : "";
      const dg = Number(r.dg ?? r.gd ?? 0);
      const tag = side === "home" ? '<span class="mini-tag">L</span>' : side === "away" ? '<span class="mini-tag">V</span>' : "";
      const rawZone = String(r.zone || "").toLowerCase();
      const zoneMap = ZONE_ALIAS[rawZone] || rawZone;
      const zone = ["ucl", "uel", "uecl", "rel"].includes(zoneMap)
        ? zoneMap
        : (real ? "" : (i < 4 ? "ucl" : i < 6 ? "uel" : i < 7 ? "uecl" : (i >= rows.length - 3 ? "rel" : "")));
      const zstyle = r.zoneColor ? ` style="background:${esc(r.zoneColor)}"` : "";
      const rank = r.rank ?? (i + 1);
      const src = crestSrc(t, r.team);
      return `<div class="trow ${side ? "is-" + side : ""}">
        <span class="pos">${esc(rank)}</span>
        <span class="zone ${esc(zone)}"${zstyle}></span>
        <img class="tc" src="${esc(src)}" data-mono="${esc(monogramDataUri(t, r.team))}" alt="">
        <span class="tn">${esc(t.name)}${tag}</span>
        <span class="pj">${esc(r.pj ?? STATE.round ?? 0)}</span>
        <span class="dg">${dg > 0 ? "+" : ""}${dg}</span>
        <span class="pts">${esc(r.pts ?? 0)}</span>
      </div>`;
    }).join("");
    wireImgFallbacks(host);
    $("tableCount").textContent = rows.length + " EQUIPOS";
  }

  /* ── render: estadísticas ───────────────────────────────── */
  const STAT_DEFS = [
    { k: "possession", label: "POSESIÓN", suffix: "%", bar: true, lead: true },
    { k: "shots", label: "TIROS" },
    { k: "onTarget", label: "A PUERTA" },
    { k: "corners", label: "CÓRNERS" },
    { k: "fouls", label: "FALTAS" },
    { k: "xg", label: "GOLES ESPERADOS (xG)", fixed: 2 }
  ];
  let lastStatsSig = "";
  function renderStats() {
    const has = !!(STATE.stats && typeof STATE.stats === "object" && !STATE.noStats);
    if (!has && (STATE.live || STATE.noStats)) {
      if (lastStatsSig !== "empty") {
        lastStatsSig = "empty";
        $("statList").innerHTML = '<div class="stat-empty">SIN ESTADÍSTICAS EN DIRECTO</div>';
      }
      return;
    }
    const stats = has ? STATE.stats : demoStats();
    const sig = JSON.stringify(stats) + "|" + (has ? "live" : "demo");
    if (sig === lastStatsSig) return;
    lastStatsSig = sig;
    $("statList").innerHTML = STAT_DEFS.map(def => {
      let pair = stats[def.k];
      if (!Array.isArray(pair)) pair = [0, 0];
      const a = Number(pair[0]) || 0, b = Number(pair[1]) || 0;
      const fmt = v => def.fixed !== undefined ? v.toFixed(def.fixed) : Math.round(v) + (def.suffix || "");
      const leadA = def.lead !== false && a > b;
      const leadB = def.lead !== false && b > a;
      const bar = def.bar ? `<i class="sbar"><em style="width:${clamp(a / Math.max(1, a + b) * 100, 4, 96)}%"></em></i>` : "";
      return `<div class="stat-row ${def.bar ? "poss" : ""}">
        <span class="v ${leadA ? "lead" : ""}">${fmt(a)}</span>
        <div class="mid"><span class="lab">${def.label}</span>${bar}</div>
        <span class="v r ${leadB ? "lead" : ""}">${fmt(b)}</span>
      </div>`;
    }).join("");
  }

  /* ── render: eventos ────────────────────────────────────── */
  /* ── iconos de eventos: set SVG original de Orejona FC ───── */
  const pent = (cx, cy, r, rot) =>
    Array.from({ length: 5 }, (_, i) => {
      const a = ((rot + i * 72) * Math.PI) / 180;
      return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
    });
  const pts = a => a.map(p => p[0].toFixed(2) + "," + p[1].toFixed(2)).join(" ");
  const f2 = n => n.toFixed(2);
  const stopsOf = s => s.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join("");
  const lg = (id, s, x1 = 0, y1 = 0, x2 = 0, y2 = 1) => `<linearGradient id="${id}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${stopsOf(s)}</linearGradient>`;
  const rg = (id, cx, cy, r, s) => `<radialGradient id="${id}" cx="${cx}" cy="${cy}" r="${r}">${stopsOf(s)}</radialGradient>`;
  const wrap = (defs, body) => `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 32 32"><defs>${defs}</defs>${body}</svg>`;

  function ballSvg(k, o) {
    const cx = 16, cy = 14.4, R = 13;
    const cen = pent(cx, cy, 5.4, -90);
    let seams = "", patches = "";
    for (let i = 0; i < 5; i++) {
      const a = ((-90 + i * 72) * Math.PI) / 180;
      const ox = cx + 9.4 * Math.cos(a), oy = cy + 9.4 * Math.sin(a);
      seams += `<line x1="${f2(cen[i][0])}" y1="${f2(cen[i][1])}" x2="${f2(ox)}" y2="${f2(oy)}"/>`;
      for (const d of [-36, 36]) {
        const b = a + (d * Math.PI) / 180;
        seams += `<line x1="${f2(ox)}" y1="${f2(oy)}" x2="${f2(cx + 15 * Math.cos(b))}" y2="${f2(cy + 15 * Math.sin(b))}"/>`;
      }
      const px = cx + 14.2 * Math.cos(a), py = cy + 14.2 * Math.sin(a);
      patches += `<polygon points="${pts(pent(px, py, 5.6, -90 + i * 72 + 180))}"/>`;
    }
    const deep = o.deep || "#3a3322", side = o.side || "#8c8164";
    const defs =
      rg(k + "s", 0.34, 0.28, 0.95, [[0, o.hi], [0.5, o.mid], [1, o.lo]]) +
      rg(k + "p", 0.4, 0.3, 0.9, [[0, o.ink2], [1, o.ink]]) +
      rg(k + "o", 0.4, 0.32, 0.8, [[0.55, "#000", 0], [1, "#000", 0.5]]) +
      rg(k + "h", 0.5, 0.5, 0.5, [[0, "#fff", 0.95], [1, "#fff", 0]]) +
      lg(k + "m", [[0, "#fff", 0.95], [0.45, "#fff", 0], [1, "#000", 0.55]], 0, 0, 1, 1) +
      lg(k + "r", [[0, "#ff8a8d"], [0.5, "#e8343a"], [1, "#8d0b12"]], 0, 0, 1, 1) +
      lg(k + "q", [[0, "#ffe9a0"], [0.5, "#e2b43c"], [1, "#9a6d10"]], 0, 0, 1, 1) +
      `<clipPath id="${k}c"><circle cx="${cx}" cy="${cy}" r="${R}"/></clipPath>`;
    let ext = "";
    for (let i = 5; i >= 1; i--) ext += `<circle cx="${cx}" cy="${f2(cy + i * 0.5)}" r="${R}" fill="${i > 2 ? deep : side}"/>`;
    ext += `<circle cx="${cx}" cy="${f2(cy + 0.55)}" r="${R}" fill="#f1e4bd"/>`;
    let g = ext;
    g += `<circle cx="${cx}" cy="${cy}" r="${R}" fill="url(#${k}s)"/>`;
    g += `<g clip-path="url(#${k}c)"><g fill="url(#${k}p)" stroke="${o.ink}" stroke-width=".6" stroke-linejoin="round">${patches}<polygon points="${pts(cen)}"/></g>`;
    g += `<g stroke="${o.ink}" stroke-width="1.15" stroke-linecap="round" opacity=".9">${seams}</g></g>`;
    g += `<circle cx="${cx}" cy="${cy}" r="${R}" fill="url(#${k}o)"/>`;
    g += `<ellipse cx="10.6" cy="8.2" rx="4.8" ry="2.6" transform="rotate(-38 10.6 8.2)" fill="url(#${k}h)"/>`;
    g += `<circle cx="${cx}" cy="${cy}" r="${R - 0.6}" fill="none" stroke="url(#${k}m)" stroke-width="1.2"/>`;
    g += `<circle cx="${cx}" cy="${cy}" r="${R}" fill="none" stroke="rgba(0,0,0,.7)" stroke-width=".8"/>`;
    if (o.slash) {
      const rr = 12.1, d = rr * 0.7071;
      const ring = (dy, st, w) => `<circle cx="${cx}" cy="${f2(cy + dy)}" r="${rr}" fill="none" stroke="${st}" stroke-width="${w}"/>`;
      const sl = (dy, st, w) => `<line x1="${f2(cx - d)}" y1="${f2(cy - d + dy)}" x2="${f2(cx + d)}" y2="${f2(cy + d + dy)}" stroke="${st}" stroke-width="${w}" stroke-linecap="round"/>`;
      g += ring(1.5, "#3a0407", 3.6) + sl(1.5, "#3a0407", 3.6);
      g += ring(0.7, "#7a0a10", 3.6) + sl(0.7, "#7a0a10", 3.6);
      g += ring(0, `url(#${k}r)`, 3.4) + sl(0, `url(#${k}r)`, 3.4);
      g += `<g opacity=".6">${ring(-0.55, "#ffc4c6", 0.7)}${sl(-0.55, "#ffc4c6", 0.7)}</g>`;
    }
    if (o.badge) {
      g = `<g transform="translate(0.4 -0.4) scale(.84)">${g}</g>`;
      g +=
        `<circle cx="24.4" cy="24.6" r="6.3" fill="#3a2a06" transform="translate(0 1.3)"/>` +
        `<circle cx="24.4" cy="24.6" r="6.3" fill="#8a6410" transform="translate(0 .7)"/>` +
        `<circle cx="24.4" cy="24.6" r="6.3" fill="url(#${k}q)" stroke="#2c2005" stroke-width=".8"/>` +
        `<text x="24.4" y="27.9" text-anchor="middle" font-family="Arial Black, Arial, Helvetica, sans-serif" font-weight="900" font-size="9.2" fill="#2a1d03">P</text>`;
    }
    return wrap(defs, g);
  }

  function cardSvg(k, c1, c2, c3, edge) {
    const defs =
      lg(k + "f", [[0, c1], [0.5, c2], [1, c3]], 0, 0, 1, 1) +
      lg(k + "g", [[0, "#fff", 0.6], [1, "#fff", 0]], 0, 0, 1, 1);
    const R = `<rect x="8" y="4.4" width="16" height="23" rx="2.7"`;
    const body =
      `<g transform="rotate(9 16 16)">` +
      `${R} fill="${edge}" transform="translate(1.5 1.9)"/>` +
      `${R} fill="${edge}" transform="translate(.75 .95)"/>` +
      `${R} fill="url(#${k}f)" stroke="rgba(0,0,0,.5)" stroke-width=".8"/>` +
      `<rect x="9.2" y="5.6" width="13.6" height="20.6" rx="1.9" fill="none" stroke="#fff" stroke-opacity=".34" stroke-width=".8"/>` +
      `<path d="M8 7.2 Q8 4.4 10.7 4.4 H17.4 L8 17.6 Z" fill="url(#${k}g)"/>` +
      `</g>`;
    return wrap(defs, body);
  }

  function varSvg(k) {
    const defs =
      lg(k + "f", [[0, "#3a3427"], [0.5, "#16130d"], [1, "#050403"]]) +
      lg(k + "b", [[0, "#fff6d6"], [0.5, "#d8c898"], [1, "#9c8c60"]]) +
      lg(k + "g", [[0, "#fff", 0.34], [1, "#fff", 0]]) +
      lg(k + "t", [[0, "#fffaea"], [1, "#d6c590"]]);
    const R = `<rect x="2" y="8.2" width="28" height="16.4" rx="4.4"`;
    const body =
      `<g transform="translate(0 -1.5)">` +
      `${R} fill="#000" opacity=".75" transform="translate(0 1.9)"/>` +
      `${R} fill="#8f7f55" transform="translate(0 1.1)"/>` +
      `${R} fill="url(#${k}f)" stroke="url(#${k}b)" stroke-width="1.5"/>` +
      `<rect x="3.6" y="9.8" width="24.8" height="6.4" rx="3" fill="url(#${k}g)"/>` +
      `<text x="16" y="20.3" text-anchor="middle" font-family="Arial Black, Arial, Helvetica, sans-serif" font-weight="900" font-size="10.4" letter-spacing=".3" fill="#000" opacity=".7" transform="translate(0 .9)">VAR</text>` +
      `<text x="16" y="20.3" text-anchor="middle" font-family="Arial Black, Arial, Helvetica, sans-serif" font-weight="900" font-size="10.4" letter-spacing=".3" fill="url(#${k}t)">VAR</text>` +
      `</g>`;
    return wrap(defs, body);
  }

  function bootSvg(k) {
    const upper =
      "M5 5.4 H13 L13.9 11 C16.4 13.2 20.4 14 24.8 15.8 C28.2 17.2 30.2 18.6 30.2 20.4 V21.8 H4.2 V11.2 C4.2 8.4 4.5 6.8 5 5.4 Z";
    const sole = "M3.5 21.2 H30.7 V23.8 C30.7 24.7 30.1 25.1 29.3 25.1 H4.6 C3.9 25.1 3.5 24.6 3.5 23.8 Z";
    const studX = [6.8, 11.8, 19.6, 25.2];
    const studP = x => `M${x - 1.8} 25 H${x + 1.8} L${x + 1.05} 28.6 H${x - 1.05} Z`;
    const sil = fill =>
      `<path d="${upper}" fill="${fill}"/><path d="${sole}" fill="${fill}"/>` +
      studX.map(x => `<path d="${studP(x)}" fill="${fill}"/>`).join("");
    const defs =
      lg(k + "u", [[0, "#ffffff"], [0.45, "#efe3bd"], [1, "#a99c74"]], 0.1, 0, 0.9, 1) +
      lg(k + "s", [[0, "#5b5037"], [1, "#16120a"]]) +
      lg(k + "t", [[0, "#f1e4bd"], [1, "#6d634a"]], 0, 0, 1, 0) +
      lg(k + "g", [[0, "#ffe9a0"], [0.5, "#e2b43c"], [1, "#9a6d10"]], 0, 0, 1, 1) +
      lg(k + "o", [[0.35, "#000", 0], [1, "#000", 0.4]], 0, 0, 0, 1);
    let ext = "";
    for (let i = 3; i >= 1; i--) ext += `<g transform="translate(0 ${f2(i * 0.55)})">${sil(i > 1 ? "#3a3322" : "#8c8164")}</g>`;
    let laces = "";
    [[15.9, 12.3], [18.2, 13.3], [20.5, 14.2], [22.8, 15.1]].forEach(([x, y]) => {
      laces +=
        `<path d="M${f2(x - 1)} ${f2(y + 2.7)} L${f2(x + 0.8)} ${f2(y + 0.2)}" stroke="#1b170f" stroke-width="1.5" stroke-linecap="round"/>` +
        `<path d="M${f2(x - 1.1)} ${f2(y + 2.4)} L${f2(x + 0.6)} ${f2(y - 0.1)}" stroke="#fff" stroke-opacity=".75" stroke-width=".5" stroke-linecap="round"/>`;
    });
    const body =
      `<g transform="translate(0 -1.6)">${ext}` +
      `<path d="${sole}" fill="url(#${k}s)" stroke="#0e0c08" stroke-width=".8" stroke-linejoin="round"/>` +
      `<path d="M4.4 21.9 H30" stroke="#fff" stroke-opacity=".4" stroke-width=".6"/>` +
      studX.map(x => `<path d="${studP(x)}" fill="url(#${k}t)" stroke="#0e0c08" stroke-width=".6" stroke-linejoin="round"/>`).join("") +
      `<path d="${upper}" fill="url(#${k}u)" stroke="#1b170f" stroke-width="1" stroke-linejoin="round"/>` +
      `<path d="M5.3 6 H12.7 L13.1 8.6 C10.4 9.6 7.6 9.5 4.9 8.9 Z" fill="#14110b"/>` +
      `<path d="M4.2 17.3 C9.4 15.8 15.2 16.6 21.6 19.4 L22.4 21.8 H4.2 Z" fill="url(#${k}g)" stroke="#6b4e0c" stroke-width=".6" stroke-linejoin="round"/>` +
      laces +
      `<path d="${upper}" fill="url(#${k}o)"/>` +
      `<path d="M26.2 17.2 C28 17.9 29.2 18.8 29.4 19.9" stroke="#fff" stroke-opacity=".8" stroke-width="1" fill="none" stroke-linecap="round"/>` +
      `<path d="M5.4 11 C5.3 13 5.4 15 5.7 16" stroke="#fff" stroke-opacity=".6" stroke-width=".9" fill="none" stroke-linecap="round"/>` +
      `</g>`;
    return wrap(defs, body);
  }

  let iconUid = 0;
  const uniq = svg => {
    const n = ++iconUid;
    return svg.replace(/(id="|url\(#)([A-Za-z0-9_-]+)/g, (m, a, id) => a + id + "_" + n);
  };
  const OR_ICONS = {
    gol: uniq(ballSvg("ig", { hi: "#ffffff", mid: "#f3ead2", lo: "#a1967a", ink: "#14110b", ink2: "#3b3527" })),
    pen: uniq(ballSvg("ip", { hi: "#ffffff", mid: "#f3ead2", lo: "#a1967a", ink: "#14110b", ink2: "#3b3527", badge: true })),
    "gol-x": uniq(ballSvg("ix", { hi: "#ffffff", mid: "#f3ead2", lo: "#a1967a", ink: "#14110b", ink2: "#3b3527", slash: true })),
    og: uniq(ballSvg("io", { hi: "#ffffff", mid: "#f7d9d4", lo: "#b36a63", ink: "#a8171e", ink2: "#d04a50", deep: "#4a1c1a", side: "#8e4b45" })),
    am: uniq(cardSvg("ia", "#fff08a", "#ffc928", "#c68a00", "#7a5a00")),
    roja: uniq(cardSvg("ir", "#ff8a8a", "#e4262d", "#8e0810", "#5a0508")),
    var: uniq(varSvg("iv")),
    as: uniq(bootSvg("ib"))
  };
  const SUB_ICON = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9h13l-3.2-3.2"/><path d="M20 15H7l3.2 3.2"/></svg>`;
  const INFO_ICON = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><path d="M12 7.6v.2"/></svg>`;
  const EVENT_ICON = {
    goal: OR_ICONS.gol,
    pen: OR_ICONS.pen,
    penalty: OR_ICONS.pen,
    penalty_awarded: OR_ICONS.pen,
    pen_miss: OR_ICONS["gol-x"],
    own: OR_ICONS.og,
    og: OR_ICONS.og,
    disallowed: OR_ICONS["gol-x"],
    anulado: OR_ICONS["gol-x"],
    var: OR_ICONS.var,
    yellow: OR_ICONS.am,
    red: OR_ICONS.roja,
    assist: OR_ICONS.as,
    sub: SUB_ICON,
    shootout: OR_ICONS.pen,
    other: INFO_ICON
  };
  const EVENT_CLASS = {
    goal: "goal", pen: "goal", penalty: "goal", own: "goal", og: "goal", disallowed: "goal", anulado: "goal",
    var: "var", yellow: "card-y", red: "card-r", assist: "sub", sub: "sub",
    penalty_awarded: "sub", pen_miss: "miss", shootout: "goal", other: ""
  };
  let evtScrollTimer = 0;
  let lastEventsSig = "";
  function stopEventScroll() {
    if (evtScrollTimer) { clearInterval(evtScrollTimer); evtScrollTimer = 0; }
  }
  function eventMinuteLabel(e) {
    if (e.type === "shootout") return `PEN ${e.pen ?? ""}`.trim();
    const rawMin = String(e.min ?? "").trim();
    return /^[0-9]/.test(rawMin) ? `${rawMin}'` : rawMin.toUpperCase();
  }
  function renderEvents() {
    const events = (STATE.events || (STATE.live ? [] : demoEvents()))
      .slice().sort((a, b) => (Number(a.min) || 0) - (Number(b.min) || 0));
    const host = $("eventList");
    const sig = JSON.stringify([STATE.home, STATE.away, STATE.live,
      events.map(e => [e.min, e.type, e.side, e.player, e.out, e.detail, e.pen])]);
    if (sig === lastEventsSig) return;
    lastEventsSig = sig;
    stopEventScroll();
    if (!events.length) {
      host.innerHTML = `<div class="evt"><span class="min">—</span><span class="ico"></span><span class="who">Sin incidencias por ahora</span><span></span></div>`;
      $("eventsCount").textContent = "0 EVENTOS";
      return;
    }
    host.innerHTML = `<div class="evt-track">` + events.map((e, i) => {
      const missedShootout = e.type === "shootout" && normTxt(e.detail).startsWith("fall");
      const cls = missedShootout ? "miss" : (EVENT_CLASS[e.type] !== undefined ? EVENT_CLASS[e.type] : "goal");
      let icon = EVENT_ICON[e.type] || EVENT_ICON.goal;
      if (missedShootout) icon = OR_ICONS["gol-x"];
      const sideId = e.side === "home" ? STATE.home : STATE.away;
      const t = teamOf(sideId);
      const latest = i === events.length - 1 ? " latest" : "";
      let detailTxt = e.detail || (e.type === "shootout" ? "Penalti" : (e.type === "own" ? "Propia puerta" : ""));
      if (e.type === "sub" && e.out && !detailTxt) detailTxt = "Entra por " + e.out;
      const detail = detailTxt ? `<span> · ${esc(detailTxt)}</span>` : "";
      const minLabel = eventMinuteLabel(e);
      const who = e.player || shortOf(sideId);
      return `<div class="evt ${cls}${latest}">
        <span class="min">${esc(minLabel)}</span>
        <span class="ico">${icon}</span>
        <span class="who"><b>${esc(who)}</b>${detail}</span>
        <img class="ec" src="${esc(crestSrc(t, sideId))}" data-mono="${esc(monogramDataUri(t, sideId))}" alt="">
      </div>`;
    }).join("") + `</div>`;
    wireImgFallbacks(host);

    const goals = events.filter(e => isGoalType(e.type)).length;
    const cards = events.filter(e => e.type === "yellow" || e.type === "red").length;
    const reviews = events.filter(e => e.type === "var" || e.type === "disallowed" || e.type === "anulado").length;
    $("eventsCount").textContent = `${goals} GOL${goals === 1 ? "" : "ES"} · ${cards} TARJETA${cards === 1 ? "" : "S"}${reviews ? ` · ${reviews} VAR` : ""}`;

    /* Si hay más incidencias de las que caben, se muestran todas poco a poco
       (la ventana arranca en las más recientes y va retrocediendo). */
    const track = host.querySelector(".evt-track");
    if (!track) return;
    const H = host.clientHeight || 210;
    const count = events.length;
    const baseH = 36;
    const visible = Math.max(1, Math.floor(H / baseH));
    const rows = [...track.querySelectorAll(".evt")];
    if (count <= visible) {
      const rowH = Math.min(44, H / count);
      rows.forEach(el => { el.style.height = rowH + "px"; });
      return;
    }
    rows.forEach(el => { el.style.height = baseH + "px"; });
    let page = Math.max(0, count - visible);
    const applyPage = instant => {
      if (instant) {
        track.style.transition = "none";
        track.style.transform = `translateY(${-page * baseH}px)`;
        void track.offsetHeight;
        track.style.transition = "";
      } else {
        track.style.transform = `translateY(${-page * baseH}px)`;
      }
    };
    applyPage(true);
    evtScrollTimer = setInterval(() => {
      if (document.hidden) return;
      page -= 1;
      if (page < 0) page = Math.max(0, count - visible);
      applyPage(false);
    }, 4500);
  }

  /* ── render: once inicial ───────────────────────────────── */
  const kitCache = new Map();
  const OUTFIELD_ORDER = ["home", "away", "third", "fourth", "special", "centenary", "anniversary"];
  function kitBase(want) {
    const v = String(want || "home").toLowerCase();
    return v.replace(/-goalkeeper(-\d+)?$/, "").replace(/-alternate$/, "") || "home";
  }
  function kitUrl(teamId, side, gk) {
    const kits = KITS[teamId]?.kits || {};
    const want = kitBase(side === "home" ? STATE.homeKit : STATE.awayKit);
    if (gk) {
      const order = [
        want + "-goalkeeper", want + "-goalkeeper-1", want + "-goalkeeper-2", want + "-goalkeeper-3",
        "home-goalkeeper", "home-goalkeeper-1", "home-goalkeeper-2", "home-goalkeeper-3",
        "away-goalkeeper", "away-goalkeeper-1", "away-goalkeeper-2", "away-goalkeeper-3",
        "third-goalkeeper", "third-goalkeeper-1", "third-goalkeeper-2", "third-goalkeeper-3"
      ];
      for (const key of order) if (kits[key]) return kits[key];
      return null;
    }
    const order = [...new Set([want, ...OUTFIELD_ORDER])];
    for (const key of order) {
      if (kits[key]) return kits[key];
      if (kits[key + "-alternate"]) return kits[key + "-alternate"];
    }
    return null;
  }
  function gkArt(base, teamId) {
    // Portero propio cuando el club no tiene equipación GK en DLS:
    // un color derivado del club, nunca una camiseta genérica compartida.
    const seed = hash("gk|" + teamId + "|" + (base?.a || ""));
    const hue = (seed * 47) % 360;
    return {
      a: `hsl(${hue} 42% 30%)`,
      sleeve: `hsl(${hue} 42% 25%)`,
      trim: base?.trim || "#f1e4bd",
      num: "#fff7dc"
    };
  }
  async function fallbackKit(teamId, gk) {
    const known = SQUADS[teamId]?.kit;
    if (known) return jerseyCanvas(gk ? gkArt(known, teamId) : known, 54);
    const crest = await loadImg(teamOf(teamId)?.src);
    const base = crest ? kitFromCrest(crest) : DEFAULT_KIT;
    return jerseyCanvas(gk ? gkArt(base, teamId) : base, 54);
  }
  function teamKit(teamId, side, gk) {
    const key = `${teamId}|${side}|${gk ? "gk" : "out"}|${side === "home" ? STATE.homeKit : STATE.awayKit}`;
    if (kitCache.has(key)) return kitCache.get(key);
    const p = (async () => {
      const url = kitUrl(teamId, side, gk);
      if (!url) return null;
      const img = await loadImg(url);
      return img ? kitImageCanvas(img, 58) : null;
    })();
    kitCache.set(key, p);
    return p;
  }
  function lineupData(teamId) {
    const sq = SQUADS[teamId];
    const formation = sq?.f && FORMATIONS[sq.f] ? sq.f : "4-3-3";
    const pos = FORMATIONS[formation] || FORMATIONS["4-3-3"];
    if (sq) {
      const starters = sq.xi.map((n, i) => {
        const p = sq.p.find(x => x[0] === n);
        return { n: String(n), name: p ? p[1] : ROLES[i], role: ROLES[i], pos: pos[i] || [.5, .5] };
      });
      const used = new Set(sq.xi);
      const pool = sq.p.filter(p => !used.has(p[0]) && p[0] <= (sq.max || 99));
      const backupGk = pool.find(p => sq.gk.includes(+p[0]));
      const outfield = pool.filter(p => p !== backupGk);
      const bench = (backupGk ? [backupGk, ...outfield] : outfield).slice(0, 8);
      return { formation, starters, bench: bench.map(p => ({ n: String(p[0]), name: p[1] })) };
    }
    return {
      formation,
      starters: ROLES.map((r, i) => ({ n: String(i + 1), name: r, role: r, pos: pos[i] || [.5, .5] })),
      bench: ["POR", "DFC", "LI", "LD", "MC", "MC", "EI", "ED"].map((r, i) => ({ n: String(12 + i), name: r }))
    };
  }

  function drawPitch() {
    const pitch = $("pitch");
    const svg = pitch?.querySelector(".pitch-lines");
    if (!svg) return;
    const W = Math.max(220, Math.round(pitch.clientWidth));
    const H = Math.max(260, Math.round(pitch.clientHeight));
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    svg.setAttribute("preserveAspectRatio", "none");
    const m = 10, w = W - 2 * m, h = H - 2 * m;
    const cx = W / 2, cy = H / 2;
    const r = Math.min(W * 0.145, H * 0.1);
    const penW = w * 0.594, penH = h * 0.158;
    const sixW = w * 0.273, sixH = h * 0.055;
    const penX = (W - penW) / 2, sixX = (W - sixW) / 2;
    const topBox = m, botBox = H - m - penH;
    const spot = h * 0.105;
    const topSpot = m + spot, botSpot = H - m - spot;
    const arcR = w * 0.1346;
    const arcDx = Math.sqrt(Math.max(0, arcR * arcR - Math.pow(penH - spot, 2)));
    const cr = Math.min(16, W * 0.045);
    svg.innerHTML = `
      <rect x="${m}" y="${m}" width="${w}" height="${h}" rx="6" fill="none"/>
      <line x1="${m}" y1="${cy}" x2="${W - m}" y2="${cy}"/>
      <circle cx="${cx}" cy="${cy}" r="${r}"/>
      <circle cx="${cx}" cy="${cy}" r="2.6" class="fill"/>
      <rect x="${penX}" y="${topBox}" width="${penW}" height="${penH}" fill="none"/>
      <rect x="${sixX}" y="${topBox}" width="${sixW}" height="${sixH}" fill="none"/>
      <rect x="${penX}" y="${botBox}" width="${penW}" height="${penH}" fill="none"/>
      <rect x="${sixX}" y="${H - m - sixH}" width="${sixW}" height="${sixH}" fill="none"/>
      <circle cx="${cx}" cy="${topSpot}" r="2.2" class="fill"/>
      <circle cx="${cx}" cy="${botSpot}" r="2.2" class="fill"/>
      <path d="M ${cx - arcDx} ${topBox + penH} A ${arcR} ${arcR} 0 0 1 ${cx + arcDx} ${topBox + penH}" fill="none"/>
      <path d="M ${cx - arcDx} ${botBox} A ${arcR} ${arcR} 0 0 0 ${cx + arcDx} ${botBox}" fill="none"/>
      <path d="M ${m} ${m + cr} A ${cr} ${cr} 0 0 0 ${m + cr} ${m}" fill="none"/>
      <path d="M ${W - m - cr} ${m} A ${cr} ${cr} 0 0 0 ${W - m} ${m + cr}" fill="none"/>
      <path d="M ${W - m} ${H - m - cr} A ${cr} ${cr} 0 0 0 ${W - m - cr} ${H - m}" fill="none"/>
      <path d="M ${m + cr} ${H - m} A ${cr} ${cr} 0 0 0 ${m} ${H - m - cr}" fill="none"/>
    `;
  }

  let lineupToken = 0;
  async function renderLineup(side = activeSide, animate = false) {
    const my = ++lineupToken;
    const teamId = side === "home" ? STATE.home : STATE.away;
    const team = teamOf(teamId);
    const data = lineupData(teamId);
    const panel = $("lineupPanel");

    if (animate && !reduced) {
      panel.classList.add("swap-out");
      await wait(250);
      if (my !== lineupToken) return;
    }

    setName($("lnName"), fullName(teamId));
    setText($("lnSub"), `${side === "home" ? "LOCAL" : "VISITANTE"} · ${data.formation}`);
    setText($("lnXi"), "XI");
    paintText3d($("lnName"), { align: "left" });
    $("benchCount").textContent = data.bench.length;
    $("benchGrid").innerHTML = data.bench.map(p => `<div class="bench-item">
      <span class="bn">${esc(p.n)}</span><span class="bt">${esc(p.name)}</span>
    </div>`).join("");
    document.querySelectorAll("#lnSwitch button").forEach(b => b.classList.toggle("on", b.dataset.side === side));
    setImgCrest($("switchHome"), teamOf(STATE.home), STATE.home);
    setImgCrest($("switchAway"), teamOf(STATE.away), STATE.away);

    const crestSlot = $("lnCrest");
    crestSlot.replaceChildren();
    const crestPromise = (async () => {
      const canvas = await crestCanvasFor(teamId, 28);
      if (canvas && my === lineupToken) crestSlot.replaceChildren(canvas);
    })();

    const xi = $("xi");
    xi.replaceChildren();
    const pitch = $("pitch");
    drawPitch();
    const W = pitch.clientWidth || 378, H = pitch.clientHeight || 588;
    const cx = W / 2, cy = H / 2;
    data.starters.forEach((p, i) => {
      // Reparto vertical con margen para camiseta, nombre y dorsal. El círculo
      // central queda completo porque la línea media no se deforma.
      const x = cx + (p.pos[0] - 0.5) * (W - 54);
      const y = cy + (p.pos[1] - 0.5) * (H - 48) - 4;
      const el = document.createElement("div");
      el.className = "pl" + (i === 0 ? " gk" : "");
      el.style.left = x + "px";
      el.style.top = y + "px";
      el.innerHTML = `<div class="shirt"></div><span class="nm">${esc(p.name)}</span><span class="num">${esc(p.n)}</span>`;
      xi.appendChild(el);
    });

    const players = [...xi.querySelectorAll(".pl")];
    // 1) equipación DLS real primero; el respaldo solo se dibuja para quién
    //    no tenga camiseta DLS (ahorra 11 renders 3D por cada once).
    //    OJO: teamKit() cachea un único canvas; hay que duplicarlo por jugador
    //    o el mismo nodo se mueve de un hueco a otro y solo queda el último.
    const kits = await Promise.all(data.starters.map((_, i) => teamKit(teamId, side, i === 0)));
    if (my !== lineupToken) return;
    players.forEach((el, i) => {
      if (kits[i]) el.querySelector(".shirt").replaceChildren(copyCanvas(kits[i]));
    });
    if (kits.some(k => !k)) {
      const missing = await Promise.all(data.starters.map((_, i) => kits[i] ? null : fallbackKit(teamId, i === 0)));
      if (my !== lineupToken) return;
      players.forEach((el, i) => {
        if (!kits[i] && missing[i]) el.querySelector(".shirt").replaceChildren(missing[i]);
      });
    }

    if (animate && !reduced) {
      panel.classList.remove("swap-out");
      panel.classList.add("swap-in");
      requestAnimationFrame(() => {
        setTimeout(() => panel.classList.remove("swap-in"), 460);
      });
    }
    await crestPromise;
    preloadKits(side === "home" ? "away" : "home");
  }

  async function preloadKits(side) {
    const teamId = side === "home" ? STATE.home : STATE.away;
    try {
      await Promise.all([teamKit(teamId, side, false), teamKit(teamId, side, true)]);
    } catch (e) { /* silencio */ }
  }
  function switchTo(side) {
    if (rotating || side === activeSide) return;
    rotating = true;
    activeSide = side;
    resetRotate();
    renderLineup(side, true).finally(() => { rotating = false; });
  }
  function rotateNow() {
    if (rotating || !STATE.rotate) return;
    rotating = true;
    activeSide = activeSide === "home" ? "away" : "home";
    resetRotate();
    renderLineup(activeSide, true).finally(() => { rotating = false; });
  }

  /* ── rotación ───────────────────────────────────────────── */
  function updateRotate() {
    // La rotación de 120 s sigue activa, pero ya no muestra cuenta atrás
    // ni etiquetas técnicas en pantalla.
  }
  function resetRotate() {
    rotateLeft = STATE.rotate;
    updateRotate();
  }
  function tickRotate() {
    if (!STATE.rotate || rotating) return;
    rotateLeft = Math.max(0, rotateLeft - 1);
    updateRotate();
    if (rotateLeft <= 0) rotateNow();
  }

  /* ── render global ──────────────────────────────────────── */
  function renderAll(changed = {}) {
    if (!STATE.live) {
      if (!STATE.events && !STATE.customEvents) STATE.events = demoEvents();
      if (!STATE.stats && !STATE.customStats) STATE.stats = demoStats();
    }
    renderScoreboard(changed);
    renderTable();
    renderStats();
    renderEvents();
  }

  /* ── carga inicial ──────────────────────────────────────── */
  let initialLivePending = false; // el primer render pesado lo hará el primer estado SSE
  function initStatic() {
    const brand = $("brandLogo");
    // Lockup oficial: cresta + wordmark del logo, sin texto duplicado.
    loadImg(D.logo || D.logoFace).then(img => {
      if (!img) return;
      brand.replaceChildren(sliceCanvas(img, 21, 0, 575, 914, 112));
      const word = $("brandWord");
      if (word) word.replaceChildren(sliceCanvas(img, 0, 940, 639, 232, 78));
    });
    resetRotate();
    requestAnimationFrame(drawPitch);
    if (document.fonts?.ready) document.fonts.ready.then(() => {
      drawPitch();
      paintText3d($("lnName"), { align: "left" });
      if (!initialLivePending) { renderLineup(activeSide); paintDisplayTexts(); }
    });
    if (window.ResizeObserver) new ResizeObserver(() => drawPitch()).observe($("pitch"));
    setImgCrest($("switchHome"), teamOf(STATE.home), STATE.home);
    setImgCrest($("switchAway"), teamOf(STATE.away), STATE.away);
    document.querySelectorAll("#lnSwitch button").forEach(btn => {
      btn.style.pointerEvents = "auto";
      btn.addEventListener("click", () => switchTo(btn.dataset.side));
    });
    updateRotate();
    if (liveMode && /^https?:$/.test(location.protocol)) {
      // Con backend en marcha, el primer estado SSE pinta el partido real una sola vez.
      initialLivePending = true;
      setTimeout(() => {
        if (!initialLivePending) return;
        initialLivePending = false;
        renderAll({ home: true, away: true });
        renderLineup(activeSide);
        paintDisplayTexts();
      }, 600);
    } else {
      renderAll({ home: true, away: true });
      renderLineup(activeSide);
      paintDisplayTexts();
    }
  }
  function paintInitialLive() {
    if (!initialLivePending) return false;
    initialLivePending = false;
    renderLineup(activeSide);
    return true;
  }

  /* ── API pública y postMessage ──────────────────────────── */
  function applyPatch(p, source = "manual") {
    if (!p || typeof p !== "object") return;
    let changed = {};
    const ensureTeam = (id, name, short, src) => {
      if (!id) return;
      const cur = TEAMS[id] || {};
      if (cur.id && cur.src && !src) return;
      TEAMS[id] = Object.assign({
        id, name: name || id, short: short || String(name || id).slice(0, 3).toUpperCase(),
        src: "", leagues: []
      }, cur, {
        name: name || cur.name || id,
        short: short || cur.short || String(name || id).slice(0, 3).toUpperCase(),
        src: src || cur.src || "",
        leagues: cur.leagues || []
      });
    };
    /* Equipos ad-hoc que llegan de la API (clubes fuera del proyecto). */
    if (Array.isArray(p.teams)) {
      p.teams.forEach(t => {
        if (!t || !t.id) return;
        ensureTeam(t.id, t.name, t.short, t.src);
        if (Array.isArray(t.leagues) && t.leagues.length) TEAMS[t.id].leagues = t.leagues;
      });
    }
    if (p.compName !== undefined || p.compLogo !== undefined || p.comp !== undefined) {
      COMP_EXTRA.id = p.comp || STATE.comp;
      if (p.compName !== undefined) COMP_EXTRA.name = String(p.compName || "").toUpperCase();
      if (p.compLogo !== undefined) COMP_EXTRA.logo = p.compLogo || "";
    }
    if (p.home) {
      ensureTeam(p.home, p.homeName);
      if (p.home !== STATE.home) { STATE.home = p.home; changed.home = true; }
    }
    if (p.away) {
      ensureTeam(p.away, p.awayName);
      if (p.away !== STATE.away) { STATE.away = p.away; changed.away = true; }
    }
    if (p.comp) STATE.comp = p.comp;
    else if ((changed.home || changed.away) && !p.comp) {
      const t = teamOf(STATE.home);
      const lg = (t?.leagues || []).find(l => COMPS[l]);
      if (lg) STATE.comp = lg;
    }
    const wasLive = STATE.live;
    if (p.live !== undefined) STATE.live = !!p.live;
    else if (changed.home || changed.away) STATE.live = false;
    if (p.live === false) manualAt = Date.now();
    const leftLive = wasLive && !STATE.live;
    if (leftLive && p.clock === undefined) STATE.clock = null;
    if (leftLive && p.added === undefined) { addedLock = null; STATE.added = 0; }
    if (changed.home && p.venue === undefined) STATE.venue = (VENUES[STATE.home] || "SEDE POR CONFIRMAR").toUpperCase();
    if (p.score !== undefined) STATE.score = parseScore(p.score, STATE.score);
    if (p.minute !== undefined) STATE.minute = clamp(+p.minute || 0, 0, 120);
    if (p.addedMax !== undefined) STATE.addedMax = clamp(+p.addedMax || 20, 1, 30);
    if (p.clock !== undefined) {
      const nextClock = p.clock && typeof p.clock === "object" ? p.clock : null;
      const nextHalf = nextClock && nextClock.half;
      if (addedLock && (nextHalf === "1H" || nextHalf === "2H" || nextHalf === "ET") && addedLock.half !== nextHalf) addedLock = null;
      STATE.clock = nextClock;
    }
    if (p.added !== undefined) {
      const v = clamp(+p.added || 0, 0, 30);
      if (source !== "live") {
        const half = clockHalfForState();
        STATE.added = clamp(v, 0, maxAddedFor(half));
        addedLock = STATE.added > 0 ? { half, base: STATE.added, activeAt: null } : null;
      } else if (!addedLock) {
        STATE.added = v;
      }
    }
    if (p.pens !== undefined) STATE.pens = parsePens(p.pens);
    if (p.round !== undefined) {
      const r = Number(p.round);
      STATE.round = Number.isFinite(r) && r > 0 ? r : null;
    }
    if (p.phase !== undefined) STATE.phase = String(p.phase || "").toUpperCase();
    else if (changed.home || changed.away || p.live) STATE.phase = "";
    if (p.phaseShort !== undefined) STATE.phaseShort = String(p.phaseShort || "").toUpperCase();
    else if (changed.home || changed.away || p.live) STATE.phaseShort = "";
    if (p.date) STATE.date = String(p.date).toUpperCase();
    if (p.kickoff) STATE.kickoff = String(p.kickoff);
    if (p.venue !== undefined) STATE.venue = p.venue ? String(p.venue).toUpperCase() : "SEDE POR CONFIRMAR";
    if (p.status) STATE.status = String(p.status).toUpperCase();
    if (p.clock !== undefined) startLiveClock();
    if (p.homeKit || p.kitHome) STATE.homeKit = p.homeKit || p.kitHome;
    if (p.awayKit || p.kitAway) STATE.awayKit = p.awayKit || p.kitAway;
    if (p.rotate !== undefined) { STATE.rotate = Math.max(0, +p.rotate || 0); resetRotate(); }
    if (p.tick !== undefined) STATE.tick = !!p.tick;
    if (p.events !== undefined) {
      STATE.events = Array.isArray(p.events) ? p.events : null;
      STATE.customEvents = Array.isArray(p.events);
    } else if (p.live) {
      STATE.events = [];          // en directo: nunca inventar incidencias
      STATE.customEvents = true;
    } else if (leftLive || changed.home || changed.away || p.score !== undefined) {
      STATE.events = null;
      STATE.customEvents = false;
    }
    if (p.stats !== undefined) {
      STATE.stats = p.stats && typeof p.stats === "object" ? p.stats : null;
      STATE.customStats = !!STATE.stats;
    } else if (p.live) {
      STATE.stats = null;         // en directo: nunca inventar estadísticas
      STATE.customStats = true;
    } else if (leftLive || changed.home || changed.away) {
      STATE.stats = null;
      STATE.customStats = false;
    }
    if (p.table !== undefined) STATE.table = Array.isArray(p.table) ? p.table : null;
    else if (leftLive) STATE.table = null;
    if (p.noTable !== undefined) STATE.noTable = !!p.noTable;
    if (p.noStats !== undefined) STATE.noStats = !!p.noStats;
    if (!STATE.live && (leftLive || changed.home || changed.away)) { STATE.noTable = false; STATE.noStats = false; }

    if (changed.home || changed.away) {
      activeSide = "home";
      resetRotate();
      ["homeCrest", "awayCrest"].forEach(id => { $(id).dataset.team = ""; });
    }
    let lineupDirty = changed.home || changed.away || !!(p.homeKit || p.kitHome || p.awayKit || p.kitAway);
    if (p.side === "home" || p.side === "away") { activeSide = p.side; lineupDirty = true; }
    renderAll(changed);
    const firstLive = paintInitialLive();
    if (lineupDirty || firstLive) renderLineup(activeSide);
    if (p.rotate !== undefined) updateRotate();
  }

  window.OREGONA_OVERLAY = {
    update: applyPatch,
    rotate: () => switchTo(activeSide === "home" ? "away" : "home"),
    state: () => JSON.parse(JSON.stringify(STATE))
  };
  window.addEventListener("message", e => {
    const d = e.data;
    if (d && d.type === "orejona:update") applyPatch(d.payload || d.state || d);
    if (d && d.type === "orejona:rotate") window.OREGONA_OVERLAY.rotate();
  });

  /* Panel local: misma máquina, otra pestaña (BroadcastChannel). */
  let panelBc = null;
  const pongState = () => Object.assign({}, STATE, {
    teams: [STATE.home, STATE.away].map(id => TEAMS[id]).filter(Boolean)
  });
  try {
    panelBc = new BroadcastChannel("orejona-overlay");
    panelBc.onmessage = e => {
      const d = e.data || {};
      if (d.type === "orejona:update") { applyPatch(d.payload || d); panelBc.postMessage({ type: "orejona:pong", state: pongState() }); }
      else if (d.type === "orejona:rotate") { window.OREGONA_OVERLAY.rotate(); panelBc.postMessage({ type: "orejona:pong", state: pongState() }); }
      else if (d.type === "orejona:ping") panelBc.postMessage({ type: "orejona:pong", state: pongState() });
    };
  } catch (err) { /* sin BroadcastChannel: quedan la URL y postMessage */ }

  /* ── stream SSE del backend Orejona (?live=0 lo desactiva) ─ */
  const liveMode = q.get("live") !== "0";
  if (liveMode && /^https?:$/.test(location.protocol)) {
    let source = null, tries = 0, retry = 0;
    const connect = () => {
      try { source = new EventSource((backendBase || "") + "/api/stream"); } catch (e) { return; }
      source.addEventListener("selected", e => {
        try {
          const d = JSON.parse(e.data);
          if (d && d.type === "selected") backendPaused = !!d.paused;
        } catch (err) { /* dato incompleto */ }
      });
      source.addEventListener("state", e => {
        try {
          const env = JSON.parse(e.data);
          if (backendPaused) return; // control manual activo en el panel
          const at = env && env.at;
          const p = env && env.state ? env.state : env;
          if (at && manualAt && at < manualAt) return; // patch anterior al control manual
          applyPatch(p, "live");
          if (panelBc) panelBc.postMessage({ type: "orejona:pong", state: pongState() });
        } catch (err) { /* dato incompleto */ }
      });
      source.onopen = () => { tries = 0; };
      source.onerror = () => {
        try { source.close(); } catch (e) { /* ya cerrado */ }
        tries += 1;
        // Reintento indefinido: si el backend se reinicia, el overlay vuelve solo.
        clearTimeout(retry);
        retry = setTimeout(connect, Math.min(15000, 1000 * Math.min(tries, 15)));
      };
    };
    connect();
  }

  /* ── API remota opcional (?api=https://...&poll=15) ─────── */
  const apiUrl = q.get("api");
  if (apiUrl) {
    const poll = Math.max(5, parseInt(q.get("poll"), 10) || 15) * 1000;
    const pull = async () => {
      try {
        const res = await fetch(apiUrl, { cache: "no-store" });
        if (res.ok) applyPatch(await res.json(), "live");
      } catch (e) { /* la API puede no estar disponible */ }
    };
    pull();
    setInterval(pull, poll);
  }

  /* ── escalado / preview + zoom y desplazamiento ─────────── */
  const FIT_LOCK = q.get("fit") === "0";
  const stageEl = $("stage");
  const view = { zoom: 1, x: 0, y: 0 };
  let fitScale = 1, fitLeft = 0, fitTop = 0;

  function baseScale() {
    return FIT_LOCK ? 1 : Math.min(window.innerWidth / 1920, window.innerHeight / 1080);
  }
  function applyView() {
    fitScale = baseScale();
    fitLeft = FIT_LOCK ? 0 : (window.innerWidth - 1920 * fitScale) / 2;
    fitTop = FIT_LOCK ? 0 : (window.innerHeight - 1080 * fitScale) / 2;
    stageEl.style.left = fitLeft + "px";
    stageEl.style.top = fitTop + "px";
    stageEl.style.transform = `translate(${view.x}px,${view.y}px) scale(${fitScale * view.zoom})`;
  }
  function resetView() {
    view.zoom = 1; view.x = 0; view.y = 0;
    applyView();
  }
  function zoomAt(mx, my, factor) {
    const z0 = view.zoom;
    const z1 = clamp(z0 * factor, 0.4, 6);
    if (Math.abs(z1 - z0) < 0.0001) return;
    const k = z1 / z0;
    view.x = mx - fitLeft - (mx - fitLeft - view.x) * k;
    view.y = my - fitTop - (my - fitTop - view.y) * k;
    view.zoom = z1;
    applyView();
  }

  /* Rueda = zoom hacia el cursor. Espacio + arrastrar (o botón central) =
     desplazamiento libre. Tecla 0 o doble clic = volver al encuadre. */
  let spaceDown = false, dragging = false, drag = null;
  window.addEventListener("wheel", e => {
    e.preventDefault();
    zoomAt(e.clientX, e.clientY, Math.exp(-e.deltaY * (e.deltaMode === 1 ? 0.05 : 0.0016)));
  }, { passive: false });
  window.addEventListener("keydown", e => {
    if (e.code === "Space" && !e.repeat) {
      spaceDown = true;
      document.body.classList.add("pan-ready");
      e.preventDefault();
    } else if (e.key === "0") {
      resetView();
    }
  });
  window.addEventListener("keyup", e => {
    if (e.code === "Space") {
      spaceDown = false;
      document.body.classList.remove("pan-ready");
      if (!dragging) document.body.classList.remove("panning");
    }
  });
  window.addEventListener("blur", () => {
    spaceDown = false; dragging = false; drag = null;
    document.body.classList.remove("pan-ready", "panning");
  });
  window.addEventListener("pointerdown", e => {
    if (e.button !== 1 && !(e.button === 0 && spaceDown)) return;
    dragging = true;
    drag = { x: e.clientX, y: e.clientY, px: view.x, py: view.y };
    document.body.classList.add("panning");
    e.preventDefault();
  });
  window.addEventListener("pointermove", e => {
    if (!dragging || !drag) return;
    view.x = drag.px + (e.clientX - drag.x);
    view.y = drag.py + (e.clientY - drag.y);
    applyView();
  });
  const endDrag = () => {
    if (!dragging) return;
    dragging = false; drag = null;
    document.body.classList.remove("panning");
  };
  window.addEventListener("pointerup", endDrag);
  window.addEventListener("pointercancel", endDrag);
  window.addEventListener("dblclick", resetView);
  window.addEventListener("resize", applyView);
  if (q.get("bg") === "1" || location.hash === "#bg") document.body.classList.add("preview");

  /* ── arranque ───────────────────────────────────────────── */
  applyView();
  initStatic();
  setInterval(tickRotate, 1000);
  clockTimer = setInterval(() => {
    if (!STATE.tick) return;
    if (STATE.live || STATE.clock) return; // el reloj en directo lo gobierna tickLiveClock
    const cap = STATE.minute <= 45 ? 45 : 90;
    if (STATE.minute < cap) {
      STATE.minute++;
    } else if (STATE.status === "LIVE" && STATE.added < maxAddedFor(STATE.minute <= 45 ? "1H" : "2H")) {
      STATE.added++;
    } else {
      return;
    }
    repaintClock();
  }, 60000);
})();
