const TAURI = window.__TAURI__;

// Tiny mock so the ui can be opened directly in a browser for styling work.
const mockCfg = {
  runtime_dir: "C:\\Users\\James\\Apps\\SnowLauncherB6\\Runtime",
  game_dir: "C:\\Users\\James\\Games\\Fortnite-10.40\\windows-10.40\\10.40",
  node_exe: "node.exe",
  users_dir: "C:\\Users\\James\\Apps\\SnowLauncherB6\\Runtime\\Server\\UserData",
  logs_dir: "C:\\Users\\James\\AppData\\Roaming\\Athena\\Logs",
  mongo_port: 27028,
  backend_port: 3551,
  matchmaker_port: 6969,
  xmpp_port: 70,
  difficulty: "mixed",
  bots_min: 99,
  bots_max: 99,
  edit_on_release: true,
};
const mockPlayers = ["ginger", "tswontwork69420"];
const mock = {
  config_get: async () => ({ ...mockCfg }),
  config_set: async ({ config }) => ({ ...config }),
  players: async () => [...mockPlayers],
  create_player: async ({ username }) => {
    if (!mockPlayers.includes(username)) mockPlayers.push(username);
    return [...mockPlayers];
  },
  launch: async () => "logs",
  stop_all: async () => true,
  status: async () => ({ mongo: true, backend: true, matchmaker: true, owned: [] }),
  builds: async () => ["10.40"],
  player_stats: async () => ({
    username: "ginger",
    modes: {
      solo: { matches: 128, wins: 21, kills: 512, deaths: 104, seconds: 14400, score: 0, top: 64, topWide: 96 },
      duo: { matches: 96, wins: 14, kills: 388, deaths: 88, seconds: 10800, score: 0, top: 44, topWide: 66 },
      squad: { matches: 88, wins: 19, kills: 421, deaths: 79, seconds: 9900, score: 0, top: 41, topWide: 60 },
    },
    total: { matches: 312, wins: 54, kills: 1321, deaths: 271, seconds: 35100, score: 0 },
    level: { season: 10, level: 42, xp: 1240, xpToNext: 2000, tier: 7 },
    vbucks: 1350,
  }),
  rename_player: async ({ username, newName }) => {
    const i = mockPlayers.indexOf(username);
    if (i >= 0) mockPlayers[i] = newName;
    return [...mockPlayers];
  },
  unlockall_status: async () => ({ enabled: false, available: 0 }),
  unlockall_set: async ({ enabled }) => ({ enabled, changed: 0, available: 0 }),
  extras_set: async ({ vbuck_overload, free_shop }) => ({ vbuckOverload: vbuck_overload, freeShop: free_shop }),
  delete_player: async ({ username }) => {
    const i = mockPlayers.indexOf(username);
    if (i >= 0) mockPlayers.splice(i, 1);
    return [...mockPlayers];
  },
  pick_build_dir: async () => "C:\\Users\\James\\Games\\Fortnite-10.40",
  validate_build: async () => "10.40",
};
const invoke = TAURI ? TAURI.core.invoke : async (name, args) => mock[name] && mock[name](args || {});
const listen = TAURI ? TAURI.event.listen : async () => {};
const appWindow = TAURI && TAURI.window && TAURI.window.getCurrentWindow
  ? TAURI.window.getCurrentWindow()
  : null;

const el = (id) => document.getElementById(id);
const stage = el("stage");
const profilesEl = el("profiles");
const playBtn = el("playBtn");
const consoleBtn = el("consoleBtn");
const logEl = el("log");
const consoleDlg = el("consoleDlg");
const newPlayerDlg = el("newPlayerDlg");
const newPlayerForm = el("newPlayerForm");
const newName = el("newName");
const newPlayerError = el("newPlayerError");


const READY_COPY = "Ready — services start with Play";
const LOADING_COPY = "Starting services…";
const PLAYING_COPY = "Playing — services online";
const ERROR_COPY = "Backend offline — open Console";

const state = {
  players: [],
  selected: null,
  mostPlayed: null,
  running: false,
  loading: false,
  statusError: false,
  servicesReady: false,
  cfg: null,
};

const AVATARS = {
  ginger: "assets/avatar-renegaderaider.png",
  tswontwork69420: "assets/avatar-skullltrooper.png",
};
const AVATAR_POOL = [
  "aerial_assault_trooper", "black_knight", "peely", "raptor", "recon_expert",
  "red_knight", "renegade_raider", "sparkle_specialist", "the_reaper", "the_visitor",
];
let userAvatars = {};
try { userAvatars = JSON.parse(localStorage.getItem("athena.avatars") || "{}"); } catch {}

function log(msg) {
  const stamp = new Date().toLocaleTimeString([], { hour12: false });
  logEl.textContent += `[${stamp}] ${msg}\n`;
  logEl.scrollTop = logEl.scrollHeight;
}

function applyStatus() {
  const phase = state.loading ? "loading" : state.running ? "playing" : "idle";
  playBtn.dataset.mode = phase;
  playBtn.disabled = state.loading || !state.selected;
  playBtn.setAttribute("aria-label", phase === "playing" ? "Stop" : "Play");
  stage.classList.toggle("loading", state.loading);
  stage.classList.toggle("error", !state.loading && state.statusError);
}

function avatarSrc(value) {
  if (!value) return null;
  return String(value).startsWith("data:") ? String(value) : "assets/avatars/" + value + ".png";
}
function avatarLabel(value) {
  if (!value) return "default";
  return String(value).startsWith("data:") ? "custom avatar" : String(value).replace(/_/g, " ");
}
function avatarFor(name) {
  const key = name.toLowerCase();
  if (userAvatars[key]) return avatarSrc(userAvatars[key]);
  return AVATARS[key] || null;
}
function persistAvatars() {
  try { localStorage.setItem("athena.avatars", JSON.stringify(userAvatars)); } catch {}
}
function saveAvatar(name, value) {
  const key = name.toLowerCase();
  if (value) userAvatars[key] = value; else delete userAvatars[key];
  persistAvatars();
}
function readAvatarFile(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error || new Error("read failed"));
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        try {
          const size = 256;
          const canvas = document.createElement("canvas");
          canvas.width = size;
          canvas.height = size;
          const ctx = canvas.getContext("2d");
          if (!ctx) throw new Error("no canvas");
          const scale = Math.max(size / img.width, size / img.height);
          const w = img.width * scale, h = img.height * scale;
          ctx.drawImage(img, (size - w) / 2, (size - h) / 2, w, h);
          resolve(canvas.toDataURL("image/png"));
        } catch (err) { reject(err); }
      };
      img.onerror = () => reject(new Error("unsupported image"));
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
  });
}
function pickCustomAvatar(onPick, errorEl) {
  const inp = document.createElement("input");
  inp.type = "file";
  inp.accept = "image/*";
  inp.addEventListener("change", () => {
    const file = inp.files && inp.files[0];
    if (!file) return;
    readAvatarFile(file).then((dataUrl) => {
      if (errorEl) errorEl.textContent = "";
      onPick(dataUrl);
    }).catch((e) => {
      log("custom avatar error: " + String(e));
      if (errorEl) errorEl.textContent = "Couldn't load that image.";
    });
  });
  inp.click();
}
let avatarTarget = null;
let pendingNewAvatar = null;
let pendingNewMode = "progression";
let editProfileSelection = null;
let editModeTouched = false;
let editProfileSeq = 0;
function renderAvatarButtons(grid, selectedValue, onPick, errorEl) {
  grid.innerHTML = "";
  for (const slug of AVATAR_POOL) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "avatar-opt" + (slug === selectedValue ? " sel" : "");
    b.title = slug.replace(/_/g, " ");
    const im = document.createElement("img");
    im.src = "assets/avatars/" + slug + ".png";
    im.alt = slug.replace(/_/g, " ");
    im.draggable = false;
    b.appendChild(im);
    b.addEventListener("click", () => onPick(slug));
    grid.appendChild(b);
  }
  const isCustom = typeof selectedValue === "string" && selectedValue.startsWith("data:");
  const cb = document.createElement("button");
  cb.type = "button";
  cb.className = "avatar-opt custom" + (isCustom ? " sel" : "");
  cb.title = isCustom ? "Change custom avatar" : "Upload custom avatar";
  cb.setAttribute("aria-label", cb.title);
  if (isCustom) {
    const im = document.createElement("img");
    im.src = selectedValue;
    im.alt = "Custom avatar";
    im.draggable = false;
    cb.appendChild(im);
  } else {
    const plus = document.createElement("span");
    plus.className = "avatar-add";
    plus.textContent = "+";
    cb.appendChild(plus);
  }
  cb.addEventListener("click", () => pickCustomAvatar(onPick, errorEl));
  grid.appendChild(cb);
}
function segModeValue(seg) {
  const active = seg.querySelector(".seg-btn.active");
  return active ? active.dataset.mode : "progression";
}
function setSegMode(seg, mode) {
  seg.querySelectorAll(".seg-btn").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
}
function bindSegMode(seg) {
  seg.querySelectorAll(".seg-btn").forEach((b) => b.addEventListener("click", () => setSegMode(seg, b.dataset.mode)));
}
function renderNewAvatarGrid() {
  renderAvatarButtons(el("newAvatarGrid"), pendingNewAvatar, (value) => {
    pendingNewAvatar = value;
    renderNewAvatarGrid();
  }, newPlayerError);
}
function renderEditAvatarGrid() {
  renderAvatarButtons(el("editAvatarGrid"), editProfileSelection, (value) => {
    editProfileSelection = value;
    renderEditAvatarGrid();
  }, el("editNameError"));
}
function openEditProfile(name) {
  avatarTarget = name;
  editModeTouched = false;
  editProfileSelection = userAvatars[name.toLowerCase()] || null;
  el("editNameError").textContent = "";
  el("editNameInput").value = name;
  renderEditAvatarGrid();
  const cached = profileModes[name.toLowerCase()];
  setSegMode(el("editModeSeg"), cached === "Unlock all" ? "unlockall" : "progression");
  if (!el("editProfileDlg").open) el("editProfileDlg").showModal();
  refreshSlides();
  requestAnimationFrame(() => { el("editNameInput").focus(); el("editNameInput").select(); });
  const seq = ++editProfileSeq;
  invoke("unlockall_status", { username: name }).then((res) => {
    if (seq !== editProfileSeq || avatarTarget !== name || !el("editProfileDlg").open) return;
    const mode = res && res.enabled ? "unlockall" : "progression";
    profileModes[name.toLowerCase()] = mode === "unlockall" ? "Unlock all" : "Progression";
    if (!editModeTouched) setSegMode(el("editModeSeg"), mode);
  }).catch(() => {});
}

function select(name) {
  state.selected = name;
  try { localStorage.setItem("athena.selected", name); } catch {}
  renderProfiles();
  if (document.querySelector('.pane[data-pane="profiles"]').classList.contains("active")) renderProfilePane();
  applyStatus();
}

function makeAvatar(name) {
  const wrap = document.createElement("span");
  wrap.className = "pavatar";
  const src = avatarFor(name);
  if (src) {
    const img = document.createElement("img");
    img.src = src;
    img.alt = "";
    img.draggable = false;
    wrap.appendChild(img);
  } else {
    wrap.textContent = name.trim().charAt(0).toUpperCase();
  }
  return wrap;
}

function renderProfiles() {
  profilesEl.innerHTML = "";
  for (const name of state.players) {
    const selected = name === state.selected;
    const card = document.createElement("button");
    card.type = "button";
    card.className = "pcard" + (selected ? " selected" : "");
    card.setAttribute("aria-pressed", selected ? "true" : "false");
    card.appendChild(makeAvatar(name));

    const label = document.createElement("span");
    label.className = "pname";
    label.textContent = name;
    card.appendChild(label);

    const sub = document.createElement("span");
    sub.className = "psub";
    sub.textContent = selected
      ? (name === state.mostPlayed ? "MOST PLAYED" : "SELECTED")
      : "SWITCH →";
    card.appendChild(sub);

    if (selected) {
      const check = document.createElement("span");
      check.className = "pcheck";
      check.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="#0b0e1a" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12.5 9 17.5 20 6.5"></path></svg>';
      card.appendChild(check);
    }

    card.addEventListener("click", () => {
      if (name !== state.selected) select(name);
    });
    profilesEl.appendChild(card);
  }
}

function openNewPlayer() {
  newPlayerError.textContent = "";
  pendingNewAvatar = null;
  pendingNewMode = "progression";
  newPlayerForm.reset();
  renderNewAvatarGrid();
  setSegMode(el("newModeSeg"), pendingNewMode);
  newPlayerDlg.showModal();
  refreshSlides();
  requestAnimationFrame(() => newName.focus());
}

function closeNewPlayer() {
  if (newPlayerDlg.open) newPlayerDlg.close();
}

function openConsole() {
  if (!consoleDlg.open) consoleDlg.showModal();
  consoleDlg.focus();
  logEl.scrollTop = logEl.scrollHeight;
}

function closeConsole() {
  if (consoleDlg.open) consoleDlg.close();
}

/* ---------- panes ---------- */
function moveRailThumb() {
  const act = document.querySelector(".rail-btn.active");
  const thumb = document.querySelector(".rail-thumb");
  if (act && thumb) thumb.style.transform = `translateY(${act.offsetTop}px)`;
}
function showPane(name) {
  document.querySelectorAll(".pane").forEach((p) => p.classList.toggle("active", p.dataset.pane === name));
  document.querySelectorAll(".rail-btn").forEach((b) => b.classList.toggle("active", b.dataset.pane === name));
  moveRailThumb();
  refreshSlides();
  if (name === "statistics") loadStats();
  if (name === "profiles") renderProfilePane();
  if (name === "library") refreshBuilds().then(() => renderLibrary());
  if (name === "modes") renderModes();
}
for (const btn of document.querySelectorAll(".rail-btn")) {
  btn.addEventListener("click", () => showPane(btn.dataset.pane));
}
moveRailThumb();
if (document.fonts && document.fonts.ready) document.fonts.ready.then(moveRailThumb);

/* ---------- modes pane ---------- */
/* Availability mirrors the matchmaker gates in playlists.cjs (reserve/prewarm): a mode is
   selectable only on builds that ship its playlist and that the backend will serve. Keep the
   build lists in sync with that file. Getaway/Creative have no host support yet (Erbium has no
   playlist branch for them), so they render unavailable everywhere. */
const MODE_PLAYGROUND_BUILDS = ["4.5", "5.10", "6.20", "7.40", "8.50", "9.40", "10.31", "10.40", "11.00", "12.50", "13.40", "14.60", "15.10", "16.00", "17.50", "18.40"];
const MODE_ARENA_BUILDS = ["8.50", "9.40", "10.31", "10.40", "11.00", "12.50", "13.40", "14.60", "15.10", "16.00", "17.50", "18.40"];
const MODE_SECTIONS = [
  { title: "Battle Royale", sub: "Core modes", tiles: [
    { id: "solo", name: "Solo", chip: "BR", color: "#274B8F" },
    { id: "duo", name: "Duo", chip: "BR", color: "#3A2E6E" },
    { id: "squad", name: "Squad", chip: "BR", color: "#1F5C4D" },
    { id: "intro", name: "Chapter 2 Intro", chip: "INTRO", color: "#4A3A6E", builds: ["11.00"] },
  ] },
  { title: "Limited Time", sub: "Available in this build", tiles: [
    { id: "solidgold", name: "Solid Gold", chip: "LTM", color: "#6E4A12", builds: ["10.40"] },
    { id: "50v50", name: "50v50", chip: "LTM", color: "#5C2E3E", builds: ["4.5", "10.40"] },
    { id: "oneshot", name: "One Shot", chip: "LTM", color: "#5C3A12", builds: ["10.40"] },
    { id: "getaway", name: "The Getaway", chip: "LTM", color: "#7A2E1F", unsupported: true },
  ] },
  { title: "Competitive & Creative", sub: "More ways to play", tiles: [
    { id: "arenasolo", name: "Arena Solo", chip: "RANKED", color: "#6E3A12", builds: MODE_ARENA_BUILDS },
    { id: "playground", name: "Playground", chip: "CREATIVE", color: "#14532D", builds: MODE_PLAYGROUND_BUILDS },
    { id: "eventtest", name: "Rocket Event", chip: "EVENT", color: "#333F5C", builds: ["4.5"] },
    { id: "creative", name: "Creative", chip: "CREATIVE", color: "#3E2E5C", unsupported: true, offLabel: "OFF" },
  ] },
];
function modeAvailLabel(tile, build) {
  if (tile.unsupported) return tile.offLabel || "NOT SUPPORTED";
  if (tile.builds && !tile.builds.includes(build)) return "NOT IN BUILD";
  return null;
}
function renderModes() {
  const build = (state.cfg && state.cfg.selected_build) || "";
  const season = SEASONS.find((s) => s.version === build);
  document.getElementById("modesSub").textContent = season ? `${season.name} (${build}) · playlists in this build` : `Build ${build} · playlists in this build`;
  document.getElementById("modesBuild").textContent = `Build ${build}`;
  const sel = (((state.cfg && state.cfg.selected_playlist) || "") + "").toLowerCase();
  const playing = playBtn && playBtn.dataset.mode === "playing";
  const scroll = document.getElementById("modesScroll");
  scroll.innerHTML = "";
  let selName = "", selAvail = true;
  for (const sec of MODE_SECTIONS) {
    const wrap = document.createElement("div");
    wrap.className = "mode-sec";
    const h = document.createElement("h3"); h.textContent = sec.title;
    const p = document.createElement("p"); p.textContent = sec.sub;
    const grid = document.createElement("div");
    grid.className = "mode-grid";
    grid.style.gridTemplateColumns = `repeat(${sec.tiles.length > 3 ? 4 : 3}, 1fr)`;
    for (const tile of sec.tiles) {
      const offLabel = modeAvailLabel(tile, build);
      const isSel = tile.id === sel && !offLabel;
      if (tile.id === sel) { selName = tile.name; selAvail = !offLabel; }
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "mode-tile" + (isSel ? " sel" : "") + (offLabel ? " off" : "");
      btn.style.background = offLabel ? "#232833" : tile.color;
      btn.title = offLabel ? `${tile.name} isn't available in build ${build}` : tile.name;
      btn.innerHTML = `<span class="shade"></span><span class="mode-chip">${tile.chip}</span><span class="mode-name"></span><span class="mode-status">${offLabel || (isSel ? (playing ? "PLAYING" : "SELECTED") : "SELECT")}</span>`;
      btn.querySelector(".mode-name").textContent = tile.name;
      if (!offLabel) btn.addEventListener("click", () => {
        if (state.cfg) state.cfg.selected_playlist = tile.id;
        invoke("set_ltm_override", { mode: tile.id }).catch(() => {});
        renderModes();
      });
      grid.appendChild(btn);
    }
    wrap.appendChild(h); wrap.appendChild(p); wrap.appendChild(grid);
    scroll.appendChild(wrap);
  }
  document.getElementById("modesSel").textContent = selName ? `Selected: ${selName}${selAvail ? "" : " · not in this build"}` : "";
}
document.getElementById("modesBuild").addEventListener("click", () => showPane("library"));

/* ---------- statistics pane ---------- */
function mainSeasonForVersion(v) {
  if (!v) return 4;
  if (/^1\.7/.test(v)) return 0;
  const m = parseInt(v, 10);
  return Number.isFinite(m) && m > 0 ? m : 4;
}
function statsSeasonParam() {
  const s = SEASONS.find((x) => x.id === libSeasonId);
  return mainSeasonForVersion((s && s.version) || (state.cfg && state.cfg.selected_build));
}
const fmtN = (n) => Number(n || 0).toLocaleString("en-US");
async function loadStats() {
  const user = state.selected;
  if (!user) return;
  let d = null;
  try { d = await invoke("player_stats", { username: user, season: statsSeasonParam() }); } catch (e) { /* backend down: keep dashes */ }
  const modes = (d && d.modes) || {};
  const total = (d && d.total) || {};
  const has = !!(d && (d.level != null || Object.keys(modes).length || total.matches));
  const dash = "—";
  const set = (id, txt) => { const n = el(id); if (n) n.textContent = txt; };
  if (!has) {
    ["stBarWins", "stBarTop", "stBarTopWide", "stBarMatches", "stWinPct", "stWins", "stKD", "stDeaths", "stKills", "stPlaytime"].forEach((id) => set(id, dash));
    ["stSegWins", "stSegTop", "stSegTopWide"].forEach((id) => { const n = el(id); if (n) n.style.width = "0%"; });
    document.querySelectorAll(".mode-cell strong").forEach((n) => (n.textContent = dash));
    return;
  }
  const M = modes.solo || {}, D = modes.duo || {}, S = modes.squad || {};
  const top = (M.top || 0) + (D.top || 0) + (S.top || 0);
  const topWide = (M.topWide || 0) + (D.topWide || 0) + (S.topWide || 0);
  const matches = total.matches || 0;
  set("stBarWins", fmtN(total.wins));
  set("stBarTop", fmtN(top));
  set("stBarTopWide", fmtN(topWide));
  set("stBarMatches", fmtN(matches));
  const pct = (n) => (matches ? (100 * n) / matches : 0);
  const setW = (id, w) => { const n = el(id); if (n) n.style.width = w; };
  setW("stSegWins", pct(total.wins || 0) + "%");
  setW("stSegTop", pct(top) + "%");
  setW("stSegTopWide", pct(topWide) + "%");
  set("stWinPct", matches ? ((100 * total.wins) / matches).toFixed(1) + "%" : dash);
  set("stWins", fmtN(total.wins));
  const deaths = total.deaths || 0;
  set("stKD", !matches ? dash : deaths > 0 ? ((total.kills || 0) / deaths).toFixed(2) : fmtN(total.kills));
  set("stDeaths", fmtN(deaths));
  set("stKills", fmtN(total.kills));
  const secs = total.seconds || 0;
  set("stPlaytime", secs ? `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m` : dash);
  document.querySelectorAll(".mode-row").forEach((row) => {
    const r = modes[row.dataset.mode] || {};
    const cells = row.querySelectorAll(".mode-cell strong");
    if (cells[0]) cells[0].textContent = fmtN(r.matches);
    if (cells[1]) cells[1].textContent = fmtN(r.wins);
    if (cells[2]) cells[2].textContent = fmtN(r.deaths);
    if (cells[3]) cells[3].textContent = fmtN(r.kills);
    if (cells[4]) cells[4].textContent = r.matches ? ((100 * r.wins) / r.matches).toFixed(1) + "%" : dash;
    if (cells[5]) cells[5].textContent = !r.matches ? dash : r.deaths > 0 ? ((r.kills || 0) / r.deaths).toFixed(2) : fmtN(r.kills);
  });
}

/* ---------- settings pane ---------- */
const MOD_CFG = {
  editOnRelease: "edit_on_release",
  resetOnRelease: "reset_on_release",
  turboBuild: "turbo_build",
  sprintDefault: "sprint_default",
  autoRun: "auto_run",
};

async function saveCfg(patch) {
  state.cfg = { ...(state.cfg || {}), ...patch };
  try { state.cfg = await invoke("config_set", { config: state.cfg }); }
  catch (e) { log("settings error: " + String(e)); }
}
function setSwitch(elx, on) { elx.setAttribute("aria-checked", on ? "true" : "false"); }
function bindSwitch(elx, get, set) {
  setSwitch(elx, get());
  elx.addEventListener("click", () => { const v = !get(); setSwitch(elx, v); set(v); });
}
const DIFF_DESC = {
  bot: "Bots will rarely shoot or build.",
  easy: "Bots have forgiving aim with basic building ability.",
  medium: "Bots have balanced aim, building and movement.",
  hard: "Bots are accurate and build aggressively.",
  variety: "A mix of difficulties that represent a real Fortnite match.",
  mixed: "A mix of difficulties that represent a real Fortnite match.",
  zerobuild: "Bots will never build. Easy difficulty. Only works on build 10.40.",
};
function setDiffDesc(v) { el("diffDesc").textContent = DIFF_DESC[v] || DIFF_DESC.variety; }
function applyExtrasToSelected() {
  if (!state.servicesReady || !state.selected) return;
  const cfg = state.cfg || {};
  invoke("extras_set", {
    username: state.selected,
    vbuck_overload: !!cfg.vbucks_overload,
    free_shop: !!cfg.free_shop,
  }).catch((e) => log("extras error: " + String(e)));
}
function applySettingsUI() {
  const cfg = state.cfg || {};
  document.querySelectorAll("#diffGrid button").forEach((b) =>
    b.classList.toggle("active", b.dataset.diff === cfg.difficulty));
  setDiffDesc(cfg.difficulty);
  el("botsInput").value = cfg.bots_min ?? 99;
  bindSwitch(el("vbuckToggle"), () => !!(state.cfg && state.cfg.vbucks_overload), (v) => {
    saveCfg({ vbucks_overload: v }).then(applyExtrasToSelected);
  });
  bindSwitch(el("shopToggle"), () => !!(state.cfg && state.cfg.free_shop), (v) => {
    saveCfg({ free_shop: v }).then(applyExtrasToSelected);
  });
  document.querySelectorAll("[data-mod]").forEach((sw) => {
    const key = MOD_CFG[sw.dataset.mod];
    if (!key) return;
    bindSwitch(sw, () => !!(state.cfg && state.cfg[key]), (v) => saveCfg({ [key]: v }));
  });
  el("fovRange").value = cfg.fov ?? 80;
  el("fovInput").value = cfg.fov ?? 80;
  el("botNames").value = Array.isArray(cfg.bot_names) ? cfg.bot_names.join("\n") : "";
  el("autoRunBind").value = cfg.auto_run_bind || "Left Shift";
  document.querySelectorAll(".adv-grid input[data-cfg]").forEach((inp) => { inp.value = cfg[inp.dataset.cfg] ?? ""; });
  el("portsInput").value = [cfg.mongo_port, cfg.backend_port, cfg.matchmaker_port, cfg.xmpp_port]
    .map((v) => v ?? "").join(" · ");
}
for (const tab of document.querySelectorAll(".tabbar .tab")) {
  tab.addEventListener("click", () => {
    document.querySelectorAll(".tabbar .tab").forEach((t) => t.classList.toggle("active", t === tab));
    document.querySelectorAll(".settings-page").forEach((p) => p.classList.toggle("active", p.dataset.page === tab.dataset.tab));
  });
}
for (const btn of document.querySelectorAll("#diffGrid button")) {
  btn.addEventListener("click", () => {
    document.querySelectorAll("#diffGrid button").forEach((b) => b.classList.toggle("active", b === btn));
    setDiffDesc(btn.dataset.diff);
    saveCfg({ difficulty: btn.dataset.diff });
  });
}
el("botsInput").addEventListener("change", (e) => {
  const v = Math.max(0, Math.min(100, Number(e.target.value) || 0));
  e.target.value = v;
  saveCfg({ bots_min: v, bots_max: v });
});
el("saveNamesBtn").addEventListener("click", async () => {
  const names = el("botNames").value
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
  await saveCfg({ bot_names: names });
  log(`bot names saved (${names.length})`);
});
for (const [range, num] of [[el("fovRange"), el("fovInput")], [el("fovInput"), el("fovRange")]]) {
  range.addEventListener("input", (e) => {
    const n = Number(e.target.value);
    if (!Number.isFinite(n)) return;
    num.value = range === el("fovRange") ? e.target.value : Math.max(60, Math.min(120, n));
  });
}
el("fovRange").addEventListener("change", (e) => saveCfg({ fov: +e.target.value }));
el("fovInput").addEventListener("change", (e) => {
  const n = Math.max(60, Math.min(120, Number(e.target.value) || 80));
  e.target.value = n;
  el("fovRange").value = n;
  saveCfg({ fov: n });
});
document.querySelectorAll(".adv-grid input[data-cfg]").forEach((inp) => {
  inp.addEventListener("change", () => saveCfg({ [inp.dataset.cfg]: inp.value }));
});
el("portsInput").addEventListener("change", (e) => {
  const nums = e.target.value.match(/\d+/g);
  if (!nums || nums.length < 4) { log("ports: expected 4 numbers (mongo · backend · matchmaker · xmpp)"); return; }
  saveCfg({ mongo_port: +nums[0], backend_port: +nums[1], matchmaker_port: +nums[2], xmpp_port: +nums[3] });
});
el("autoRunBind").addEventListener("change", (e) => { saveCfg({ auto_run_bind: e.target.value }); });

/* ---------- library pane ---------- */
/* Ch2 taglines for future entries: S1 "Drop Into A New World", S2 "Top Secret", S3 "Splashdown!", S4 "Nexus War", S5 "Zero Point", S6 "Primal", S7 "Invasion", S8 "Cubed". Ch2 durations: S1 Oct 15 2019 – Feb 19 2020, S2 Feb 20 – Jun 16 2020, S3 Jun 17 – Aug 26 2020, S4 Aug 27 – Dec 1 2020, S5 Dec 2 2020 – Mar 15 2021, S6 Mar 16 – Jun 7 2021, S7 Jun 8 – Sep 12 2021, S8 Sep 13 – Dec 4 2021. */
const SEASONS = [
  { id: "P", chapter: 1, name: "Pre Season", version: "1.7.2", dates: "Sep 12, 2017 – Oct 25, 2017", tagline: "The Early Days", title: ["THE EARLY", "DAYS"], desc: "The Battle Royale beta. One island, basics only.", state: "none", keyart: "assets/keyart-ch1spre.png", url: "https://builds.rebootfn.org/windows-1.7.2.zip" },
  { id: "1", chapter: 1, name: "Season 1", version: "1.8.2", dates: "Oct 26, 2017 – Dec 13, 2017", tagline: "First Steps", title: ["FIRST", "STEPS"], desc: "One giant island, one hundred players. The storm circle is born.", state: "none", keyart: "assets/keyart-ch1s1.png", url: "https://builds.rebootfn.org/windows-1.8.2.rar" },
  { id: "2", chapter: 1, name: "Season 2", version: "2.4", dates: "Dec 14, 2017 – Feb 21, 2018", tagline: "Fort Knights", title: ["FORT", "KNIGHTS"], desc: "A new Battle Pass arrives with battle stars to earn.", state: "none", keyart: "assets/keyart-ch1s2.png", url: "" },
  { id: "3", chapter: 1, name: "Season 3", version: "3.501", dates: "Feb 22 – Apr 30, 2018", tagline: "Meteor Strike", title: ["METEOR", "STRIKE"], desc: "A flaming meteor hurtles toward the island.", state: "none", keyart: "assets/keyart-ch1s3.png", url: "https://builds.rebootfn.org/windows-3.501.zip" },
  { id: "4", chapter: 1, name: "Season 4", version: "4.5", dates: "May 1 – Jul 11, 2018", tagline: "Brace For Impact", title: ["BRACE FOR", "IMPACT"], desc: "Superheroes save the island. Villains have other plans.", state: "none", keyart: "assets/keyart-ch1s4.png", url: "https://builds.rebootfn.org/windows-4.5.rar" },
  { id: "5", chapter: 1, name: "Season 5", version: "5.10", dates: "Jul 12 – Sep 27, 2018", tagline: "Worlds Collide", title: ["WORLDS", "COLLIDE"], desc: "Rifts open across the island, bringing new places and strange visitors", state: "installed", keyart: "assets/keyart-ch1s5.png", url: "https://builds.rebootfn.org/windows-5.10.rar" },
  { id: "6", chapter: 1, name: "Season 6", version: "6.20", dates: "Sep 27 – Dec 5, 2018", tagline: "Darkness Rises", title: ["DARKNESS", "RISES"], desc: "The Cube's energy is absorbed and the island transforms.", state: "installed", keyart: "assets/keyart-ch1s6.png", url: "https://builds.rebootfn.org/windows-6.20.zip" },
  { id: "7", chapter: 1, name: "Season 7", version: "7.40", dates: "Dec 6, 2018 – Feb 27, 2019", tagline: "You Better Watch Out", title: ["YOU BETTER", "WATCH OUT"], desc: "The Ice Storm arrives and the island freezes over.", state: "installed", keyart: "assets/keyart-ch1s7.png", url: "https://builds.rebootfn.org/windows-7.40.rar" },
  { id: "8", chapter: 1, name: "Season 8", version: "8.50", dates: "Feb 28 – May 8, 2019", tagline: "X Marks The Spot", title: ["X MARKS", "THE SPOT"], desc: "A volcano erupts. Jungle, slipstreams and buried treasure.", state: "none", keyart: "assets/keyart-ch1s8.png", url: "https://builds.rebootfn.org/windows-8.50.zip" },
  { id: "9", chapter: 1, name: "Season 9", version: "9.40", dates: "May 9 – Jul 31, 2019", tagline: "The Future Is Yours", title: ["THE FUTURE", "IS YOURS"], desc: "Slipstream network, Neo Tilted and a volcanic future.", state: "none", keyart: "assets/keyart-ch1s9.png", url: "https://builds.rebootfn.org/windows-9.40.zip" },
  { id: "X", chapter: 1, name: "Season X", version: "10.40", dates: "Aug 1 – Oct 13, 2019", tagline: "Out Of Time", title: ["OUT OF", "TIME"], desc: "The original island's final season. Rift zones rewrite familiar places as time collapses.", state: "installed", keyart: "assets/keyart-ch1s10.png", url: "https://builds.rebootfn.org/windows-10.40.rar" },
];
let libChapter = 1;
let libSeasonId = "X";
let libX = 0, libTargetX = 0, libGeom = null, libHover = -1, libRaf = 0, libStartIdx = 0;
const LIB_PAGE = 5;
let installedVersions = new Set();
function seasonIndexOfVersion(v) {
  if (v === "1.7.2") return 0;
  const m = /^(\d+)\./.exec(v || "");
  if (!m) return null;
  const major = Number(m[1]);
  return major >= 1 && major <= 18 ? major : null;
}
function seasonGlobalIndex(s) {
  if (s.id === "P") return 0;
  return s.chapter === 1 ? (s.id === "X" ? 10 : Number(s.id)) : 10 + Number(s.id);
}
function installedVersionFor(s) {
  const gi = seasonGlobalIndex(s);
  for (const v of installedVersions) if (seasonIndexOfVersion(v) === gi) return v;
  return null;
}
function seasonState(s) {
  if (installedVersionFor(s)) return "installed";
  return s.state === "downloading" ? "downloading" : "none";
}
async function refreshBuilds() {
  try {
    const v = await invoke("builds");
    installedVersions = new Set(Array.isArray(v) ? v : []);
  } catch {}
}
function libSeasons() { return SEASONS.filter((s) => s.chapter === libChapter); }
function applySeasonToMain(s) {
  document.querySelector(".title .l1").textContent = s.title[0];
  document.querySelector(".title .l2").textContent = s.title[1];
  applyTheme(s);
  log(`build selected: ${s.name} (${s.version})`);
}

/* ---------- season theming: accent derived from keyart ---------- */
const accentCache = new Map();
let currentAccent = { r: 87, g: 190, b: 222 };
let accentRaf = null;
function rgbToHsl(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2;
  if (mx === mn) return { h: 0, s: 0, l };
  const d = mx - mn, s = l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn);
  let h;
  if (mx === r) h = ((g - b) / d + (g < b ? 6 : 0));
  else if (mx === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return { h: h * 60, s, l };
}
function hslToRgb(h, s, l) {
  const c = (1 - Math.abs(2 * l - 1)) * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = l - c / 2;
  let r = 0, g = 0, b = 0;
  if (h < 60) { r = c; g = x; } else if (h < 120) { r = x; g = c; }
  else if (h < 180) { g = c; b = x; } else if (h < 240) { g = x; b = c; }
  else if (h < 300) { r = x; b = c; } else { r = c; b = x; }
  return { r: Math.round((r + m) * 255), g: Math.round((g + m) * 255), b: Math.round((b + m) * 255) };
}
function extractAccent(src, cb) {
  const fallback = { r: 87, g: 190, b: 222 };
  if (accentCache.has(src)) return cb(accentCache.get(src));
  const img = new Image();
  img.onload = () => {
    let out = fallback;
    try {
      const cv = document.createElement("canvas");
      cv.width = 144; cv.height = 81;
      const ctx = cv.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(img, 0, 0, 144, 81);
      const d = ctx.getImageData(0, 0, 144, 81).data;
      const bins = new Map();
      for (let i = 0; i < d.length; i += 4) {
        if (d[i + 3] < 200) continue;
        const hsl = rgbToHsl(d[i], d[i + 1], d[i + 2]);
        if (hsl.s < 0.35 || hsl.l < 0.30 || hsl.l > 0.75) continue;
        const key = ((d[i] >> 4) << 8) | ((d[i + 1] >> 4) << 4) | (d[i + 2] >> 4);
        const e = bins.get(key) || { n: 0, r: 0, g: 0, b: 0 };
        e.n++; e.r += d[i]; e.g += d[i + 1]; e.b += d[i + 2];
        bins.set(key, e);
      }
      let best = null, bs = -1;
      for (const e of bins.values()) {
        const r = e.r / e.n, g = e.g / e.n, b = e.b / e.n;
        const hsl = rgbToHsl(r, g, b);
        const score = e.n * Math.pow(hsl.s, 2) * (1 - Math.abs(hsl.l - 0.55));
        if (score > bs) { bs = score; best = { r, g, b }; }
      }
      if (best) {
        const hsl = rgbToHsl(best.r, best.g, best.b);
        out = hslToRgb(hsl.h, Math.max(hsl.s, 0.62), Math.min(0.65, Math.max(0.5, hsl.l)));
      }
    } catch (e) { /* canvas tainted: keep fallback */ }
    accentCache.set(src, out);
    cb(out);
  };
  img.onerror = () => cb(fallback);
  img.src = src;
}
function animateAccent(to) {
  const from = { ...currentAccent };
  if (accentRaf) cancelAnimationFrame(accentRaf);
  const t0 = performance.now(), dur = 650;
  const step = (now) => {
    let k = Math.min(1, (now - t0) / dur);
    k = k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2;
    currentAccent = {
      r: Math.round(from.r + (to.r - from.r) * k),
      g: Math.round(from.g + (to.g - from.g) * k),
      b: Math.round(from.b + (to.b - from.b) * k),
    };
    document.documentElement.style.setProperty("--accent", `rgb(${currentAccent.r},${currentAccent.g},${currentAccent.b})`);
    if (k < 1) accentRaf = requestAnimationFrame(step);
  };
  accentRaf = requestAnimationFrame(step);
}
function applyTheme(season) {
  extractAccent(season.keyart, animateAccent);
  const base = document.querySelector(".keyart:not(.keyart-fade)");
  const fade = el("keyartFade");
  if (!base || !fade || base.src.endsWith(season.keyart)) return;
  fade.src = season.keyart;
  fade.classList.add("show");
  setTimeout(() => { base.src = season.keyart; fade.classList.remove("show"); }, 680);
}
function renderLibrary(keepWindow = false) {
  const list = libSeasons();
  let s = list.find((x) => x.id === libSeasonId) || list.find((x) => x.state === "installed") || list[0];
  if (!s) {
    el("libTitle").textContent = "Chapter " + libChapter;
    el("libTagline").textContent = "No builds yet";
    el("libDates").textContent = "";
    el("libDesc").textContent = "";
    el("libThumbTag").hidden = true;
    el("libPlay").hidden = true; el("libSelect").hidden = true; el("libProgress").hidden = true;
    libGeom = null;
    return;
  }
  libSeasonId = s.id;
  el("libTitle").textContent = s.name;
  el("libTagline").textContent = s.tagline;
  el("libDates").textContent = s.dates;
  el("libDesc").textContent = s.desc;
  el("libThumb").src = s.keyart;
  const st = seasonState(s);
  const tag = el("libThumbTag");
  tag.hidden = st !== "installed";
  const prog = el("libProgress");
  if (st === "downloading") {
    el("libPlay").hidden = true; el("libSelect").hidden = true; prog.hidden = false;
    el("libBarFill").style.width = s.pct + "%";
    el("libBarText").textContent = `Downloading ${s.pct}%`;
  } else {
    prog.hidden = true; el("libSelect").hidden = false;
    el("libPlay").hidden = false;
    el("libPlay").textContent = st === "installed" ? "Select build" : "Download";
    el("libPlay").title = st === "downloading" ? "" : s.url;
  }
  // infinite canvas carousel: pills drawn at fractional offsets from an
  // unbounded libX (modulo the total loop width) — no DOM nodes, no snap,
  // no boundary. perf-mode positions instantly.
  const pillsEl = el("libPills");
  const N = list.length;
  const chapterChanged = pillsEl.dataset.chapter !== String(libChapter);
  if (chapterChanged || !libGeom) {
    pillsEl.dataset.chapter = String(libChapter);
    libMeasure();
    const selIdx0 = list.findIndex((x) => x.id === s.id);
    const start0 = Math.max(0, Math.min(selIdx0 < 0 ? 0 : selIdx0, Math.max(0, N - LIB_PAGE)));
    libStartIdx = start0;
    libX = libTargetX = libGeom && libGeom.total ? libTargetForStart(start0) : 0;
    libHover = -1;
  }
  libResize();
  if (!keepWindow) {
    const selIdx = list.findIndex((x) => x.id === s.id);
    if (selIdx >= 0 && libGeom && libGeom.total && !libPillVisible(selIdx)) libSeekSeason(s.id);
  }
  libDraw();
}
for (const b of document.querySelectorAll(".seg-chapter .seg-btn")) {
  b.addEventListener("click", () => {
    document.querySelectorAll(".seg-chapter .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
    libChapter = Number(b.dataset.chapter);
    renderLibrary();
  });
}
function libPerf() { return document.documentElement.classList.contains("perf-mode"); }
function libMeasure() {
  const list = libSeasons();
  const ctx = el("libCanvas").getContext("2d");
  ctx.font = "700 13px Inter, sans-serif";
  const GAP = 12, PAD = 36;
  const widths = list.map((s) => Math.ceil(ctx.measureText(s.name).width) + PAD);
  const prefix = [];
  let acc = 0;
  widths.forEach((w) => { prefix.push(acc); acc += w + GAP; });
  libGeom = { list, widths, prefix, total: acc, gap: GAP };
}
function libResize() {
  const cv = el("libCanvas");
  const box = el("libPills");
  const w = box.clientWidth;
  if (!w) return;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const W = Math.round(w * dpr), H = Math.round(40 * dpr);
  if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; }
  cv.getContext("2d").setTransform(dpr, 0, 0, dpr, 0, 0);
  if (libGeom && libGeom.total && libX === libTargetX) {
    libTargetX = libTargetForStart(libStartIdx);
    libX = libTargetX;
  }
}
function libMod(x) { const t = libGeom.total; return ((x % t) + t) % t; }
function libIndexAt(x) {
  const m = libMod(x);
  const p = libGeom.prefix;
  let idx = 0;
  for (let i = 0; i < p.length; i++) if (p[i] <= m) idx = i;
  return idx;
}
function libPillVisible(i) {
  const N = libGeom.list.length;
  const start = ((libStartIdx % N) + N) % N;
  return (((i - start) % N) + N) % N < LIB_PAGE;
}
function rr(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}
function libDraw() {
  if (!libGeom || !libGeom.total) return;
  const cv = el("libCanvas");
  const W = el("libPills").clientWidth, H = 40;
  if (!W) return;
  const ctx = cv.getContext("2d");
  ctx.clearRect(0, 0, W, H);
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#57bede";
  const { list, widths, prefix, total } = libGeom;
  const repBase = Math.floor(libX / total);
  for (let rep = repBase - 1; rep <= repBase + 1; rep++) {
    for (let i = 0; i < list.length; i++) {
      const sx = prefix[i] - libX + rep * total;
      const w = widths[i];
      if (sx + w < 0 || sx > W) continue;
      const sel = list[i].id === libSeasonId;
      const hov = !sel && i === libHover;
      rr(ctx, sx + 0.5, 0.5, w - 1, H - 1, 12);
      ctx.fillStyle = sel ? accent : hov ? "rgba(255,255,255,.12)" : "rgba(255,255,255,.06)";
      ctx.fill();
      if (!sel) { ctx.strokeStyle = "rgba(255,255,255,.16)"; ctx.lineWidth = 1; ctx.stroke(); }
      ctx.font = sel ? "700 13px Inter, sans-serif" : "600 13px Inter, sans-serif";
      ctx.fillStyle = sel ? "#0b0e1a" : "rgba(255,255,255,.75)";
      ctx.fillText(list[i].name, sx + w / 2, H / 2 + 0.5);
    }
  }
}
function libAnimLoop() {
  libRaf = 0;
  const d = libTargetX - libX;
  if (Math.abs(d) < 0.05) { libX = libTargetX; libDraw(); return; }
  libX += d * 0.16;
  libDraw();
  libRaf = requestAnimationFrame(libAnimLoop);
}
function libKick() {
  if (libPerf()) { libX = libTargetX; libDraw(); return; }
  if (!libRaf) libRaf = requestAnimationFrame(libAnimLoop);
}
function libBoundary(k) {
  const N = libGeom.list.length;
  const q = Math.floor(k / N);
  const r = ((k % N) + N) % N;
  return libGeom.prefix[r] + q * libGeom.total;
}
function libTargetForStart(k) {
  const N = libGeom.list.length;
  let winW = 0;
  for (let j = 0; j < LIB_PAGE; j++) winW += libGeom.widths[(((k + j) % N) + N) % N] + libGeom.gap;
  winW -= libGeom.gap;
  const vpW = el("libPills").clientWidth;
  const pad = Math.max(0, (vpW - winW) / 2);
  return libBoundary(k) - pad;
}
function libStep(dir) {
  if (!libGeom || !libGeom.total || libGeom.list.length < 2) return;
  libStartIdx += dir;
  libTargetX = libTargetForStart(libStartIdx);
  libKick();
}
function libSeekSeason(id) {
  if (!libGeom || !libGeom.total) return;
  const i = libGeom.list.findIndex((s) => s.id === id);
  if (i < 0) return;
  const N = libGeom.list.length;
  const base = i - 2;
  const k = Math.round((libStartIdx - base) / N);
  libStartIdx = base + k * N;
  libTargetX = libTargetForStart(libStartIdx);
  libKick();
}
function libHit(x) {
  if (!libGeom || !libGeom.total) return -1;
  const m = libMod(libX + x);
  const idx = libIndexAt(libX + x);
  return m - libGeom.prefix[idx] <= libGeom.widths[idx] ? idx : -1;
}
const libCv = el("libCanvas");
libCv.addEventListener("mousemove", (e) => {
  const r = libCv.getBoundingClientRect();
  const idx = libHit(e.clientX - r.left);
  if (idx !== libHover) { libHover = idx; libCv.style.cursor = idx >= 0 ? "pointer" : "default"; libDraw(); }
});
libCv.addEventListener("mouseleave", () => { libHover = -1; libCv.style.cursor = "default"; libDraw(); });
libCv.addEventListener("click", (e) => {
  const r = libCv.getBoundingClientRect();
  const idx = libHit(e.clientX - r.left);
  if (idx < 0 || !libGeom) return;
  libSeasonId = libGeom.list[idx].id;
  renderLibrary(true);
  libSeekSeason(libSeasonId);
});
if (window.ResizeObserver) new ResizeObserver(() => { libResize(); libDraw(); }).observe(el("libPills"));
if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => { if (libGeom) { libMeasure(); libResize(); libDraw(); } });
el("libPrev").addEventListener("click", () => libStep(-1));
el("libNext").addEventListener("click", () => libStep(1));
el("libSelect").addEventListener("click", () => findBuild());
function selectBuild(s) {
  applySeasonToMain(s);
  saveCfg({ selected_build: installedVersionFor(s) || s.version });
}
el("libPlay").addEventListener("click", () => {
  const s = SEASONS.find((x) => x.id === libSeasonId);
  if (!s) return;
  if (seasonState(s) === "installed") selectBuild(s);
  else if (s.url) { log(`opening download link for ${s.name} (${s.version})`); invoke("open_url", { url: s.url }).catch((e) => log("download link error: " + String(e))); }
  else log(`no download link available for ${s.name} yet`);
});


/* ---------- find build modal ---------- */
function buildPaths() {
  try { return JSON.parse(localStorage.getItem("athena.buildPaths") || "{}"); } catch { return {}; }
}
async function findBuild() {
  let path = null;
  try { path = await invoke("pick_build_dir"); } catch (e) { log("find build error: " + String(e)); return; }
  if (!path) return;
  let version = null;
  try { version = await invoke("validate_build", { path }); } catch { return; } // Rust shows the error box
  const paths = buildPaths();
  paths[version] = path;
  try { localStorage.setItem("athena.buildPaths", JSON.stringify(paths)); } catch {}
  installedVersions.add(version);
  saveCfg({ build_paths: { ...((state.cfg && state.cfg.build_paths) || {}), [version]: path } });
  const s = SEASONS.find((x) => x.version === version);
  if (s) { libChapter = s.chapter; libSeasonId = s.id; selectBuild(s); }
  document.querySelectorAll(".seg-chapter .seg-btn").forEach((b) =>
    b.classList.toggle("active", Number(b.dataset.chapter) === libChapter));
  renderLibrary();
  log(`build registered: ${path}`);
}

/* ---------- profiles pane ---------- */
const AVATAR_COLORS = ["#f9a826", "#d66ba0", "#6b9fd6", "#57bede", "#e8a33d", "#c65b8f", "#5b8fc6"];
let detailName = null;
let profileDetailSeq = 0;
const profileModes = {};
const profileModePending = new Set();
function profileColor(name) {
  let h = 0;
  for (const ch of name.toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return AVATAR_COLORS[h % AVATAR_COLORS.length];
}
function profileMode(name) {
  return profileModes[name.toLowerCase()] || "Progression";
}
function fillAvatar(wrap, name) {
  wrap.textContent = "";
  const src = avatarFor(name);
  if (src) {
    const img = document.createElement("img");
    img.src = src; img.alt = ""; img.draggable = false;
    wrap.appendChild(img);
  } else {
    wrap.style.background = profileColor(name);
    wrap.textContent = name.trim().charAt(0).toUpperCase();
  }
}
function ensureProfileMode(name) {
  const key = name.toLowerCase();
  if (profileModes[key] || profileModePending.has(key)) return;
  profileModePending.add(key);
  invoke("unlockall_status", { username: name }).then((res) => {
    profileModes[key] = res && res.enabled ? "Unlock all" : "Progression";
    if (document.querySelector('.pane[data-pane="profiles"]').classList.contains("active")) renderProfilePane();
  }).catch(() => {
    profileModes[key] = "Progression";
  }).finally(() => profileModePending.delete(key));
}
async function loadProfileStats(name) {
  try {
    const d = await invoke("player_stats", { username: name, season: statsSeasonParam() });
    const total = (d && d.total) || {};
    return { total, has: !!(d && (d.level != null || total.matches)) };
  } catch {
    return { total: {}, has: false };
  }
}
function renderProfilePane() {
  const rowsEl = el("profileRows");
  rowsEl.innerHTML = "";
  const isEmpty = state.players.length === 0;
  el("profilesEmpty").hidden = !isEmpty;
  document.querySelector(".profiles-list").hidden = isEmpty;
  document.querySelector(".profile-detail").hidden = isEmpty;
  document.querySelector(".profiles-panel").classList.toggle("empty", isEmpty);
  if (isEmpty) return;
  if (!state.players.includes(detailName)) detailName = state.selected || state.players[0] || null;
  for (const name of state.players) {
    ensureProfileMode(name);
    const row = document.createElement("button");
    row.type = "button";
    row.className = "profile-row" + (name === detailName ? " sel" : "");
    const av = document.createElement("span");
    av.className = "pav";
    fillAvatar(av, name);
    row.appendChild(av);
    const mid = document.createElement("span");
    mid.className = "pmeta";
    mid.innerHTML = `<b></b><small></small>`;
    mid.querySelector("b").textContent = name;
    mid.querySelector("small").textContent = profileMode(name);
    row.appendChild(mid);
    if (name === state.selected) { const d = document.createElement("span"); d.className = "pdot"; row.appendChild(d); }
    row.addEventListener("click", () => { detailName = name; select(name); });
    rowsEl.appendChild(row);
  }
  if (!detailName) return;
  const name = detailName;
  fillAvatar(el("profileAvatar"), name);
  el("profileName").textContent = name;
  const settxt = (id, txt) => { const n = el(id); if (n) n.textContent = txt; };
  settxt("profilePlaytime", "—");
  settxt("profileMatches", "—");
  settxt("profileKills", "—");
  const seq = ++profileDetailSeq;
  loadProfileStats(name).then(({ total, has }) => {
    if (seq !== profileDetailSeq || detailName !== name) return;
    if (!has) return;
    const secs = total.seconds || 0;
    settxt("profilePlaytime", secs ? `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m` : "—");
    settxt("profileMatches", total.matches ? fmtN(total.matches) : "—");
    settxt("profileKills", total.matches ? fmtN(total.kills) : "—");
  });
}
bindSegMode(el("newModeSeg"));
bindSegMode(el("editModeSeg"));
el("editModeSeg").addEventListener("click", (e) => {
  if (e.target.closest(".seg-btn")) editModeTouched = true;
});
el("profileNewBtn").addEventListener("click", openNewPlayer);
el("emptyNewBtn").addEventListener("click", openNewPlayer);
el("profileEditBtn").addEventListener("click", () => { if (detailName) openEditProfile(detailName); });
el("editProfileClose").addEventListener("click", () => el("editProfileDlg").close());
el("editDeleteBtn").addEventListener("click", () => {
  if (!el("deletePlayerDlg").open) el("deletePlayerDlg").showModal();
});
el("editProfileForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  const oldName = avatarTarget;
  const next = el("editNameInput").value.trim();
  if (!oldName) return;
  const renamed = next !== oldName;
  if (renamed && !/^[a-zA-Z0-9_ -]{3,24}$/.test(next)) {
    el("editNameError").textContent = "3–24 letters, numbers, spaces, _ or -";
    return;
  }
  el("editNameError").textContent = "";
  let finalName = oldName;
  try {
    if (renamed) {
      const list = await invoke("rename_player", { username: oldName, newName: next });
      finalName = next;
      const oldKey = oldName.toLowerCase();
      const newKey = next.toLowerCase();
      if (userAvatars[oldKey]) {
        userAvatars[newKey] = userAvatars[oldKey];
        delete userAvatars[oldKey];
        persistAvatars();
      }
      if (profileModes[oldKey]) {
        profileModes[newKey] = profileModes[oldKey];
        delete profileModes[oldKey];
      }
      if (state.selected === oldName) state.selected = next;
      if (detailName === oldName) detailName = next;
      avatarTarget = next;
      state.players = Array.isArray(list) ? list : state.players.map((n) => n === oldName ? next : n);
      try { localStorage.setItem("athena.selected", state.selected || ""); } catch {}
    }
    saveAvatar(finalName, editProfileSelection);
    const mode = segModeValue(el("editModeSeg"));
    profileModes[finalName.toLowerCase()] = mode === "unlockall" ? "Unlock all" : "Progression";
    try {
      await invoke("unlockall_set", { username: finalName, enabled: mode === "unlockall" });
    } catch (err) {
      log(`progression mode save failed: ${err}`);
    }
    el("editProfileDlg").close();
    renderProfiles();
    renderProfilePane();
    applyStatus();
    log(renamed ? `renamed ${oldName} → ${finalName}` : `${finalName}: profile updated`);
  } catch (err) {
    el("editNameError").textContent = String(err).replace(/^[^:]*:\s*/, "").replace(/\s*\(HTTP \d+\)$/, "");
  }
});
el("deletePlayerCancel").addEventListener("click", () => el("deletePlayerDlg").close());
el("deletePlayerClose").addEventListener("click", () => el("deletePlayerDlg").close());
el("deletePlayerConfirm").addEventListener("click", async () => {
  const name = avatarTarget;
  const btn = el("deletePlayerConfirm");
  btn.disabled = true;
  try {
    const list = await invoke("delete_player", { username: name });
    state.players = Array.isArray(list) ? list : [];
    if (state.selected === name) state.selected = state.players[0] || null;
    const key = name.toLowerCase();
    delete userAvatars[key];
    persistAvatars();
    delete profileModes[key];
    el("deletePlayerDlg").close();
    el("editProfileDlg").close();
    renderProfiles();
    renderProfilePane();
    log("deleted profile " + name);
  } catch (e) {
    log("delete profile failed: " + e);
  }
  btn.disabled = false;
});

function applyPlayers(names) {
  state.players = Array.isArray(names) ? names : [];
  state.mostPlayed = state.players[0] || null;
  let saved = null;
  try { saved = localStorage.getItem("athena.selected"); } catch {}
  state.selected = state.players.includes(saved) ? saved : (state.players[0] || null);
}

async function loadPlayers() {
  state.loading = true;
  applyStatus();
  try {
    const st = await invoke("status").catch(() => null);
    state.servicesReady = !!(st && st.backend);
    const names = await invoke("players");
    applyPlayers(names);
    state.loading = false;
    renderProfiles();
    applyStatus();
  } catch (e) {
    state.loading = false;
    state.statusError = true;
    log("ERROR: " + String(e));
    renderProfiles();
    applyStatus();
  }
}

let refreshingPlayers = false;
async function refreshPlayers() {
  if (refreshingPlayers) return;
  refreshingPlayers = true;
  try {
    const names = await invoke("players");
    applyPlayers(names);
    renderProfiles();
    applyStatus();
  } catch (e) {
    log("profiles error: " + String(e));
  } finally {
    refreshingPlayers = false;
  }
}

async function pollStatus() {
  try {
    const st = await invoke("status");
    if (!st) return;
    const wasReady = state.servicesReady;
    state.servicesReady = !!st.backend;
    if (state.servicesReady && !wasReady) {
      refreshPlayers();
    }
    if (!state.loading) {
      const owned = Array.isArray(st.owned) ? st.owned : [];
      const active = owned.includes("game") || owned.includes("host");
      if (active !== state.running) {
        state.running = active;
        applyStatus();
      }
    }
  } catch (e) {
    if (!state.running && !state.loading && !state.statusError) {
      state.statusError = true;
      applyStatus();
    }
  }
}

playBtn.addEventListener("click", async () => {
  if (state.loading) return;
  if (state.running) {
    try {
      await invoke("stop_all");
      log("stopped all processes");
    } catch (e) {
      log("stop error: " + String(e));
    }
    state.running = false;
    applyStatus();
    return;
  }
  if (!state.selected) return;
  state.loading = true;
  state.statusError = false;
  applyStatus();
  log(`launching ${state.selected}…`);
  try {
    const logs = await invoke("launch", { username: state.selected });
    state.loading = false;
    state.running = true;
    log(`launched (${logs})`);
    applyStatus();
  } catch (e) {
    state.loading = false;
    state.running = false;
    state.statusError = true;
    log("ERROR: " + String(e));
    applyStatus();
  }
});

consoleBtn.addEventListener("click", openConsole);
el("consoleClose").addEventListener("click", closeConsole);



newPlayerForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const name = newName.value.trim();
  if (!/^[a-zA-Z0-9_ -]{3,24}$/.test(name)) {
    newPlayerError.textContent = "3–24 letters, numbers, spaces, _ or -";
    return;
  }
  newPlayerError.textContent = "";
  try {
    const names = await invoke("create_player", { username: name });
    const created = (Array.isArray(names) ? names : []).find((n) => n.toLowerCase() === name.toLowerCase()) || name;
    if (pendingNewAvatar) {
      saveAvatar(created, pendingNewAvatar);
      log(`${created}: avatar → ${avatarLabel(pendingNewAvatar)}`);
    }
    const mode = segModeValue(el("newModeSeg"));
    profileModes[created.toLowerCase()] = mode === "unlockall" ? "Unlock all" : "Progression";
    try {
      await invoke("unlockall_set", { username: created, enabled: mode === "unlockall" });
    } catch (err) {
      log(`progression mode save failed: ${err}`);
    }
    state.servicesReady = true;
    applyPlayers(names);
    const match = state.players.find((n) => n.toLowerCase() === name.toLowerCase());
    closeNewPlayer();
    if (match) select(match);
    else { renderProfiles(); renderProfilePane(); applyStatus(); }
    log(`created profile ${created}`);
  } catch (err) {
    newPlayerError.textContent = String(err);
  }
});
el("cancelNewPlayer").addEventListener("click", closeNewPlayer);



// Window controls (custom titlebar).
el("minBtn").addEventListener("click", () => {
  if (!appWindow) return;
  Promise.resolve(appWindow.minimize()).catch((e) => log("minimize failed: " + String(e)));
});
el("closeBtn").addEventListener("click", () => {
  if (!appWindow) return;
  Promise.resolve(appWindow.close()).catch((e) => log("close failed: " + String(e)));
});

// Close dialogs when clicking the backdrop.
for (const dlg of [consoleDlg, newPlayerDlg, el("editProfileDlg"), el("deletePlayerDlg")]) {
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) dlg.close();
  });
}

function initSliding(container) {
  if (!container || container.querySelector(":scope > .slide-thumb")) return;
  const thumb = document.createElement("span");
  thumb.className = "slide-thumb";
  thumb.setAttribute("aria-hidden", "true");
  container.insertBefore(thumb, container.firstChild);
  let first = true;
  const sync = () => {
    const active = container.querySelector(".seg-btn.active, .tab.active");
    if (!active || !active.offsetWidth) {
      thumb.style.width = "0px";
      thumb.style.opacity = "0";
      return;
    }
    if (first) thumb.style.transition = "none";
    thumb.style.opacity = "1";
    thumb.style.width = `${active.offsetWidth}px`;
    thumb.style.height = `${active.offsetHeight}px`;
    thumb.style.transform = `translate(${active.offsetLeft}px, ${active.offsetTop}px)`;
    if (first) {
      first = false;
      requestAnimationFrame(() => { thumb.style.transition = ""; });
    }
  };
  container._syncSlide = sync;
  container.addEventListener("click", () => requestAnimationFrame(sync));
  new MutationObserver(sync).observe(container, { subtree: true, attributes: true, attributeFilter: ["class"] });
  if (window.ResizeObserver) new ResizeObserver(sync).observe(container);
  sync();
}
function refreshSlides() {
  document.querySelectorAll(".seg, .tabbar").forEach((c) => c._syncSlide && c._syncSlide());
}
document.querySelectorAll(".seg, .tabbar").forEach(initSliding);
window.addEventListener("resize", refreshSlides);
if (document.fonts && document.fonts.ready) document.fonts.ready.then(refreshSlides);

async function init() {
  await listen("log", (event) => log(event.payload));
  try {
    state.cfg = await invoke("config_get");
  } catch (e) {
    log("config error: " + String(e));
  }
  applySettingsUI();
  await refreshBuilds();
  renderLibrary();
  const sel = (state.cfg && SEASONS.find((x) => x.version === state.cfg.selected_build))
    || (state.cfg && SEASONS.find((x) => seasonIndexOfVersion(state.cfg.selected_build) === seasonGlobalIndex(x)))
    || SEASONS.find((x) => installedVersionFor(x))
    || SEASONS.find((x) => x.id === "X");
  if (sel) applySeasonToMain(sel);
  await loadPlayers();
  await pollStatus();
  setInterval(pollStatus, 3000);
}

init();
