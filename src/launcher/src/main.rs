#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::hash::{BuildHasher, Hasher};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use sha2::{Digest, Sha256};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_SUSPENDED: u32 = 0x0000_0004;
const FLTOKEN: &str = "3db3ba5dcbd2e16703f3978d";
const CALDERA: &str = "eyJhbGciOiJFUzI1NiIsInR5cCI6IkpXVCJ9.eyJhY2NvdW50X2lkIjoiYmU5ZGE1YzJmYmVhNDQwN2IyZjQwZWJhYWQ4NTlhZDQiLCJnZW5lcmF0ZWQiOjE2Mzg3MTcyNzgsImNhbGRlcmFHdWlkIjoiMzgxMGI4NjMtMmE2NS00NDU3LTliNTgtNGRhYjNiNDgyYTg2IiwiYWNQcm92aWRlciI6IkVhc3lBbnRpQ2hlYXQiLCJub3RlcyI6IiIsImZhbGxiYWNrIjpmYWxzZX0.VAWQB67RTxhiWOxx7DBjnzDnXyyEnX7OljJm-j2d88G_WgwQ9wrE6lwMEHZHjBd1ISJdUO1UVUqkfLdU5nofBQ";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    runtime_dir: String,
    game_dir: String,
    node_exe: String,
    users_dir: String,
    logs_dir: String,
    mongo_port: u16,
    backend_port: u16,
    matchmaker_port: u16,
    xmpp_port: u16,
    difficulty: String,
    bots_min: u32,
    bots_max: u32,
    bot_names: Vec<String>,
    edit_on_release: bool,
    reset_on_release: bool,
    turbo_build: bool,
    sprint_default: bool,
    auto_run: bool,
    auto_run_bind: String,
    fov: u32,
    vbucks_overload: bool,
    free_shop: bool,
    dlls_dir: String,
    builds_dir: String,
    selected_build: String,
    #[serde(default)]
    selected_playlist: String,
    build_paths: std::collections::HashMap<String, String>,
    cached_players: Vec<String>,
    auto_update: bool,
}

fn runtime_candidate_dirs() -> Vec<PathBuf> {
    let exe = exe_dir();
    let mut candidates = Vec::new();
    if !exe.as_os_str().is_empty() {
        candidates.push(exe.join("runtime"));
        let mut cur = exe.clone();
        for _ in 0..4 {
            if let Some(parent) = cur.parent() {
                cur = parent.to_path_buf();
                candidates.push(cur.join("runtime"));
            } else {
                break;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("runtime"));
        candidates.push(cwd.join("..").join("runtime"));
    }
    candidates
}

fn find_file_recursive(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    if depth == 0 || !dir.is_dir() { return None; }
    let direct = dir.join(name);
    if direct.is_file() { return Some(direct); }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let fname = e.file_name();
            let fname = fname.to_string_lossy();
            if fname.eq_ignore_ascii_case("node_modules") || fname == ".git" { continue; }
            if let Ok(ft) = e.file_type() {
                if ft.is_dir() {
                    if let Some(found) = find_file_recursive(&e.path(), name, depth - 1) {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

fn find_mongod_in_runtime(rt: &Path) -> Option<PathBuf> {
    let direct = [
        rt.join("Dependencies").join("MongoDB").join("mongod.exe"),
        rt.join("Dependencies").join("MongoDB").join("v9").join("mongod.exe"),
        rt.join("Dependencies").join("MongoDB").join("v8").join("mongod.exe"),
        rt.join("Dependencies").join("MongoDB").join("bin").join("mongod.exe"),
        rt.join("Dependencies").join("mongod.exe"),
        rt.join("mongod.exe"),
    ];
    for p in direct {
        if p.is_file() { return Some(p); }
    }
    let deps = rt.join("Dependencies");
    if let Some(p) = find_file_recursive(&deps, "mongod.exe", 8) { return Some(p); }
    find_file_recursive(rt, "mongod.exe", 8)
}

fn find_mongod(cfg: &Config) -> Option<PathBuf> {
    let rt = PathBuf::from(&cfg.runtime_dir);
    if let Some(p) = find_mongod_in_runtime(&rt) { return Some(p); }
    for c in runtime_candidate_dirs() {
        if c != rt {
            if let Some(p) = find_mongod_in_runtime(&c) { return Some(p); }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join("mongod.exe");
            if p.is_file() { return Some(p); }
        }
    }
    for base in [r"C:\Program Files\MongoDB\Server", r"C:\Program Files\MongoDB"] {
        let b = Path::new(base);
        if let Ok(rd) = fs::read_dir(b) {
            for e in rd.flatten() {
                let p = e.path().join("bin").join("mongod.exe");
                if p.is_file() { return Some(p); }
                if let Some(p) = find_file_recursive(&e.path(), "mongod.exe", 3) { return Some(p); }
            }
        }
    }
    None
}

fn default_runtime_dir() -> String {
    let exe = exe_dir();
    let candidates = runtime_candidate_dirs();
    for c in &candidates {
        if c.is_dir() && c.join("Server").is_dir() && find_mongod_in_runtime(c).is_some() {
            return c.display().to_string();
        }
    }
    for c in &candidates {
        if c.is_dir() && c.join("Server").is_dir() {
            return c.display().to_string();
        }
    }
    let fallback = if exe.as_os_str().is_empty() {
        PathBuf::from("runtime")
    } else {
        exe.parent().unwrap_or_else(|| Path::new(".")).join("runtime")
    };
    fallback.display().to_string()
}

fn default_users_dir(runtime_dir: &str) -> String {
    PathBuf::from(runtime_dir).join("Server").join("UserData").display().to_string()
}

fn default_logs_dir() -> String {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\James\AppData\Roaming".into());
    PathBuf::from(appdata).join("Athena").join("Logs").display().to_string()
}

fn default_builds_dir() -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\James".into());
    PathBuf::from(home).join("Games").display().to_string()
}

fn default_game_dir(builds_dir: &str) -> String {
    PathBuf::from(builds_dir).join("Fortnite-10.40").join("windows-10.40").join("10.40").display().to_string()
}

impl Default for Config {
    fn default() -> Self {
        let runtime_dir = default_runtime_dir();
        let builds_dir = default_builds_dir();
        Self {
            game_dir: default_game_dir(&builds_dir),
            node_exe: "node.exe".into(),
            users_dir: default_users_dir(&runtime_dir),
            logs_dir: default_logs_dir(),
            runtime_dir,
            mongo_port: 27028,
            backend_port: 3551,
            matchmaker_port: 6969,
            xmpp_port: 70,
            difficulty: "mixed".into(),
            bots_min: 99,
            bots_max: 99,
            bot_names: Vec::new(),
            edit_on_release: true,
            reset_on_release: false,
            turbo_build: false,
            sprint_default: false,
            auto_run: false,
            auto_run_bind: "Left Shift".into(),
            fov: 80,
            vbucks_overload: false,
            free_shop: false,
            dlls_dir: String::new(),
            builds_dir,
            selected_build: "10.40".into(),
            selected_playlist: String::new(),
            build_paths: std::collections::HashMap::new(),
            cached_players: Vec::new(),
            auto_update: true,
        }
    }
}

struct AppState {
    config: Mutex<Config>,
    children: Mutex<Vec<(String, Child)>>,
    _instance: Mutex<Option<TcpListener>>,
}

fn config_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\James\AppData\Roaming".into());
    PathBuf::from(appdata).join("Athena").join("config.json")
}

/// One launcher instance at a time: hold a localhost port for the life of the process.
fn acquire_instance() -> Option<TcpListener> {
    TcpListener::bind(("127.0.0.1", 49731)).ok()
}

fn load_config() -> Config {
    let mut cfg: Config = fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    // Migrate old hardcoded paths from another machine/user (e.g. a copied dev config).
    let p = Path::new(&cfg.runtime_dir);
    if cfg.runtime_dir.trim().is_empty() || !p.join("Server").is_dir() || find_mongod_in_runtime(p).is_none() {
        let preferred = default_runtime_dir();
        if find_mongod_in_runtime(Path::new(&preferred)).is_some() || cfg.runtime_dir.trim().is_empty() || !p.join("Server").is_dir() {
            cfg.runtime_dir = preferred;
        }
    }
    if cfg.users_dir.trim().is_empty() || !Path::new(&cfg.users_dir).is_dir() {
        cfg.users_dir = default_users_dir(&cfg.runtime_dir);
    }
    if cfg.logs_dir.trim().is_empty() || !Path::new(&cfg.logs_dir).is_dir() {
        cfg.logs_dir = default_logs_dir();
    }
    if cfg.builds_dir.trim().is_empty() || !Path::new(&cfg.builds_dir).is_dir() {
        cfg.builds_dir = default_builds_dir();
    }
    if cfg.game_dir.trim().is_empty() || !Path::new(&cfg.game_dir).is_dir() {
        cfg.game_dir = default_game_dir(&cfg.builds_dir);
    }
    cfg
}

fn save_config(cfg: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&path, serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn local_build_number() -> u32 {
    env!("ATHENA_BUILD_NUMBER").trim().parse().unwrap_or(0)
}

fn tag_build_number(tag: &str) -> Option<u32> {
    let tail: String = tag.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    if tail.is_empty() { return None; }
    let digits: String = tail.chars().rev().collect();
    digits.parse().ok()
}

fn updates_dir() -> PathBuf {
    config_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("updates")
}

fn staged_update_path(build: u32) -> PathBuf {
    updates_dir().join(format!("Athena-{build}.exe"))
}

fn staged_bundle_path(build: u32) -> PathBuf {
    updates_dir().join(format!("Athena-{build}.zip"))
}

fn github_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300))
        .user_agent("AthenaLauncher")
        .build()
        .map_err(|e| format!("update check: {e}"))
}

fn latest_prerelease(client: &reqwest::blocking::Client) -> Result<Option<(u32, Value)>, String> {
    let res = client
        .get("https://api.github.com/repos/psi00/athena/releases?per_page=20")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("update check: {e}"))?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("update check: GitHub returned HTTP {}", status.as_u16()));
    }
    let releases: Value = res.json().map_err(|e| format!("update check: {e}"))?;
    let arr = releases.as_array().ok_or("update check: unexpected response")?;
    let mut best: Option<(u32, Value)> = None;
    for rel in arr {
        if rel.get("draft").and_then(Value::as_bool).unwrap_or(false) { continue; }
        if !rel.get("prerelease").and_then(Value::as_bool).unwrap_or(false) { continue; }
        let tag = rel.get("tag_name").and_then(Value::as_str).unwrap_or("");
        let Some(build) = tag_build_number(tag) else { continue; };
        if best.as_ref().map(|(b, _)| build > *b).unwrap_or(true) {
            best = Some((build, rel.clone()));
        }
    }
    Ok(best)
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(hex_bytes(digest.as_ref()))
}

fn asset_header_ok(path: &Path, is_bundle: bool) -> bool {
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut head = [0u8; 4];
    let n = f.read(&mut head).unwrap_or(0);
    if is_bundle {
        n >= 4 && &head[..4] == b"PK\x03\x04"
    } else {
        n >= 2 && &head[..2] == b"MZ"
    }
}

fn download_release_asset(
    client: &reqwest::blocking::Client,
    url: &str,
    final_path: &Path,
    expected_size: u64,
    expected_hash: Option<&str>,
    is_bundle: bool,
) -> Result<PathBuf, String> {
    let dir = updates_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("update download: {e}"))?;
    if let Ok(meta) = fs::metadata(final_path) {
        let size_ok = meta.len() > 1_000_000 && (expected_size == 0 || meta.len() == expected_size);
        let hash_ok = match expected_hash {
            Some(expected) => file_sha256(final_path).map(|h| h.eq_ignore_ascii_case(expected)).unwrap_or(false),
            None => true,
        };
        if size_ok && hash_ok && asset_header_ok(final_path, is_bundle) {
            return Ok(final_path.to_path_buf());
        }
    }
    let file_name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "asset".into());
    let tmp = dir.join(format!("{file_name}.part"));
    let mut res = client.get(url).send().map_err(|e| format!("update download: {e}"))?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("update download: GitHub returned HTTP {}", status.as_u16()));
    }
    let mut file = std::fs::File::create(&tmp).map_err(|e| format!("update download: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = res.read(&mut buf).map_err(|e| format!("update download: {e}"))?;
        if n == 0 { break; }
        file.write_all(&buf[..n]).map_err(|e| format!("update download: {e}"))?;
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    drop(file);
    if total < 1_000_000 {
        let _ = fs::remove_file(&tmp);
        return Err("update download: file was too small".into());
    }
    if expected_size > 0 && total != expected_size {
        let _ = fs::remove_file(&tmp);
        return Err(format!("update download: expected {expected_size} bytes, got {total}"));
    }
    let digest = hasher.finalize();
    let hash = hex_bytes(digest.as_ref());
    if let Some(expected) = expected_hash {
        if !hash.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&tmp);
            return Err("update download: checksum mismatch".into());
        }
    }
    if !asset_header_ok(&tmp, is_bundle) {
        let _ = fs::remove_file(&tmp);
        return Err(if is_bundle {
            "update download: not a zip bundle".into()
        } else {
            "update download: not a Windows executable".into()
        });
    }
    fs::rename(&tmp, final_path).map_err(|e| format!("update download: {e}"))?;
    Ok(final_path.to_path_buf())
}

fn log_line(app: &AppHandle, msg: impl Into<String>) {
    let s = msg.into();
    eprintln!("[athena] {s}");
    if let Some(dir) = config_path().parent() {
        let logs = dir.join("Logs");
        let _ = fs::create_dir_all(&logs);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(logs.join("launcher.log")) {
            let _ = writeln!(f, "{s}");
        }
    }
    let _ = app.emit("log", s);
}

fn port_open(port: u16) -> bool {
    TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)).is_ok()
}

fn wait_port(port: u16, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if port_open(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

fn random_hex(len: usize) -> String {
    let mut out = String::new();
    while out.len() < len {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out.truncate(len);
    out
}

fn local_appdata() -> String {
    std::env::var("LOCALAPPDATA").unwrap_or_else(|_| r"C:\Users\James\AppData\Local".into())
}

fn project_tilted_dir() -> PathBuf {
    PathBuf::from(local_appdata()).join("ProjectTilted")
}

fn set_client_flag(name: &str, on: bool) {
    let dir = project_tilted_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(name);
    if on {
        let _ = fs::write(path, "");
    } else {
        let _ = fs::remove_file(path);
    }
}

fn set_client_text(name: &str, text: &str) {
    let dir = project_tilted_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(name), text);
}

fn auto_run_key_file(bind: &str) -> &'static str {
    match bind {
        "Right Shift" => "key:161",
        "Caps Lock" => "key:20",
        "Mouse4" => "mouse:x1",
        "Mouse5" => "mouse:x2",
        _ => "key:160", // Left Shift
    }
}

/// Write the live flag/text files read by SyndicateClient.dll and SyndicatePadAssist.dll.
/// Called whenever config changes (settings apply live) and before every launch.
fn apply_client_mods(cfg: &Config, build_version: Option<&str>) {
    set_client_flag("edit-release-on.txt", cfg.edit_on_release);
    set_client_flag("reset-release-on.txt", cfg.reset_on_release);
    set_client_flag("turbo-build-on.txt", cfg.turbo_build);
    set_client_flag("sprint-default-on.txt", cfg.sprint_default);
    set_client_flag("autorun-on.txt", cfg.auto_run);
    set_client_text("autorun-key.txt", auto_run_key_file(&cfg.auto_run_bind));
    set_client_text("sprint-key.txt", "key:160");
    let version = build_version
        .map(|v| v.to_string())
        .unwrap_or_else(|| selected_version(cfg));
    let season = main_season_for_version(&version).parse::<u32>().unwrap_or(0);
    // Seasons 5+ have Fortnite's own sprint-by-default setting; the client-side helper stays off there.
    set_client_flag("sprint-native-season.txt", season >= 5);
    if cfg.fov >= 60 && cfg.fov <= 130 {
        set_client_text("fov.txt", &cfg.fov.to_string());
    } else {
        let _ = fs::remove_file(project_tilted_dir().join("fov.txt"));
    }
}

fn spawn_child(state: &AppState, app: &AppHandle, name: &str, cmd: &mut Command, suspended: bool) -> Result<u32, String> {
    // Keep child output: node crash reasons and the injected DLLs' console lines land here.
    let logs_dir = PathBuf::from(&state.config.lock().unwrap().logs_dir);
    let _ = fs::create_dir_all(&logs_dir);
    let out_path = logs_dir.join(format!("{name}-stdout.log"));
    let (out, err) = match fs::File::create(&out_path) {
        Ok(a) => match a.try_clone() {
            Ok(b) => (Stdio::from(a), Stdio::from(b)),
            Err(_) => (Stdio::from(a), Stdio::null()),
        },
        Err(_) => (Stdio::null(), Stdio::null()),
    };
    cmd.creation_flags(CREATE_NO_WINDOW | if suspended { CREATE_SUSPENDED } else { 0 })
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("all_proxy")
        .stdout(out)
        .stderr(err)
        .stdin(Stdio::null());
    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to start {name}: {e}"))?;
    let pid = child.id();
    log_line(app, format!("started {name} (pid {pid})"));
    state.children.lock().unwrap().push((name.to_string(), child));
    Ok(pid)
}

mod inject {
    use std::ffi::c_void;
    use std::path::Path;
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;

    const PROCESS_CREATE_THREAD: u32 = 0x0002;
    const PROCESS_VM_OPERATION: u32 = 0x0008;
    const PROCESS_VM_READ: u32 = 0x0010;
    const PROCESS_VM_WRITE: u32 = 0x0020;
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const MEM_COMMIT_RESERVE: u32 = 0x3000;
    const MEM_RELEASE: u32 = 0x8000;
    const PAGE_READWRITE: u32 = 0x04;
    const WAIT_TIMEOUT: u32 = 258;
    const TH32CS_SNAPMODULE: u32 = 0x18;
    const TH32CS_SNAPTHREAD: u32 = 0x04;
    const THREAD_SUSPEND_RESUME: u32 = 0x0002;
    const NULL: Handle = std::ptr::null_mut();
    const INVALID_HANDLE: Handle = usize::MAX as Handle;

    #[repr(C)]
    struct ThreadEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_thread_id: u32,
        th32_owner_process_id: u32,
        tp_base_pri: i32,
        tp_delta_pri: i32,
        dw_flags: u32,
        th32_owner_module_id: u32,
        sz_exe_path: [u16; 260],
    }

    #[repr(C)]
    struct ModuleEntry32W {
        dw_size: u32,
        th32_module_id: u32,
        th32_process_id: u32,
        glblcnt_usage: u32,
        proccnt_usage: u32,
        mod_base_addr: *mut u8,
        mod_base_size: u32,
        h_module: *mut c_void,
        sz_module: [u16; 256],
        sz_exe_path: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn VirtualAllocEx(h: Handle, addr: *mut c_void, size: usize, alloc: u32, protect: u32) -> *mut c_void;
        fn VirtualFreeEx(h: Handle, addr: *mut c_void, size: usize, free: u32) -> i32;
        fn WriteProcessMemory(h: Handle, base: *mut c_void, buf: *const c_void, size: usize, written: *mut usize) -> i32;
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn GetProcAddress(h: Handle, name: *const u8) -> *mut c_void;
        fn GetModuleHandleExW(flags: u32, name: *const u16, out: *mut Handle) -> i32;
        fn GetModuleFileNameW(h: Handle, buf: *mut u16, size: u32) -> u32;
        fn CreateRemoteThread(h: Handle, attrs: *mut c_void, stack: usize, start: *mut c_void, param: *mut c_void, flags: u32, tid: *mut u32) -> Handle;
        fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
        fn GetExitCodeThread(h: Handle, code: *mut u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
        fn GetLastError() -> u32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Module32FirstW(snap: Handle, entry: *mut ModuleEntry32W) -> i32;
        fn Module32NextW(snap: Handle, entry: *mut ModuleEntry32W) -> i32;
        fn EnumWindows(cb: extern "system" fn(Handle, usize) -> i32, lparam: usize) -> i32;
        fn ShowWindow(h: Handle, cmd: i32) -> i32;
        fn SetWindowPos(h: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn GetClassNameW(h: Handle, buf: *mut u16, n: i32) -> i32;
        fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
        fn OpenThread(access: u32, inherit: i32, tid: u32) -> Handle;
        fn ResumeThread(h: Handle) -> u32;
        fn OpenEventW(desired_access: u32, inherit: i32, name: *const u16) -> Handle;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_buf(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    fn modules(pid: u32) -> Vec<(String, String, u64)> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
            if snap.is_null() || snap == INVALID_HANDLE {
                return out;
            }
            let mut me: ModuleEntry32W = std::mem::zeroed();
            me.dw_size = std::mem::size_of::<ModuleEntry32W>() as u32;
            let mut ok = Module32FirstW(snap, &mut me) != 0;
            while ok {
                out.push((
                    wide_buf(&me.sz_module),
                    wide_buf(&me.sz_exe_path),
                    me.mod_base_addr as u64,
                ));
                ok = Module32NextW(snap, &mut me) != 0;
            }
            CloseHandle(snap);
        }
        out
    }

    // Thread32FirstW/NextW are missing from the kernel32 import lib MSVC
    // links against, so resolve them from the target-side kernel32 at runtime
    // (local kernel32 shares the export set).
    type Thread32Fn = unsafe extern "system" fn(Handle, *mut ThreadEntry32W) -> i32;
    fn thread32_fns() -> Option<(Thread32Fn, Thread32Fn)> {
        static CACHE: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
        let (f, n) = (*CACHE.get_or_init(|| unsafe {
            let k32 = GetModuleHandleW(wide("kernel32.dll").as_ptr());
            if k32.is_null() {
                return None;
            }
            let first = GetProcAddress(k32, b"Thread32FirstW\0".as_ptr());
            let next = GetProcAddress(k32, b"Thread32NextW\0".as_ptr());
            if first.is_null() || next.is_null() {
                return None;
            }
            Some((first as usize, next as usize))
        }))?;
        Some(unsafe { (std::mem::transmute(f), std::mem::transmute(n)) })
    }

    /// TID of the process's initial thread. Valid while the process is still
    /// suspended from creation, when it is the only thread that exists.
    pub fn initial_thread(pid: u32) -> Option<u32> {
        let (first_fn, next_fn) = thread32_fns()?;
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, pid);
            if snap.is_null() || snap == INVALID_HANDLE {
                return None;
            }
            let mut te: ThreadEntry32W = std::mem::zeroed();
            te.dw_size = std::mem::size_of::<ThreadEntry32W>() as u32;
            let mut found: Option<u32> = None;
            let mut ok = first_fn(snap, &mut te) != 0;
            while ok {
                if te.th32_owner_process_id == pid {
                    found = Some(match found {
                        Some(f) => f.min(te.th32_thread_id),
                        None => te.th32_thread_id,
                    });
                }
                ok = next_fn(snap, &mut te) != 0;
            }
            CloseHandle(snap);
            found
        }
    }

    pub fn resume_thread(tid: u32) -> bool {
        unsafe {
            let h = OpenThread(THREAD_SUSPEND_RESUME, 0, tid);
            if h.is_null() {
                return false;
            }
            let prev = ResumeThread(h);
            CloseHandle(h);
            prev != u32::MAX
        }
    }

    /// Wait for cobalt to signal that its curl hook is installed.
    pub fn wait_ready(pid: u32, timeout: Duration) -> bool {
        let name = wide(&format!("AthenaCobaltReady{pid}"));
        let start = Instant::now();
        loop {
            unsafe {
                let h = OpenEventW(SYNCHRONIZE, 0, name.as_ptr());
                if !h.is_null() {
                    let remaining = timeout.checked_sub(start.elapsed()).unwrap_or(Duration::ZERO);
                    let r = WaitForSingleObject(h, remaining.as_millis() as u32);
                    CloseHandle(h);
                    return r == 0;
                }
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Poll for cobalt's ready file (written once its curl hook is live).
    pub fn wait_ready_file(pid: u32, timeout: Duration) -> bool {
        let path = std::env::temp_dir().join(format!("athena-cobalt-ready-{pid}.txt"));
        let start = Instant::now();
        loop {
            if path.exists() {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Resume every thread of a process created suspended (NtResumeProcess).
    pub fn resume_process(pid: u32) -> bool {
        type NtResumeProcessFn = unsafe extern "system" fn(Handle) -> i32;
        unsafe {
            let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
            if ntdll.is_null() {
                return false;
            }
            let addr = GetProcAddress(ntdll, b"NtResumeProcess\0".as_ptr());
            if addr.is_null() {
                return false;
            }
            let f: NtResumeProcessFn = std::mem::transmute(addr);
            // PROCESS_SUSPEND_RESUME (0x800) | SYNCHRONIZE
            let h = OpenProcess(0x800 | SYNCHRONIZE, 0, pid);
            if h.is_null() {
                return false;
            }
            let status = f(h);
            CloseHandle(h);
            status == 0
        }
    }

    /// Hide every top-level window owned by `pid`. The headless host is a full
    /// FortniteClient process: it renders a permanent splash window that looks
    /// exactly like a dud client stuck at "Checking for updates". Nobody is
    /// meant to see or click it.
    pub fn hide_pid_windows(pid: u32) {
        extern "system" fn cb(hwnd: Handle, lparam: usize) -> i32 {
            unsafe {
                let mut wpid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut wpid);
                if wpid as usize == lparam {
                    ShowWindow(hwnd, 0); // SW_HIDE
                    // Offscreen too: if the engine re-shows it, it stays out of sight.
                    // SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
                    SetWindowPos(hwnd, std::ptr::null_mut(), -32000, -32000, 0, 0, 0x15);
                }
            }
            1
        }
        unsafe {
            EnumWindows(cb, pid as usize);
        }
    }

    /// Hide cobalt's console window (console.dll AllocConsole makes a visible
    /// desktop window in the suspended-spawn flow). Matches by window class so
    /// the game window itself is untouched.
    pub fn hide_pid_console(pid: u32) {
        extern "system" fn cb(hwnd: Handle, lparam: usize) -> i32 {
            unsafe {
                let mut wpid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut wpid);
                if wpid as usize != lparam {
                    return 1;
                }
                let mut buf = [0u16; 64];
                let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if n > 0 && wide_buf(&buf[..n as usize]) == "ConsoleWindowClass" {
                    ShowWindow(hwnd, 0);
                    SetWindowPos(hwnd, std::ptr::null_mut(), -32000, -32000, 0, 0, 0x15);
                }
            }
            1
        }
        unsafe {
            EnumWindows(cb, pid as usize);
        }
    }

    /// Poll-hide a pid's windows: 10ms for the first 2s (spawned hosts are
    /// resumed under this poll, so their window never gets a visible frame),
    /// then 100ms, then 500ms for ~2 minutes (engine re-shows on world load).
    pub fn hide_windows_thread(pid: u32, console_only: bool) {
        std::thread::spawn(move || {
            for i in 0..520 {
                if console_only {
                    hide_pid_console(pid);
                } else {
                    hide_pid_windows(pid);
                }
                if !process_alive(pid) {
                    break;
                }
                let delay = if i < 200 {
                    10
                } else if i < 280 {
                    100
                } else {
                    500
                };
                std::thread::sleep(Duration::from_millis(delay));
            }
        });
    }

    pub fn process_alive(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let r = WaitForSingleObject(h, 0);
            CloseHandle(h);
            r == WAIT_TIMEOUT
        }
    }

    /// Inject a DLL with CreateRemoteThread(LoadLibraryW), resolving the remote LoadLibraryW
    /// from the target's own kernel32 base so ASLR does not break the call.
    pub fn inject(
        pid: u32,
        dll: &Path,
        timeout: Duration,
        progress: &dyn Fn(String),
    ) -> Result<(), String> {
        let dll_path = resolve(dll)?;
        let (_, local_name, offset) = unsafe { local_loadlib()? };

        // Wait for the game's Windows loader to be initialised.
        let start = Instant::now();
        let remote_base = loop {
            if !process_alive(pid) {
                return Err("game exited before injection".into());
            }
            if let Some((_, _, base)) = modules(pid)
                .into_iter()
                .find(|(name, _, _)| name.eq_ignore_ascii_case(&local_name))
            {
                break base;
            }
            if start.elapsed() > Duration::from_secs(10) {
                return Err(format!("game never initialized its loader ({local_name})"));
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        let remote_load = remote_base.wrapping_add(offset) as *mut c_void;
        inject_at(pid, dll, &dll_path, remote_load, timeout, progress)
    }

    /// Inject into a process created suspended. Its loader list is empty
    /// (kernel32 joins it only when the initial thread runs), so the snapshot
    /// wait in `inject` can never succeed. System DLLs share one ASLR base per
    /// boot, so our own LoadLibraryW address is valid in the target.
    pub fn inject_suspended(
        pid: u32,
        dll: &Path,
        timeout: Duration,
        progress: &dyn Fn(String),
    ) -> Result<(), String> {
        let dll_path = resolve(dll)?;
        let (loadlib, _, _) = unsafe { local_loadlib()? };
        inject_at(pid, dll, &dll_path, loadlib, timeout, progress)
    }

    fn resolve(dll: &Path) -> Result<String, String> {
        std::fs::canonicalize(dll)
            .map_err(|e| format!("cannot resolve {}: {e}", dll.display()))
            .map(|p| p.to_string_lossy().into_owned())
    }

    unsafe fn local_loadlib() -> Result<(*mut c_void, String, u64), String> {
        let loadlib = {
            let k32 = GetModuleHandleW(wide("kernel32.dll").as_ptr());
            if k32.is_null() {
                return Err("GetModuleHandleW(kernel32) failed".into());
            }
            GetProcAddress(k32, b"LoadLibraryW\0".as_ptr())
        };
        if loadlib.is_null() {
            return Err("GetProcAddress(LoadLibraryW) failed".into());
        }
        // Module that exports LoadLibraryW, its base, and its file name.
        let mut local_mod: Handle = NULL;
        if GetModuleHandleExW(0x6, loadlib as *const u16, &mut local_mod) == 0 || local_mod.is_null() {
            return Err(format!("GetModuleHandleEx failed ({})", GetLastError()));
        }
        let mut fbuf = [0u16; 1024];
        let n = GetModuleFileNameW(local_mod, fbuf.as_mut_ptr(), fbuf.len() as u32);
        let local_path = wide_buf(&fbuf[..n as usize]);
        let local_name = Path::new(&local_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let offset = (loadlib as u64).wrapping_sub(local_mod as u64);
        Ok((loadlib, local_name, offset))
    }

    fn inject_at(
        pid: u32,
        dll: &Path,
        dll_path: &str,
        remote_load: *mut c_void,
        timeout: Duration,
        progress: &dyn Fn(String),
    ) -> Result<(), String> {
        unsafe {

            let access = PROCESS_CREATE_THREAD
                | PROCESS_QUERY_INFORMATION
                | PROCESS_VM_OPERATION
                | PROCESS_VM_WRITE
                | PROCESS_VM_READ
                | SYNCHRONIZE;
            let h = OpenProcess(access, 0, pid);
            if h.is_null() {
                return Err(format!("OpenProcess failed ({})", GetLastError()));
            }

            let result = (|| -> Result<(), String> {
                let bytes: Vec<u16> = dll_path.encode_utf16().chain(std::iter::once(0)).collect();
                let byte_len = bytes.len() * 2;
                let mem = VirtualAllocEx(h, NULL, byte_len, MEM_COMMIT_RESERVE, PAGE_READWRITE);
                if mem.is_null() {
                    return Err(format!("VirtualAllocEx failed ({})", GetLastError()));
                }
                let mut written = 0usize;
                if WriteProcessMemory(h, mem, bytes.as_ptr() as *const c_void, byte_len, &mut written) == 0
                    || written != byte_len
                {
                    let e = GetLastError();
                    VirtualFreeEx(h, mem, 0, MEM_RELEASE);
                    return Err(format!("WriteProcessMemory failed ({e})"));
                }
                let mut tid = 0u32;
                let thread = CreateRemoteThread(h, NULL, 0, remote_load, mem, 0, &mut tid);
                if thread.is_null() {
                    let e = GetLastError();
                    VirtualFreeEx(h, mem, 0, MEM_RELEASE);
                    return Err(format!("CreateRemoteThread failed ({e})"));
                }
                let mut out = Ok(());
                let started = Instant::now();
                let mut reported = u64::MAX;
                loop {
                    let r = WaitForSingleObject(thread, 0);
                    if r == 0 {
                        let mut code = 0u32;
                        if GetExitCodeThread(thread, &mut code) == 0 {
                            out = Err(format!("GetExitCodeThread failed ({})", GetLastError()));
                        } else {
                            // LoadLibraryW returns the HMODULE; 0 means the load failed.
                            if code == 0 {
                                out = Err(format!("LoadLibraryW returned 0 (loader=0x{code:08X})"));
                            }
                            let name = dll
                                .file_name()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            progress(format!(
                                "Loaded {} ({:.1}s, loader=0x{code:08X})",
                                name,
                                started.elapsed().as_secs_f64()
                            ));
                        }
                        break;
                    } else if r != WAIT_TIMEOUT {
                        out = Err(format!("WaitForSingleObject failed ({r})"));
                        break;
                    }
                    if !process_alive(pid) {
                        out = Err("game exited while loading DLL".into());
                        break;
                    }
                    if started.elapsed() > timeout {
                        out = Err(format!("timed out loading {}", dll.display()));
                        break;
                    }
                    let secs = started.elapsed().as_secs();
                    if secs / 5 != reported {
                        reported = secs / 5;
                        let name = dll
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        progress(format!("Loading {name}... {secs}s"));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                CloseHandle(thread);
                VirtualFreeEx(h, mem, 0, MEM_RELEASE);
                out
            })();
            CloseHandle(h);
            result
        }
    }
}

fn main_season_for_version(version: &str) -> String {
    // Backend env MAIN_SEASON: the legacy season bucket for paths that cannot
    // detect the client version (profile Season<N> doc, arena fallback).
    // Derived from the selected build version; 1.7.x is pre-season (0).
    let mut it = version.split('.');
    let major: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(4);
    if major == 1 {
        let minor: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(8);
        if minor < 8 {
            return "0".into();
        }
    }
    major.to_string()
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    // Download button: send the user to the build's download page in their
    // default browser. Only rebootfn build links are allowed.
    if !url.starts_with("https://builds.rebootfn.org/") {
        return Err("refusing to open non-builds URL".into());
    }
    std::process::Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
        .arg(&url)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn backend_env(cmd: &mut Command, cfg: &Config) {
    cmd.env("PORT", cfg.backend_port.to_string())
        .env("XMPP_PORT", cfg.xmpp_port.to_string())
        .env("MONGO_URI", format!("mongodb://127.0.0.1:{}/project_tilted", cfg.mongo_port))
        .env("MATCHMAKER_IP", format!("127.0.0.1:{}", cfg.matchmaker_port))
        .env("GAMESERVER_IP", "127.0.0.1:7777")
        .env("MAIN_SEASON", main_season_for_version(&cfg.selected_build))
        .env("EVENT_TYPE", "Arena")
        .env("BACKEND_NAME", "Syndicate")
        .env("TILTED_MATCHMAKER_PORT", cfg.matchmaker_port.to_string())
        .env("BOT_TOKEN", "")
        .env("DISCORD_TOKEN", "")
        .env("NO_PROXY", "localhost,127.0.0.1,::1")
        .env("no_proxy", "localhost,127.0.0.1,::1")
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("all_proxy");
}

fn ensure_mongo(app: &AppHandle, state: &AppState, cfg: &Config) -> Result<(), String> {
    if port_open(cfg.mongo_port) {
        log_line(app, format!("mongodb already listening on {}", cfg.mongo_port));
        return Ok(());
    }
    let db_dir = PathBuf::from(&cfg.runtime_dir)
        .join("Server")
        .join("Database");
    fs::create_dir_all(&db_dir).map_err(|e| format!("cannot create {}: {e}", db_dir.display()))?;
    let mongod = match find_mongod(cfg) {
        Some(p) => p,
        None => {
            let expected = PathBuf::from(&cfg.runtime_dir)
                .join("Dependencies")
                .join("MongoDB")
                .join("mongod.exe");
            return Err(format!("mongod.exe not found in runtime ({}) - put the runtime folder next to Athena.exe or set runtime_dir in Settings > Advanced", expected.display()));
        }
    };
    let log = db_dir.join("mongodb.log");
    let mut cmd = Command::new(&mongod);
    if let Some(mongod_dir) = mongod.parent() {
        if let Ok(path) = std::env::var("PATH") {
            cmd.env("PATH", format!("{};{}", mongod_dir.display(), path));
        }
    }
    cmd.arg("--dbpath").arg(&db_dir)
        .arg("--bind_ip").arg("127.0.0.1")
        .arg("--port").arg(cfg.mongo_port.to_string())
        .arg("--logpath").arg(&log)
        .arg("--logappend");
    spawn_child(state, app, "mongod", &mut cmd, false)?;
    if !wait_port(cfg.mongo_port, Duration::from_secs(25)) {
        return Err("mongodb did not start listening in time (see mongodb.log)".into());
    }
    log_line(app, format!("mongodb ready on {}", cfg.mongo_port));
    Ok(())
}

fn resolve_node_exe(cfg: &Config) -> PathBuf {
    let configured = cfg.node_exe.trim();
    let rt = PathBuf::from(&cfg.runtime_dir);
    let bundled = [
        rt.join("Dependencies").join("Node").join("node.exe"),
        exe_dir().join("node.exe"),
        rt.join("node.exe"),
    ];
    if !configured.is_empty() && !configured.eq_ignore_ascii_case("node.exe") {
        let p = PathBuf::from(configured);
        if p.is_file() { return p; }
    }
    if let Some(p) = bundled.iter().find(|p| p.is_file()) {
        return p.clone();
    }
    if configured.is_empty() {
        PathBuf::from("node.exe")
    } else {
        PathBuf::from(configured)
    }
}

fn find_entry_root(root: &Path, rel: &str) -> PathBuf {
    if root.join(rel).is_file() { return root.to_path_buf(); }
    fn walk(dir: &Path, rel: &str, depth: u32) -> Option<PathBuf> {
        if depth == 0 || !dir.is_dir() { return None; }
        if dir.join(rel).is_file() { return Some(dir.to_path_buf()); }
        let rd = fs::read_dir(dir).ok()?;
        for e in rd.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.eq_ignore_ascii_case("node_modules") || name == ".git" { continue; }
            if e.file_type().ok().map(|t| t.is_dir()).unwrap_or(false) {
                if let Some(found) = walk(&e.path(), rel, depth - 1) { return Some(found); }
            }
        }
        None
    }
    walk(root, rel, 6).unwrap_or_else(|| root.to_path_buf())
}

fn ensure_backend(app: &AppHandle, state: &AppState, cfg: &Config) -> Result<(), String> {
    if port_open(cfg.backend_port) {
        log_line(app, format!("backend already listening on {}", cfg.backend_port));
        return Ok(());
    }
    let rt = PathBuf::from(&cfg.runtime_dir);
    let root = find_entry_root(&rt, "src/index.js");
    let node = resolve_node_exe(cfg);
    let mut cmd = Command::new(&node);
    cmd.arg(root.join("src").join("index.js")).current_dir(&root);
    cmd.env("XMPP_PORT", cfg.xmpp_port.to_string());
    backend_env(&mut cmd, cfg);
    spawn_child(state, app, "backend", &mut cmd, false)?;
    if !wait_port(cfg.backend_port, Duration::from_secs(90)) {
        return Err(format!("backend did not answer on {} in 90s", cfg.backend_port));
    }
    log_line(app, format!("backend ready on {}", cfg.backend_port));
    Ok(())
}

fn ensure_matchmaker(app: &AppHandle, state: &AppState, cfg: &Config) -> Result<(), String> {
    if port_open(cfg.matchmaker_port) {
        return Ok(());
    }
    let rt = PathBuf::from(&cfg.runtime_dir);
    let root = find_entry_root(&rt, "Matchmaker/index.js");
    let node = resolve_node_exe(cfg);
    let mut cmd = Command::new(&node);
    cmd.arg(root.join("Matchmaker").join("index.js")).current_dir(&root);
    backend_env(&mut cmd, cfg);
    spawn_child(state, app, "matchmaker", &mut cmd, false)?;
    wait_port(cfg.matchmaker_port, Duration::from_secs(30));
    log_line(app, format!("matchmaker ready on {}", cfg.matchmaker_port));
    Ok(())
}

fn ensure_services(app: &AppHandle, state: &AppState, cfg: &Config) -> Result<(), String> {
    ensure_mongo(app, state, cfg)?;
    ensure_backend(app, state, cfg)?;
    ensure_matchmaker(app, state, cfg)?;
    Ok(())
}

fn api(cfg: &Config, path: &str, bearer: Option<&str>, body: Option<Value>) -> Result<Value, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("http://127.0.0.1:{}{}", cfg.backend_port, path);
    let mut req = client.post(&url).json(&body.unwrap_or_else(|| json!({})));
    if let Some(token) = bearer {
        req = req.bearer_auth(token);
    }
    let res = req.send().map_err(|e| format!("backend request {path} failed: {e}"))?;
    let status = res.status();
    let text = res.text().map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = parsed
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("request failed");
        return Err(format!("{path}: {msg} (HTTP {})", status.as_u16()));
    }
    Ok(parsed)
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
}

fn strip_verbatim_prefix(s: &str) -> String {
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.to_string()
    }
}

fn clean_path(p: PathBuf) -> PathBuf {
    PathBuf::from(strip_verbatim_prefix(&p.to_string_lossy()))
}

fn dlls_dir_rank(dir: &Path) -> Option<usize> {
    if !dir.is_dir() { return None; }
    for req in ["Erbium.dll", "cobalt.dll", "SyndicateClient.dll", "SyndicatePadAssist.dll"] {
        if !dir.join(req).is_file() { return None; }
    }
    let mut score = 0;
    for opt in ["SyndicateConsoleRecovery.dll", "SyndicateMenu.dll", "Syndicate1040.dll", "SyndicateStudio.dll"] {
        if dir.join(opt).is_file() { score += 1; }
    }
    Some(score)
}

fn find_dlls_dir_recursive(root: &Path, depth: u32) -> Option<(PathBuf, usize)> {
    if depth == 0 || !root.is_dir() { return None; }
    let mut best = dlls_dir_rank(root).map(|s| (root.to_path_buf(), s));
    let Ok(rd) = fs::read_dir(root) else { return best; };
    for e in rd.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.eq_ignore_ascii_case("node_modules") || name.eq_ignore_ascii_case("target") || name == ".git" { continue; }
        if e.file_type().ok().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some((p, s)) = find_dlls_dir_recursive(&e.path(), depth - 1) {
                if best.as_ref().map(|(_, bs)| s > *bs).unwrap_or(true) { best = Some((p, s)); }
            }
        }
    }
    best
}

fn resolve_dlls_dir(cfg: &Config) -> Option<PathBuf> {
    let exe = exe_dir();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !cfg.dlls_dir.trim().is_empty() {
        candidates.push(PathBuf::from(&cfg.dlls_dir));
    }
    candidates.push(exe.join("dlls"));
    candidates.push(exe.join("../dev/dlls"));
    candidates.push(exe.join("../../dev/dlls"));
    candidates.push(exe.join("../../../dev/dlls"));
    candidates.push(exe.join("../../../../dev/dlls"));
    let runtime = PathBuf::from(&cfg.runtime_dir);
    candidates.push(runtime.join("dlls"));
    candidates.push(runtime.join("dev").join("dlls"));
    // Prefer a directory that actually holds all required DLLs.
    let mut best: Option<(PathBuf, usize)> = None;
    for c in &candidates {
        if let Some(score) = dlls_dir_rank(c) {
            if best.as_ref().map(|(_, bs)| score > *bs).unwrap_or(true) {
                best = Some((c.clone(), score));
            }
        }
    }
    // Otherwise search recursively inside runtime and next to the exe.
    if best.is_none() {
        if let Some(found) = find_dlls_dir_recursive(&runtime, 5) { best = Some(found); }
    }
    if best.is_none() && !exe.as_os_str().is_empty() {
        let mut cur = exe.clone();
        for _ in 0..4 {
            if cur.join("runtime").is_dir() {
                if let Some(found) = find_dlls_dir_recursive(&cur.join("runtime"), 5) { best = Some(found); break; }
            }
            if let Some(parent) = cur.parent() { cur = parent.to_path_buf(); } else { break; }
        }
    }
    if let Some((p, _)) = best {
        return Some(fs::canonicalize(&p).unwrap_or(p));
    }
    // Preserve the old fallback so the launch error names the missing module.
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| fs::canonicalize(&p).unwrap_or(p))
}

fn read_log_text(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    let len = meta.len();
    const HEAD: u64 = 512 * 1024;
    const TAIL: u64 = 4 * 1024 * 1024;
    if len <= HEAD + TAIL {
        return fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
    }
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return String::new();
    };
    let mut head = vec![0u8; HEAD as usize];
    let n = f.read(&mut head).unwrap_or(0);
    let mut tail = vec![0u8; TAIL as usize];
    let _ = f.seek(SeekFrom::Start(len - TAIL));
    let m = f.read(&mut tail).unwrap_or(0);
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&head[..n]),
        String::from_utf8_lossy(&tail[..m])
    )
}

/// Locate the log file a game process is writing. Fortnite often ignores -abslog and writes to
/// %LOCALAPPDATA%\FortniteGame\Saved\Logs\FortniteGame*.log instead, so scan that directory too.
/// `marker` is a string only this process's log contains (its command line).
fn find_log(requested: &Path, started_unix: u64, marker: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("FortniteGame").join("Saved").join("Logs");
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("FortniteGame") && name.ends_with(".log") && !name.contains("-backup-") {
                    candidates.push(e.path());
                }
            }
        }
    }
    candidates.push(requested.to_path_buf());
    for c in candidates {
        let Ok(meta) = fs::metadata(&c) else { continue };
        if meta.len() == 0 {
            continue;
        }
        let Ok(mtime) = meta.modified() else { continue };
        let m = mtime.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        if m + 2 < started_unix {
            continue;
        }
        let text = read_log_text(&c);
        if text.contains(marker) {
            return Some(c);
        }
    }
    None
}

/// Frame number from a log line like `[2026.12.23-11.39.48:304][  0]LogWorld: ...`.
fn frame_of(line: &str) -> Option<u32> {
    let a = line.find("][")?;
    let rest = &line[a + 2..];
    let b = rest.find(']')?;
    rest[..b].trim().parse().ok()
}

fn version_of_path(p: &str) -> Option<String> {
    for comp in std::path::Path::new(p).components() {
        if let Some(s) = comp.as_os_str().to_str() {
            if let Some(v) = s.strip_prefix("Fortnite-") {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn selected_version(cfg: &Config) -> String {
    if !cfg.selected_build.is_empty() {
        return cfg.selected_build.clone();
    }
    version_of_path(&cfg.game_dir).unwrap_or_else(|| "10.40".into())
}

fn find_build_root(dir: &std::path::Path, depth: u32) -> Option<PathBuf> {
    if dir.join("FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe").is_file() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    for e in fs::read_dir(dir).ok()?.flatten() {
        if e.path().is_dir() {
            if let Some(r) = find_build_root(&e.path(), depth - 1) {
                return Some(r);
            }
        }
    }
    None
}

fn resolve_build_root(cfg: &Config, version: &str) -> Option<PathBuf> {
    if let Some(p) = cfg.build_paths.get(version) {
        let pb = PathBuf::from(p);
        if pb.join("FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe").is_file() {
            return Some(pb);
        }
    }
    if version_of_path(&cfg.game_dir).as_deref() == Some(version) {
        return Some(PathBuf::from(&cfg.game_dir));
    }
    find_build_root(&PathBuf::from(&cfg.builds_dir).join(format!("Fortnite-{version}")), 6)
}

fn game_bin(cfg: &Config, name: &str) -> PathBuf {
    PathBuf::from(&cfg.game_dir)
        .join("FortniteGame")
        .join("Binaries")
        .join("Win64")
        .join(name)
}


struct HostPlan {
    cfg: Config,
    dlls: PathBuf,
    server_dir: PathBuf,
    ready_file: PathBuf,
    log_dir: PathBuf,
    skill: String,
    bot_count: u32,
    tick_rate: String,
    port: u16,
    mode: String,
    build: String,
}

#[derive(Clone)]
struct PlaylistRequest {
    mode: String,
    build: String,
    id: String,
    expires: u64,
    prewarm: bool,
}

const HOST_START_CANCELLED: &str = "playlist changed while host was starting";

/// A newer playlist request arrived while a host was booting: kill it early instead of letting
/// the old prewarm finish before starting the playlist the player actually selected.
fn changed_playlist(server_dir: &std::path::Path, mode: &str, build: &str) -> Option<(String, String)> {
    let req = playlist_request(server_dir)?;
    let req_build = if req.build.is_empty() { build.to_string() } else { req.build.clone() };
    if req.mode != mode || req_build != build {
        Some((req.mode, req_build))
    } else {
        None
    }
}

fn playlist_request(server_dir: &std::path::Path) -> Option<PlaylistRequest> {
    let text = fs::read_to_string(server_dir.join("playlist-request.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    let expires = v.get("Expires").and_then(|v| v.as_u64()).unwrap_or(0);
    if expires <= now {
        return None;
    }
    Some(PlaylistRequest {
        mode: v.get("Mode")?.as_str()?.to_string(),
        build: v.get("Build").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        id: v.get("Id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        expires,
        prewarm: v.get("Prewarm").and_then(|v| v.as_bool()).unwrap_or(false),
    })
}

/// The client's direct local travel (`open 127.0.0.1`) is only safe once a real ticket request
/// exists for the selected playlist and the currently running host is that exact playlist and ready.
/// A lobby-prewarm request never opens the gate; it only gets the host booting ahead of time.
fn travel_ready_allowed(
    ready_file: &std::path::Path,
    current_host: Option<u32>,
    plan: &HostPlan,
    request: Option<&PlaylistRequest>,
    in_match: bool,
) -> bool {
    if in_match {
        return false;
    }
    let Some(host_pid) = current_host else {
        return false;
    };
    if !inject::process_alive(host_pid) {
        return false;
    }
    let Some(req) = request else {
        return false;
    };
    if req.prewarm || req.mode != plan.mode || (!req.build.is_empty() && req.build != plan.build) {
        return false;
    }
    let ready_pid = fs::read_to_string(ready_file)
        .ok()
        .and_then(|t| t.split_whitespace().next().and_then(|s| s.parse::<u32>().ok()));
    ready_pid == Some(host_pid)
}

fn kill_named(state: &AppState, name: &str) {
    let mut children = state.children.lock().unwrap();
    let old = std::mem::take(&mut *children);
    let mut kept = Vec::new();
    for (n, mut c) in old {
        if n == name {
            let _ = c.kill();
            let _ = c.wait();
        } else {
            kept.push((n, c));
        }
    }
    *children = kept;
}

/// Spawn a fresh headless host, wait for the frontend map, inject Erbium and wait for the island
/// (ready.pid names the host pid). Returns the host pid once it is joinable.
fn start_host(app: &AppHandle, state: &AppState, plan: &HostPlan, index: u32) -> Result<u32, String> {
    let cfg = &plan.cfg;
    let host_exe = game_bin(cfg, "FortniteClient-Win64-Shipping.exe");
    if !host_exe.exists() {
        return Err(format!("game exe not found: {}", host_exe.display()));
    }
    let dlls = &plan.dlls;
    let server_dir = &plan.server_dir;
    let ready_file = &plan.ready_file;
    let skill = &plan.skill;
    let bot_count = if plan.mode == "playground" { 0 } else { plan.bot_count };
    let tick_rate = if bot_count <= 30 { "60" } else { "30" }.to_string();
    let tick_rate = &tick_rate;
    let run_id = random_hex(32);
    let host_log = if index <= 1 {
        plan.log_dir.join("host.log")
    } else {
        plan.log_dir.join(format!("host-{index}.log"))
    };

    let common = [
        "-epicapp=Fortnite".to_string(),
        "-epicenv=Prod".into(),
        "-epiclocale=en-us".into(),
        "-epicportal".into(),
    ];
    let eac = [
        "-nobe".to_string(),
        "-fromfl=eac".into(),
        format!("-fltoken={FLTOKEN}"),
        format!("-caldera={CALDERA}"),
    ];

    let mut host = Command::new(&host_exe);
    host.args(&common)
        .args([
            "-nullrhi",
            "-nosound",
            "-nosplash",
            "-NoMovie",
            "-FORCELOGFLUSH",
            "-nothreadtimeout",
            "-NoHangDetection",
            "-ini:Engine:[Core.System]:HangDuration=0",
            "-LogCmds=LogAbilitySystem off, LogGameStats off, LogFortCustomization off, LogSkeletalMesh off, LogLevelActorContainer off",
        ])
        .args(&eac)
        .arg(format!("-SyndicateDifficulty={}", cfg.difficulty))
        .arg(format!("-SyndicateBotsMin={}", cfg.bots_min))
        .arg(format!("-SyndicateBotsMax={}", cfg.bots_max))
        .arg(format!("-abslog={}", host_log.display()))
        .arg(format!("-SyndicateServerRun={run_id}"))
        .arg(format!("-UserDir={}", cfg.users_dir))
        .env("TILTED_PLAYLIST", &plan.mode)
        .env("TILTED_BOT_COUNT", bot_count.to_string())
        .env("TILTED_BOT_SKILL", skill)
        .env("TILTED_SERVER_READY_FILE", &plan.ready_file)
        .env("TILTED_SERVER_LOG", server_dir.join("stdout.log"))
        .env("TILTED_TICK_RATE", tick_rate)
        .env("TILTED_SERVER_PORT", plan.port.to_string())
        .env("SYNDICATE_SERVER_RUNTIME", &cfg.runtime_dir)
        .env("SYNDICATE_LOCKER_DIR", server_dir.join("locker"));
    let custom_names = cfg
        .bot_names
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("|");
    if !custom_names.is_empty() {
        host.env("SYNDICATE_CUSTOM_BOT_NAMES", &custom_names)
            .env("SYNDICATE_BOT_NAMES", &custom_names);
    }
    log_line(app, format!("starting host #{index} (headless)"));
    let host_started = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    // Host spawns suspended and is resumed only after the hide poll is armed:
    // its splash window (it renders one despite -nosplash/-nullrhi, and it
    // looks exactly like a dud client) never gets a visible frame.
    let host_pid = spawn_child(state, app, "host", &mut host, true)?;
    inject::hide_windows_thread(host_pid, false);
    if !inject::resume_process(host_pid) {
        kill_named(state, "host");
        return Err("host resume failed".into());
    }
    let started_ticks = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
        / 100
        + 621_355_968_000_000_000u64;
    let server_state = json!({
        "Pid": host_pid,
        "Started": started_ticks,
        "Mode": plan.mode,
        "Build": plan.build,
        "Skill": skill,
        "Studio": false,
        "Port": plan.port,
        "Ready": "ready.pid"
    });
    let _ = fs::write(server_dir.join("server.json"), server_state.to_string());

    let marker = format!("-SyndicateServerRun={run_id}");
    const FRONTEND: &str = "Bringing World /Game/Maps/Frontend.Frontend up for play";
    let start = Instant::now();
    let mut host_log_path: Option<PathBuf> = None;
    let mut frontend_seen = false;
    while start.elapsed() < Duration::from_secs(360) {
        if !inject::process_alive(host_pid) {
            return Err(host_exit_error(host_pid, server_dir, "host exited before the frontend loaded"));
        }
        if let Some((new_mode, new_build)) = changed_playlist(server_dir, &plan.mode, &plan.build) {
            log_line(app, format!("playlist: cancelling host start {} ({}) -> {} ({})", plan.mode, plan.build, new_mode, new_build));
            kill_named(state, "host");
            let _ = fs::remove_file(ready_file);
            let ws = Instant::now();
            while port_open(plan.port) && ws.elapsed() < Duration::from_secs(30) { thread::sleep(Duration::from_millis(250)); }
            return Err(HOST_START_CANCELLED.to_string());
        }
        if host_log_path.is_none() {
            host_log_path = find_log(&host_log, host_started, &marker);
        }
        if let Some(p) = &host_log_path {
            if read_log_text(p).contains(FRONTEND) {
                frontend_seen = true;
                break;
            }
        } else if start.elapsed() > Duration::from_secs(60) {
            log_line(app, "host: log not readable after 60s; loading Erbium on the timer");
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    if frontend_seen {
        log_line(app, "host: frontend loaded");
        let settle = Instant::now();
        let mut last_streaming = usize::MAX;
        let mut quiet_since = Instant::now();
        loop {
            if !inject::process_alive(host_pid) {
                return Err(host_exit_error(host_pid, server_dir, "host exited while settling before Erbium"));
            }
            if let Some((new_mode, new_build)) = changed_playlist(server_dir, &plan.mode, &plan.build) {
                log_line(app, format!("playlist: cancelling host start {} ({}) -> {} ({})", plan.mode, plan.build, new_mode, new_build));
                kill_named(state, "host");
                let _ = fs::remove_file(ready_file);
                let ws = Instant::now();
                while port_open(plan.port) && ws.elapsed() < Duration::from_secs(30) { thread::sleep(Duration::from_millis(250)); }
                return Err(HOST_START_CANCELLED.to_string());
            }
            let text = host_log_path.as_ref().map(|p| read_log_text(p)).unwrap_or_default();
            let from = text.rfind(FRONTEND).unwrap_or(0);
            let after = &text[from..];
            let streaming = after.matches("LogStreaming").count()
                + after.matches("ActivateLevel ").count()
                + after.matches("LogLevel:").count();
            if streaming != last_streaming {
                last_streaming = streaming;
                quiet_since = Instant::now();
            }
            let ticking = after.lines().any(|l| frame_of(l).map(|n| n > 0).unwrap_or(false));
            if (quiet_since.elapsed() >= Duration::from_secs(3) || settle.elapsed() >= Duration::from_secs(45))
                && ticking
            {
                log_line(app, format!("host: lobby settled after {:.1}s", settle.elapsed().as_secs_f64()));
                break;
            }
            if settle.elapsed() >= Duration::from_secs(120) {
                log_line(app, "host: still busy after 120s; loading Erbium anyway");
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    } else {
        thread::sleep(Duration::from_millis(2000));
    }
    log_line(app, "host: loading Erbium.dll");
    if let Err(e) = inject::inject(
        host_pid,
        &dlls.join("Erbium.dll"),
        Duration::from_secs(30),
        &|m| log_line(app, format!("host: {m}")),
    ) {
        return Err(format!("host Erbium.dll: {e}"));
    }
    log_line(app, "host: Erbium loaded");
    let island = Instant::now();
    loop {
        if !inject::process_alive(host_pid) {
            return Err(host_exit_error(host_pid, server_dir, "host exited while loading the island"));
        }
        if let Some((new_mode, new_build)) = changed_playlist(server_dir, &plan.mode, &plan.build) {
            log_line(app, format!("playlist: cancelling host start {} ({}) -> {} ({})", plan.mode, plan.build, new_mode, new_build));
            kill_named(state, "host");
            let _ = fs::remove_file(ready_file);
            let ws = Instant::now();
            while port_open(plan.port) && ws.elapsed() < Duration::from_secs(30) { thread::sleep(Duration::from_millis(250)); }
            return Err(HOST_START_CANCELLED.to_string());
        }
        if let Ok(text) = fs::read_to_string(ready_file) {
            if text.trim() == host_pid.to_string() {
                log_line(app, format!("host: island ready after {:.1}s", island.elapsed().as_secs_f64()));
                return Ok(host_pid);
            }
        }
        if island.elapsed() > Duration::from_secs(300) {
            return Err("host did not become joinable within 300s (ready.pid not written)".into());
        }
        thread::sleep(Duration::from_millis(500));
    }
}

/// After the player's game is up, recycle the host for every next match (Erbium cannot restart a
/// finished match in the same process). The host writes `restart.request` (`<pid> <reason>`) when
/// the match ends; close it, start a new one, and its ready.pid makes the next match joinable.
/// When the game exits, every process the launcher started is stopped.
fn watch_session(
    app: AppHandle,
    client_pid: u32,
    mut plan: HostPlan,
    mut current_host: Option<u32>,
    requested_log: PathBuf,
    client_started: u64,
) {
    let state = app.state::<AppState>();
    let restart_file = plan.server_dir.join("restart.request");
    let request_file = plan.server_dir.join("playlist-request.json");
    let travel_file = plan.server_dir.join("travel.ready");
    let last_file = plan.server_dir.join("last-playlist.json");
    let mut last_persisted: Option<String> = None;
    let mut travel_gate_open = false;
    let mut index = 1u32;
    let mut last_failed: Option<String> = None;
    // Watch the client log for the match lifecycle so the host is recycled the moment the client
    // is back at the lobby (Erbium's restart.request shows up ~50s later, leaving a window where
    // Play would load a new match into the dying host). The log may not exist yet when the watcher
    // starts early for launch-time prewarm, so resolve it lazily.
    let mut client_log: Option<PathBuf> = None;
    let mut pos: u64 = 0;
    let mut in_match = false;
    let mut match_started_at: Option<Instant> = None;
    let mut prewarm_seen: Option<(String, Instant)> = None;
    loop {
        thread::sleep(Duration::from_millis(500));
        if !inject::process_alive(client_pid) {
            break;
        }
        let mut entered_match = false;
        let mut returned_to_lobby = false;
        if client_log.is_none() {
            if let Some(p) = find_log(&requested_log, client_started, " -game ") {
                pos = fs::metadata(&p).ok().map(|m| m.len()).unwrap_or(0);
                client_log = Some(p);
            }
        }
        if let Some(p) = &client_log {
            if let Ok(mut f) = fs::File::open(p) {
                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                if len > pos {
                    let _ = f.seek(SeekFrom::Start(pos));
                    let mut buf = Vec::new();
                    let _ = f.read_to_end(&mut buf);
                    pos = len;
                    let chunk = String::from_utf8_lossy(&buf);
                    if chunk.contains("/Game/Athena/Maps/Athena_Terrain") || chunk.contains("Apollo_Terrain") {
                        entered_match = true;
                    }
                    if in_match && chunk.contains("Browse: /Game/Maps/Frontend?closed") {
                        returned_to_lobby = true;
                    }
                }
            }
        }
        if entered_match {
            in_match = true;
            match_started_at = Some(Instant::now());
        }
        let requested = current_host.and_then(|host_pid| {
            fs::read_to_string(&restart_file).ok().and_then(|t| {
                let mut it = t.split_whitespace();
                let pid = it.next()?.parse::<u32>().ok()?;
                let reason = it.next().unwrap_or("ended").to_string();
                if pid == host_pid { Some(reason) } else { None }
            })
        });
        let host_dead = current_host.map(|pid| !inject::process_alive(pid)).unwrap_or(false);
        let raw_playlist = playlist_request(&plan.server_dir);
        if let Some(req) = raw_playlist.as_ref() {
            let req_build = if req.build.is_empty() { plan.build.clone() } else { req.build.clone() };
            let key = format!("{}:{}", req.mode, req_build);
            if last_persisted.as_deref() != Some(&key) {
                let _ = fs::write(&last_file, json!({ "Mode": req.mode, "Build": req_build }).to_string());
                last_persisted = Some(key);
            }
        }
        let playlist = raw_playlist.clone().filter(|r| !(in_match && r.prewarm));
        // Travel gate: ConsoleRecovery waits for this marker instead of raw ready.pid so a client
        // pressing Play right after switching tiles can never join an old prewarmed host.
        let allow_travel = !entered_match
            && travel_ready_allowed(&plan.ready_file, current_host, &plan, raw_playlist.as_ref(), in_match);
        if allow_travel != travel_gate_open {
            if allow_travel {
                let req = raw_playlist.as_ref().unwrap();
                let _ = fs::write(&travel_file, format!("{} {}", req.mode, current_host.unwrap_or(0)));
                log_line(&app, format!("playlist: travel ready for {} ({})", plan.mode, plan.build));
            } else {
                let _ = fs::remove_file(&travel_file);
                log_line(&app, "playlist: travel gate closed");
            }
            travel_gate_open = allow_travel;
        }
        // Lobby prewarm (party meta playlist selection): wait until the selection has been stable
        // for ~1s so rapidly flipping through playlists doesn't rebuild the host repeatedly.
        match playlist.as_ref() {
            Some(req) if req.prewarm => {
                let key = format!("{}:{}", req.id, req.expires);
                let stable = match &prewarm_seen {
                    Some((k, t)) if *k == key => t.elapsed() >= Duration::from_millis(900),
                    _ => {
                        prewarm_seen = Some((key, Instant::now()));
                        false
                    }
                };
                if !stable {
                    continue;
                }
            }
            _ => prewarm_seen = None,
        }
        // Deferred host: nothing runs until the lobby prewarms or a ticket asks for a playlist.
        if current_host.is_none() && !in_match {
            let Some(req) = playlist.clone() else {
                continue;
            };
            let token = format!("{}:{}", req.id, req.expires);
            if last_failed.as_deref() == Some(&token) {
                continue;
            }
            let new_build = if req.build.is_empty() {
                plan.build.clone()
            } else {
                req.build.clone()
            };
            if req.mode != plan.mode || new_build != plan.build {
                log_line(
                    &app,
                    format!(
                        "playlist: switching host {} ({}) -> {} ({}){}",
                        plan.mode,
                        plan.build,
                        req.mode,
                        new_build,
                        if req.prewarm { " (prewarm)" } else { "" }
                    ),
                );
            } else {
                log_line(
                    &app,
                    format!(
                        "playlist: {} host {} ({})",
                        if req.prewarm { "prewarming" } else { "starting" },
                        req.mode,
                        new_build
                    ),
                );
            }
            plan.mode = req.mode.clone();
            plan.build = new_build;
            kill_named(&state, "host");
            let _ = fs::remove_file(&restart_file);
            let _ = fs::remove_file(&plan.ready_file);
            let wait_start = Instant::now();
            while port_open(plan.port) && wait_start.elapsed() < Duration::from_secs(30) {
                thread::sleep(Duration::from_millis(250));
            }
            let mut started = false;
            let mut cancelled = false;
            for _ in 0..3 {
                index += 1;
                match start_host(&app, &state, &plan, index) {
                    Ok(pid) => {
                        current_host = Some(pid);
                        started = true;
                        break;
                    }
                    Err(e) if e == HOST_START_CANCELLED => {
                        cancelled = true;
                        break;
                    }
                    Err(e) => {
                        log_line(&app, format!("playlist: host start failed: {e}"));
                        kill_named(&state, "host");
                        if !inject::process_alive(client_pid) {
                            break;
                        }
                        let ws = Instant::now();
                        while port_open(plan.port) && ws.elapsed() < Duration::from_secs(15) {
                            thread::sleep(Duration::from_millis(250));
                        }
                    }
                }
            }
            if !inject::process_alive(client_pid) {
                break;
            }
            if cancelled {
                continue;
            }
            if started {
                in_match = false;
                match_started_at = None;
                log_line(&app, format!("playlist: host ready for {} ({})", plan.mode, plan.build));
            } else {
                last_failed = Some(token);
                log_line(&app, "playlist: could not prepare the selected playlist; press Ready again");
            }
            continue;
        }
        if current_host.is_none() {
            continue;
        }
        let playlist_switch = if !in_match {
            playlist.as_ref().filter(|r| {
                r.mode != plan.mode || (!r.build.is_empty() && r.build != plan.build)
            })
        } else {
            None
        };
        if let Some(req) = playlist_switch {
            if inject::process_alive(client_pid) {
                let new_mode = req.mode.clone();
                let new_build = if req.build.is_empty() {
                    plan.build.clone()
                } else {
                    req.build.clone()
                };
                log_line(
                    &app,
                    format!(
                        "playlist: switching host {} ({}) -> {} ({})",
                        plan.mode, plan.build, new_mode, new_build
                    ),
                );
                plan.mode = new_mode;
                plan.build = new_build;
                kill_named(&state, "host");
                current_host = None;
                let _ = fs::remove_file(&travel_file);
                travel_gate_open = false;
                let _ = fs::remove_file(&restart_file);
                let _ = fs::remove_file(&plan.ready_file);
                let wait_start = Instant::now();
                while port_open(plan.port) && wait_start.elapsed() < Duration::from_secs(30) {
                    thread::sleep(Duration::from_millis(250));
                }
                let mut started = false;
                let mut cancelled = false;
                for _ in 0..3 {
                    index += 1;
                    match start_host(&app, &state, &plan, index) {
                        Ok(pid) => {
                            current_host = Some(pid);
                            started = true;
                            break;
                        }
                        Err(e) if e == HOST_START_CANCELLED => {
                            cancelled = true;
                            break;
                        }
                        Err(e) => {
                            log_line(&app, format!("playlist: host start failed: {e}"));
                            kill_named(&state, "host");
                            let ws = Instant::now();
                            while port_open(plan.port) && ws.elapsed() < Duration::from_secs(15) {
                                thread::sleep(Duration::from_millis(250));
                            }
                        }
                    }
                }
                if cancelled {
                    continue;
                }
                if started {
                    in_match = false;
                    match_started_at = None;
                    log_line(&app, format!("playlist: host ready for {} ({})", plan.mode, plan.build));
                } else {
                    log_line(&app, "playlist: could not prepare the selected playlist; close Fortnite and press Play");
                    break;
                }
                continue;
            }
        }
        if requested.is_none() && !host_dead && !returned_to_lobby {
            continue;
        }
        let (why, delay) = match requested {
            Some(r) if !host_dead && in_match && !returned_to_lobby => {
                let fresh = match_started_at.map(|t| t.elapsed() < Duration::from_secs(20)).unwrap_or(false);
                if fresh {
                    log_line(&app, format!("next match: ignoring stale restart request ({r}); the client is in a new match"));
                    let _ = fs::remove_file(&restart_file);
                    continue;
                }
                let d = match r.as_str() {
                    "left" => 1000,
                    "eliminated" => 5000,
                    "win" => 10000,
                    _ => 1500,
                };
                (r, d)
            }
            Some(r) => {
                let d = match r.as_str() {
                    "left" => 1000,
                    "eliminated" => 5000,
                    "win" => 10000,
                    _ => 1500,
                };
                (r, d)
            }
            None if returned_to_lobby => ("left".to_string(), 0u64),
            None => ("host exited".to_string(), 500u64),
        };
        log_line(&app, format!("next match: ended ({why}); stopping host until the next playlist request"));
        let until = Instant::now() + Duration::from_millis(delay);
        while Instant::now() < until && inject::process_alive(client_pid) {
            thread::sleep(Duration::from_millis(100));
        }
        if !inject::process_alive(client_pid) {
            break;
        }
        kill_named(&state, "host");
        let _ = fs::remove_file(&restart_file);
        let _ = fs::remove_file(&plan.ready_file);
        let _ = fs::remove_file(&travel_file);
        let _ = fs::remove_file(&request_file);
        let wait_start = Instant::now();
        while port_open(plan.port) && wait_start.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(250));
        }
        current_host = None;
        in_match = false;
        match_started_at = None;
        log_line(&app, "next match: waiting for a playlist request (press Ready in Fortnite)");
    }
    kill_named(&state, "host");
    let _ = fs::remove_file(&travel_file);
    stop_children(&state);
    log_line(&app, "game closed; services stopped");
}

/// Fortnite dropped to the sign-in screen: one of cobalt's concurrent login requests slipped past
/// the page-guard hook and went to Epic. A retry with a fresh exchange code signs in normally.
const LOGIN_ABORTED: &str = "Fortnite aborted the local login";

fn run_launch(app: &AppHandle, username: String) -> Result<String, String> {
    for attempt in 1..=2 {
        match run_launch_once(app, username.clone()) {
            Ok(logs) => return Ok(logs),
            Err(e) if attempt == 1 && e.starts_with(LOGIN_ABORTED) => {
                log_line(app, "game: login aborted (a login request slipped past cobalt); retrying with a fresh exchange code");
                let deadline = Instant::now() + Duration::from_secs(10);
                while port_open(7777) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(250));
                }
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn run_launch_once(app: &AppHandle, username: String) -> Result<String, String> {
    let state = app.state::<AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    let build_version = selected_version(&cfg);
    let build_root = resolve_build_root(&cfg, &build_version).ok_or_else(|| {
        format!("build {build_version} not found — open Library and use Find build")
    })?;
    cfg.game_dir = build_root.to_string_lossy().into_owned();
    log_line(app, format!("build: {build_version} at {} (MAIN_SEASON {})", build_root.display(), main_season_for_version(&build_version)));
    apply_client_mods(&cfg, Some(&build_version));
    ensure_services(app, &state, &cfg)?;

    log_line(app, format!("signing in as {username}"));
    let login = api(
        &cfg,
        "/launcher/quick",
        None,
        Some(json!({ "username": username, "remember": true })),
    )?;
    let token = login
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or("backend did not return a session token")?
        .to_string();

    // Sent also when both are off: they may have been switched off while the backend was down.
    match api(
        &cfg,
        "/launcher/extras/set",
        Some(&token),
        Some(json!({ "vbuckOverload": cfg.vbucks_overload, "freeShop": cfg.free_shop })),
    ) {
        Ok(_) => log_line(app, format!("extras: vbucks overload {}, free shop {}", cfg.vbucks_overload, cfg.free_shop)),
        Err(e) => log_line(app, format!("extras: failed to apply: {e}")),
    }

    log_line(app, "asking backend for an exchange code");
    let exchange = api(&cfg, "/launcher/exchange", Some(&token), None)?;
    let code = exchange
        .get("code")
        .and_then(|v| v.as_str())
        .ok_or("backend did not return an exchange code")?
        .to_string();

    let stamp = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
        &random_hex(8)
    );
    let log_dir = PathBuf::from(&cfg.logs_dir).join(&stamp);
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let host_log = log_dir.join("host.log");
    let client_log = log_dir.join("client.log");

    // Server state the matchmaker/backend/Erbium read: active build, a fresh ready.pid, server.json.
    let server_dir = PathBuf::from(&cfg.runtime_dir).join("Server");
    fs::create_dir_all(&server_dir).map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all(&cfg.users_dir);
    let ready_file = server_dir.join("ready.pid");
    let travel_file = server_dir.join("travel.ready");
    let previous_last = fs::read_to_string(server_dir.join("last-playlist.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .or_else(|| {
            fs::read_to_string(server_dir.join("server.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        });
    let _ = fs::remove_file(&ready_file);
    let _ = fs::remove_file(&travel_file);
    let _ = fs::remove_file(server_dir.join("playlist-request.json"));
    let _ = fs::remove_file(server_dir.join("server.json"));
    let _ = fs::write(server_dir.join("active-build.json"), json!({ "Build": build_version }).to_string());
    let mut prewarm_mode = "solo".to_string();
    if !cfg.selected_playlist.is_empty() {
        prewarm_mode = cfg.selected_playlist.clone();
        write_ltm_override(&cfg, &cfg.selected_playlist.clone(), &build_version);
    } else if let Some(prev) = previous_last {
        if let Some(mode) = prev.get("Mode").and_then(|v| v.as_str()) {
            let prev_build = prev.get("Build").and_then(|v| v.as_str()).unwrap_or("");
            if prev_build.is_empty() || prev_build == build_version {
                prewarm_mode = mode.to_string();
            }
        }
    }
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let launch_prewarm = json!({
        "Id": random_hex(16),
        "Mode": prewarm_mode,
        "Build": build_version.clone(),
        "Expires": now_ms + 600000,
        "Prewarm": true
    });
    let _ = fs::write(server_dir.join("playlist-request.json"), launch_prewarm.to_string());
    log_line(app, format!("playlist: launch prewarm {prewarm_mode} ({build_version})"));
    let skill = match cfg.difficulty.as_str() {
        "bot" | "easy" | "medium" | "hard" | "variety" => cfg.difficulty.as_str(),
        "mixed" => "variety", // default config value; the UI shows it as Variety
        "zerobuild" => "easy", // the UI promises easy bots for Zero Build
        _ => "medium",
    };
    let bot_count = cfg.bots_max.clamp(0, 200);
    let tick_rate = if bot_count <= 30 { "60" } else { "30" };

    let dlls = resolve_dlls_dir(&cfg).ok_or_else(|| {
        "dlls folder not found (expected dev\\dlls next to Athena.exe, or set dlls_dir in config)".to_string()
    })?;
    for module in ["Erbium.dll", "cobalt.dll", "SyndicateClient.dll", "SyndicatePadAssist.dll"] {
        if !dlls.join(module).exists() {
            return Err(format!("missing {module} in {}", dlls.display()));
        }
    }
    log_line(app, format!("dlls: {}", dlls.display()));
    // Pre-touch cobalt.dll: reading it triggers Defender's first-load scan of
    // this build now (during the ~50s host startup), instead of inside the
    // remote LoadLibraryW during the client's splash update-check race.
    // Cold first loads measured 5-7s; warm loads are ~0.1s.
    let _ = std::fs::read(dlls.join("cobalt.dll"));
    let plan = HostPlan {
        cfg: cfg.clone(),
        dlls: dlls.clone(),
        server_dir: server_dir.clone(),
        ready_file: ready_file.clone(),
        log_dir: log_dir.clone(),
        skill: skill.to_string(),
        bot_count,
        tick_rate: tick_rate.to_string(),
        port: 7777,
        mode: "solo".into(),
        build: build_version.clone(),
    };
    // Deferred host: nothing is spawned until the player presses Ready in Fortnite and the
    // matchmaking ticket writes playlist-request.json. The lobby does not need a host.

    let host_exe = game_bin(&cfg, "FortniteClient-Win64-Shipping.exe");
    let common = [
        "-epicapp=Fortnite".to_string(),
        "-epicenv=Prod".into(),
        "-epiclocale=en-us".into(),
        "-epicportal".into(),
    ];
    let eac = [
        "-nobe".to_string(),
        "-fromfl=eac".into(),
        format!("-fltoken={FLTOKEN}"),
        format!("-caldera={CALDERA}"),
    ];

    // The player's game, started only once the host island is joinable.
    let mut client = Command::new(&host_exe);
    client
        .args(&common)
        .args([
            "-game",
            "-AUTH_TYPE=exchangecode",
            "-AUTH_LOGIN=unused",
        ])
        .arg(format!("-AUTH_PASSWORD={code}"))
        .args(["-skippatchcheck", "-USEALLAVAILABLECORES", "-nosplash"])
        .args(&eac)
        .arg(format!("-abslog={}", client_log.display()))
        .arg(format!("-UserDir={}", cfg.users_dir))
        .env("SYNDICATE_CLIENT_READY_FILE", &travel_file);
    if cfg.edit_on_release {
        client.arg("-SyndicateEditOnRelease=1");
    }
    // Fake Epic-launcher/EAC companion processes, frozen exactly like Syndicate's launcher does
    // for builds >= 6. Without them Fortnite's AppES launcher check closes the client with
    // `LogAppES: closing code 1` / NotificationMessage_UnsafeEnvironment_BodyMissingLauncher
    // once it stays in matchmaking/Ready while waiting for a host.
    if let Some(bin_dir) = Path::new(&host_exe).parent() {
        for (name, file) in [
            ("launcher-stub", "FortniteLauncher.exe"),
            ("eac-stub", "FortniteClient-Win64-Shipping_EAC.exe"),
        ] {
            let stub = bin_dir.join(file);
            if stub.exists() {
                let mut cmd = Command::new(&stub);
                cmd.args(&eac);
                if let Err(e) = spawn_child(&state, app, name, &mut cmd, true) {
                    log_line(app, format!("game: {name} failed: {e}"));
                }
            } else {
                log_line(app, format!("game: {file} not found; skipping companion stub"));
            }
        }
    }

    log_line(app, "starting game");
    let client_started = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let client_pid = spawn_child(&state, app, "game", &mut client, true)?;
    log_line(app, "game: watcher started; host prewarm runs in parallel with client boot");
    let watch_app = app.clone();
    let watch_log = client_log.clone();
    std::thread::spawn(move || watch_session(watch_app, client_pid, plan, None, watch_log, client_started));

    // Client spawns suspended: inject cobalt and wait for its curl hook to go
    // live before resuming, so the splash update check can't slip past to
    // real Epic. Live injection loses this race cold — remote LoadLibraryW
    // measured ~6s against early engine init, while cobalt's own hook
    // install is ~0.5s. The dud client then sits at "Checking for updates"
    // until the login-abort retry respawns everything (~1 min of churn).
    let ready_file = std::env::temp_dir().join(format!("athena-cobalt-ready-{client_pid}.txt"));
    let _ = std::fs::remove_file(&ready_file);
    if inject::process_alive(client_pid) {
        log_line(app, "game: loading cobalt.dll");
        if let Err(e) = inject::inject_suspended(
            client_pid,
            &dlls.join("cobalt.dll"),
            Duration::from_secs(30),
            &|m| log_line(app, format!("game: {m}")),
        ) {
            inject::resume_process(client_pid);
            stop_children(&state);
            return Err(format!("game cobalt.dll: {e}"));
        }
        if !inject::resume_process(client_pid) {
            log_line(app, "game: NtResumeProcess failed");
            stop_children(&state);
            return Err("game resume failed".into());
        }
        // Resume immediately after LoadLibraryW returns (DllMain has spawned
        // cobalt's init thread); waiting for the curl hook here would add ~0.4s
        // to every launch. Engine init takes several seconds before any Epic
        // request, so the hook finishes first; we still wait for its ready file
        // before injecting the early client mods.
        if inject::wait_ready_file(client_pid, Duration::from_secs(45)) {
            log_line(app, "game: cobalt hook live");
        } else {
            log_line(app, "game: cobalt ready file timed out");
        }
        // Cobalt's AllocConsole opens a visible desktop console window; hide
        // it (its output still goes to the redirected stdout log).
        inject::hide_windows_thread(client_pid, true);
        // ATHENA_SKIP_MODS: comma-separated dll names to skip injecting (bisecting
        // which client mod crashes on lobby return). Cobalt is never skippable.
        let skip_mods: Vec<String> = std::env::var("ATHENA_SKIP_MODS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        let skip_mod = |m: &str| skip_mods.iter().any(|s| s.eq_ignore_ascii_case(m));
        // SyndicateClient.dll carries edit-on-release/reset-on-release (and
        // publishes shared state PadAssist reads for controller edit/turbo).
        // Bisected 2026-12-23: with it loaded, the client AV-crashes (TaskGraphThread,
        // read 0xC) ~15s after lobby returns — prime suspect is its fast-settings-save
        // tick: the four fields it needs are non-reflected on every build, so it falls
        // back to hardcoded 10.40 offsets (wrong per-build; this launcher is global
        // C1/C2). Gated by settings-save-on.txt in ProjectTilted; flag OFF for now.
        // Global fix: sigscan-probe the offsets per build (Erbium pattern) or drop.
        for module in ["SyndicateClient.dll", "SyndicatePadAssist.dll"] {
            if skip_mod(module) {
                log_line(app, format!("game: skipping {module} (ATHENA_SKIP_MODS)"));
                continue;
            }
            if inject::process_alive(client_pid) {
                log_line(app, format!("game: loading {module}"));
                if let Err(e) = inject::inject(
                    client_pid,
                    &dlls.join(module),
                    Duration::from_secs(30),
                    &|m| log_line(app, format!("game: {m}")),
                ) {
                    stop_children(&state);
                    return Err(format!("game {module}: {e}"));
                }
            }
        }

        // Wait for engine init + local login before loading the UI/console modules.
        let start = Instant::now();
        let mut log_path: Option<PathBuf> = None;
        let mut ready = false;
        let mut aborted = false;
        while start.elapsed() < Duration::from_secs(150) {
            if !inject::process_alive(client_pid) {
                stop_children(&state);
                return Err("game exited during startup".into());
            }
            if log_path.is_none() {
                log_path = find_log(&client_log, client_started, " -game ");
            }
            if let Some(p) = &log_path {
                let text = read_log_text(p);
                if text.contains("[UOnlineAccountCommon::AbortLoggingIn]") {
                    aborted = true;
                    break;
                }
                if text.contains("(Engine Initialization) Total time:")
                    && text
                        .split('\n')
                        .any(|l| l.contains("[UOnlineAccountCommon::ContinueLoggingIn]") && l.contains("(Completed)"))
                {
                    ready = true;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(500));
        }
        if aborted {
            stop_children(&state);
            return Err(LOGIN_ABORTED.into());
        }
        if ready {
            log_line(app, "game: local login complete");
        } else {
            log_line(app, "game: login wait timed out; loading late modules anyway");
        }
        for module in ["console.dll", "SyndicateConsoleRecovery.dll", "SyndicateMenu.dll"] {
            let path = dlls.join(module);
            if skip_mod(module) {
                log_line(app, format!("game: skipping {module} (ATHENA_SKIP_MODS)"));
                continue;
            }
            if path.exists() && inject::process_alive(client_pid) {
                log_line(app, format!("game: loading {module}"));
                if let Err(e) = inject::inject(
                    client_pid,
                    &path,
                    Duration::from_secs(30),
                    &|m| log_line(app, format!("game: {m}")),
                ) {
                    log_line(app, format!("game: {module} failed: {e}"));
                }
            }
        }
    } else {
        log_line(app, "game process exited before cobalt injection");
    }

    log_line(app, format!("logs: {}", log_dir.display()));
    Ok(log_dir.display().to_string())
}

/// Error text for a dead host, including the Erbium crash reporter lines if it left a stdout log.
fn host_exit_error(host_pid: u32, server_dir: &Path, what: &str) -> String {
    let crash_log = server_dir.join(format!("stdout.log.{host_pid}.log"));
    if let Ok(text) = fs::read_to_string(&crash_log) {
        let crash: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("[CrashReporter]") || l.contains("Erbium.dll+") || l.contains("EXCEPTION_"))
            .take(4)
            .collect();
        if !crash.is_empty() {
            return format!("{what}: {}", crash.join(" | "));
        }
    }
    what.to_string()
}

fn stop_children(state: &AppState) {
    let mut children = state.children.lock().unwrap();
    for (name, child) in children.iter_mut().rev() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = name;
    }
    children.clear();
}

#[tauri::command]
fn builds(state: tauri::State<AppState>) -> Vec<String> {
    let cfg = state.config.lock().unwrap().clone();
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: &str, out: &mut Vec<String>| {
        if !out.iter().any(|x| x == v) {
            out.push(v.to_string());
        }
    };
    if let Ok(rd) = fs::read_dir(&cfg.builds_dir) {
        for e in rd.flatten() {
            if let Some(name) = e.file_name().to_str() {
                if let Some(v) = name.strip_prefix("Fortnite-") {
                    push(v, &mut out);
                }
            }
        }
    }
    for v in cfg.build_paths.keys() {
        push(v, &mut out);
    }
    for comp in std::path::Path::new(&cfg.game_dir).components() {
        if let Some(s) = comp.as_os_str().to_str() {
            if let Some(v) = s.strip_prefix("Fortnite-") {
                push(v, &mut out);
            }
        }
    }
    out.sort();
    out
}

#[cfg(windows)]
fn show_error_box(msg: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, type_: u32) -> i32;
    }
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = "Athena".encode_utf16().chain(std::iter::once(0)).collect();
    const MB_OK: u32 = 0x0000;
    const MB_ICONERROR: u32 = 0x00000010;
    const MB_SETFOREGROUND: u32 = 0x00010000;
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
    }
}

#[cfg(not(windows))]
fn show_error_box(_msg: &str) {}

/// Native folder picker (SHBrowseForFolderW). Returns the chosen dir, or None if cancelled.
#[tauri::command]
fn pick_build_dir() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::Shell::{FileOpenDialog, IFileDialog, FOS_PICKFOLDERS, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(dlg) = CoCreateInstance::<_, IFileDialog>(&FileOpenDialog, None, CLSCTX_ALL) else { return None; };
        let _ = dlg.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let title: Vec<u16> = "Pick the folder that contains FortniteGame and Engine"
            .encode_utf16().chain(std::iter::once(0)).collect();
        let _ = dlg.SetTitle(PCWSTR(title.as_ptr()));
        if dlg.Show(None).is_err() { return None; } // cancelled
        let Ok(item) = dlg.GetResult() else { return None; };
        let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { return None; };
        let s = name.to_string();
        windows::Win32::System::Com::CoTaskMemFree(Some(name.0 as *const std::ffi::c_void));
        return s.ok();
    }
    #[allow(unreachable_code)]
    None
}

/// Validates a picked build folder. On failure shows a Windows error box and returns Err.
#[tauri::command]
fn validate_build(path: String) -> Result<String, String> {
    let root = std::path::Path::new(&path);
    let has_dirs = root.join("FortniteGame").is_dir() && root.join("Engine").is_dir();
    let has_exe = root.join("FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe").is_file();
    if !has_dirs || !has_exe {
        show_error_box("FortniteClient-Win64-Shipping.exe wasn't found. Pick the folder that contains FortniteGame and Engine.");
        return Err("not a valid build folder".into());
    }
    // The picked root is usually named like the build ("10.40") or just "Fortnite";
    // walk ancestors for a "Fortnite-<version>" folder to get the real version.
    for anc in root.ancestors() {
        if let Some(name) = anc.file_name().and_then(|n| n.to_str()) {
            if let Some(v) = name.strip_prefix("Fortnite-") {
                return Ok(v.to_string());
            }
        }
    }
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or(&path).to_string();
    Ok(name.strip_prefix("Fortnite-").map(str::to_string).unwrap_or(name))
}

#[tauri::command]
fn config_get(app: AppHandle) -> Config {
    app.state::<AppState>().config.lock().unwrap().clone()
}

#[tauri::command]
fn config_set(app: AppHandle, config: Config) -> Result<Config, String> {
    save_config(&config)?;
    let state = app.state::<AppState>();
    *state.config.lock().unwrap() = config.clone();
    apply_client_mods(&config, None);
    Ok(config)
}

fn server_dir_of(cfg: &Config) -> PathBuf {
    PathBuf::from(&cfg.runtime_dir).join("Server")
}

/// Athena LTM selector plumbing: tell the matchmaker to resolve every ticket/prewarm to the
/// picked playlist (ltm-override.json), and lobby-prewarm its host right away. The in-game tile
/// only ever sends solo/duo/squad, so without this LTMs are unreachable.
fn write_ltm_override(cfg: &Config, mode: &str, build: &str) {
    let dir = server_dir_of(cfg);
    let file = dir.join("ltm-override.json");
    if mode.is_empty() {
        let _ = fs::remove_file(&file);
        return;
    }
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(&file, json!({ "Mode": mode, "Build": build }).to_string());
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let existing = fs::read_to_string(dir.join("playlist-request.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let ticket_live = existing
        .as_ref()
        .map(|v| {
            v.get("Prewarm").and_then(|p| p.as_bool()) == Some(false)
                && v.get("Expires").and_then(|e| e.as_u64()).map(|e| e > now_ms).unwrap_or(false)
        })
        .unwrap_or(false);
    if !ticket_live {
        let req = json!({ "Id": random_hex(16), "Mode": mode, "Build": build, "Expires": now_ms + 600000, "Prewarm": true });
        let _ = fs::write(dir.join("playlist-request.json"), req.to_string());
    }
}

#[tauri::command]
fn set_ltm_override(app: AppHandle, mode: String) -> Result<String, String> {
    let state = app.state::<AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.selected_playlist = mode.clone();
    save_config(&cfg)?;
    *state.config.lock().unwrap() = cfg.clone();
    write_ltm_override(&cfg, &mode, &cfg.selected_build.clone());
    Ok(mode)
}

fn parse_players(res: &Value) -> Vec<String> {
    res.get("players")
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.get("username").and_then(|u| u.as_str()).map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn cache_players(state: &AppState, names: &[String]) {
    let mut cfg = state.config.lock().unwrap();
    if cfg.cached_players == names {
        return;
    }
    cfg.cached_players = names.to_vec();
    let _ = save_config(&cfg);
}

/// Returns the last known player list when the backend is down; never boots services.
#[tauri::command]
async fn players(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if !port_open(cfg.backend_port) {
            return Ok(cfg.cached_players);
        }
        let res = api(&cfg, "/launcher/players", None, Some(json!({})))?;
        let names = parse_players(&res);
        cache_players(&state, &names);
        Ok(names)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Explicitly boot mongod + backend + matchmaker (from the "Start services" UI action).
#[tauri::command]
async fn start_services(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        ensure_services(&app, &state, &cfg)?;
        let res = api(&cfg, "/launcher/players", None, Some(json!({})))?;
        let names = parse_players(&res);
        cache_players(&state, &names);
        Ok(names)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Create a local player via `/launcher/quick` (creates the profile if the name is new).
#[tauri::command]
async fn create_player(app: AppHandle, username: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        ensure_mongo(&app, &state, &cfg)?;
        ensure_backend(&app, &state, &cfg)?;
        api(
            &cfg,
            "/launcher/quick",
            None,
            Some(json!({ "username": username, "snowIdOnly": true })),
        )?;
        let res = api(&cfg, "/launcher/players", None, Some(json!({})))?;
        let names = parse_players(&res);
        cache_players(&state, &names);
        Ok(names)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

#[tauri::command]
async fn rename_player(app: AppHandle, username: String, new_name: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        ensure_mongo(&app, &state, &cfg)?;
        ensure_backend(&app, &state, &cfg)?;
        api(
            &cfg,
            "/launcher/players/rename",
            None,
            Some(json!({ "username": username, "newName": new_name })),
        )?;
        let res = api(&cfg, "/launcher/players", None, Some(json!({})))?;
        let names = parse_players(&res);
        cache_players(&state, &names);
        Ok(names)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

#[tauri::command]
async fn delete_player(app: AppHandle, username: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        ensure_mongo(&app, &state, &cfg)?;
        ensure_backend(&app, &state, &cfg)?;
        api(&cfg, "/launcher/players/delete", None, Some(json!({ "username": username })))?;
        let res = api(&cfg, "/launcher/players", None, Some(json!({})))?;
        let names = parse_players(&res);
        cache_players(&state, &names);
        Ok(names)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Read whether a profile has "Unlock all" enabled.
/// Never boots services: returns disabled when the backend is down.
#[tauri::command]
async fn unlockall_status(app: AppHandle, username: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if !port_open(cfg.backend_port) {
            return Ok(json!({ "enabled": false, "available": 0 }));
        }
        let login = api(
            &cfg,
            "/launcher/quick",
            None,
            Some(json!({ "username": username, "remember": true })),
        )?;
        let token = login
            .get("token")
            .and_then(|v| v.as_str())
            .ok_or("backend did not return a session token")?;
        api(&cfg, "/launcher/unlockall/status", Some(token), Some(json!({})))
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Enable or disable "Unlock all" for a profile.
#[tauri::command]
async fn unlockall_set(app: AppHandle, username: String, enabled: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        ensure_mongo(&app, &state, &cfg)?;
        ensure_backend(&app, &state, &cfg)?;
        let login = api(
            &cfg,
            "/launcher/quick",
            None,
            Some(json!({ "username": username, "remember": true })),
        )?;
        let token = login
            .get("token")
            .and_then(|v| v.as_str())
            .ok_or("backend did not return a session token")?;
        api(
            &cfg,
            "/launcher/unlockall/set",
            Some(token),
            Some(json!({ "enabled": enabled })),
        )
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Apply the two backend extras (V-Bucks overload / Free Shop) to a profile.
#[tauri::command]
async fn extras_set(app: AppHandle, username: String, vbuck_overload: bool, free_shop: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if !port_open(cfg.backend_port) {
            return Ok(json!({ "vbuckOverload": vbuck_overload, "freeShop": free_shop }));
        }
        let login = api(
            &cfg,
            "/launcher/quick",
            None,
            Some(json!({ "username": username, "remember": true })),
        )?;
        let token = login
            .get("token")
            .and_then(|v| v.as_str())
            .ok_or("backend did not return a session token")?;
        api(
            &cfg,
            "/launcher/extras/set",
            Some(token),
            Some(json!({ "vbuckOverload": vbuck_overload, "freeShop": free_shop })),
        )
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

/// Real career stats + season level + vbucks for a player.
/// Never boots services: when the backend is down, returns an empty shape so
/// the UI can show dashes instead of stale mock numbers.
#[tauri::command]
async fn player_stats(app: AppHandle, username: String, season: u32) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if !port_open(cfg.backend_port) {
            return Ok(json!({
                "username": username,
                "modes": {},
                "total": {},
                "level": null,
                "vbucks": null,
            }));
        }
        let login = api(
            &cfg,
            "/launcher/quick",
            None,
            Some(json!({ "username": username, "remember": true })),
        )?;
        let token = login
            .get("token")
            .and_then(|v| v.as_str())
            .ok_or("backend did not return a session token")?;
        let stats = api(&cfg, "/launcher/stats", Some(token), Some(json!({})))?;
        let level = api(
            &cfg,
            "/launcher/level",
            Some(token),
            Some(json!({ "season": season })),
        )?;
        let ach = api(&cfg, "/launcher/achievements", Some(token), Some(json!({})))
            .unwrap_or(Value::Null);
        Ok(json!({
            "username": username,
            "modes": stats["modes"],
            "total": stats["total"],
            "level": level,
            "vbucks": ach["vbucks"],
        }))
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

#[tauri::command]
async fn launch(app: AppHandle, username: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || run_launch(&app, username))
        .await
        .map_err(|e| format!("task failed: {e}"))?
}

#[tauri::command]
fn stop_all(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    stop_children(&state);
    log_line(&app, "stopped all processes");
    Ok(())
}

#[tauri::command]
fn status(app: AppHandle) -> Value {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().unwrap().clone();
    // Prune children that have exited, so "owned" reflects live processes only.
    let mut names: Vec<String> = Vec::new();
    {
        let mut children = state.children.lock().unwrap();
        children.retain_mut(|(name, child)| match child.try_wait() {
            Ok(Some(_)) => false,
            _ => {
                names.push(name.clone());
                true
            }
        });
    }
    names.sort();
    names.dedup();
    json!({
        "mongo": port_open(cfg.mongo_port),
        "backend": port_open(cfg.backend_port),
        "matchmaker": port_open(cfg.matchmaker_port),
        "owned": names,
    })
}

#[tauri::command]
async fn update_check() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Value, String> {
        let local = local_build_number();
        let client = github_client()?;
        let Some((build, rel)) = latest_prerelease(&client)? else {
            return Ok(json!({ "available": false, "local_build": local }));
        };
        if build <= local {
            return Ok(json!({ "available": false, "build": build, "local_build": local }));
        }
        let tag = rel.get("tag_name").and_then(Value::as_str).unwrap_or("").to_string();
        let assets = rel.get("assets").and_then(Value::as_array).cloned().unwrap_or_default();
        let bundle_asset = assets
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str).map(|n| n.eq_ignore_ascii_case("Athena.zip")).unwrap_or(false));
        let exe_asset = assets
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str).map(|n| n.eq_ignore_ascii_case("Athena.exe")).unwrap_or(false));
        let (asset, is_bundle) = match (bundle_asset, exe_asset) {
            (Some(a), _) => (a, true),
            (None, Some(a)) => (a, false),
            (None, None) => return Err("update check: release has no Athena.zip or Athena.exe".into()),
        };
        let asset_name = if is_bundle { "Athena.zip" } else { "Athena.exe" };
        let checksum_name = format!("{asset_name}.sha256");
        let url = asset.get("browser_download_url").and_then(Value::as_str).ok_or("update check: missing download URL")?;
        let size = asset.get("size").and_then(Value::as_u64).unwrap_or(0);
        let mut expected_hash = asset
            .get("digest")
            .and_then(Value::as_str)
            .and_then(|d| d.strip_prefix("sha256:").or_else(|| d.strip_prefix("SHA256:")))
            .map(|s| s.to_lowercase());
        if expected_hash.is_none() {
            if let Some(sha) = assets.iter().find(|a| {
                a.get("name").and_then(Value::as_str).map(|n| n.eq_ignore_ascii_case(&checksum_name)).unwrap_or(false)
            }) {
                if let Some(sha_url) = sha.get("browser_download_url").and_then(Value::as_str) {
                    let text = client
                        .get(sha_url)
                        .send()
                        .and_then(|r| r.error_for_status())
                        .and_then(|r| r.text())
                        .map_err(|e| format!("update checksum: {e}"))?;
                    if let Some(tok) = text.split_whitespace().next() {
                        let h = tok.to_lowercase();
                        if h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) {
                            expected_hash = Some(h);
                        }
                    }
                }
            }
        }
        let final_path = if is_bundle { staged_bundle_path(build) } else { staged_update_path(build) };
        download_release_asset(&client, url, &final_path, size, expected_hash.as_deref(), is_bundle)?;
        Ok(json!({
            "available": true,
            "build": build,
            "tag": tag,
            "local_build": local,
            "bundle": is_bundle
        }))
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

const APPLY_BUNDLE_PS1: &str = r#"param(
  [Parameter(Mandatory=$true)][string]$ExtractDir,
  [Parameter(Mandatory=$true)][string]$RuntimeDir,
  [Parameter(Mandatory=$true)][string]$DllsDir,
  [Parameter(Mandatory=$true)][string]$ExePath,
  [Parameter(Mandatory=$true)][string]$ZipPath,
  [Parameter(Mandatory=$true)][string]$LauncherPid
)
$ErrorActionPreference = 'Stop'
function Clean-PathArg([string]$p) {
  if ($p.StartsWith('\\?\UNC\')) { return '\\' + $p.Substring(8) }
  if ($p.StartsWith('\\?\')) { return $p.Substring(4) }
  return $p
}
$ExtractDir = Clean-PathArg $ExtractDir
$RuntimeDir = Clean-PathArg $RuntimeDir
$DllsDir = Clean-PathArg $DllsDir
$ExePath = Clean-PathArg $ExePath
$ZipPath = Clean-PathArg $ZipPath
$self = $PSCommandPath
$work = Split-Path -Parent $self
$log = Join-Path $work ("apply-{0}.log" -f $LauncherPid)
$backup = Join-Path $work ("backup-{0}" -f $LauncherPid)
$moved = @()
$createdDirs = @()
$backupFiles = @()
$createdFiles = @()
$preservedBots = Join-Path $backup 'preserve-tiltedPartyBots.json'
$extractServer = Join-Path $ExtractDir 'runtime\Server'
function Write-Log([string]$m) { try { Add-Content -LiteralPath $log -Value ((Get-Date).ToString('o') + ' ' + $m) -Encoding UTF8 } catch {} }
function Copy-Dir([string]$src,[string]$dst) {
  New-Item -ItemType Directory -Path $dst -Force | Out-Null
  foreach ($item in Get-ChildItem -LiteralPath $src -Force) {
    $to = Join-Path $dst $item.Name
    if ($item.PSIsContainer) { Copy-Dir $item.FullName $to }
    else { Copy-Item -LiteralPath $item.FullName -Destination $to -Force }
  }
}
function Backup-Existing([string]$target,[string]$relative) {
  if (Test-Path -LiteralPath $target -PathType Leaf) {
    $b = Join-Path $backup $relative
    $dir = Split-Path -Parent $b
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    Copy-Item -LiteralPath $target -Destination $b -Force
    $script:backupFiles += [pscustomobject]@{ Target=$target; Backup=$b }
  }
}
function Move-Aside([string]$src,[string]$name) {
  if (Test-Path -LiteralPath $src) {
    $dst = Join-Path $backup $name
    Move-Item -LiteralPath $src -Destination $dst -Force
    $script:moved += [pscustomobject]@{ Target=$src; Backup=$dst }
  } else {
    $script:createdDirs += $src
  }
}
function Copy-OnlyMissing([string]$src,[string]$dst) {
  New-Item -ItemType Directory -Path $dst -Force | Out-Null
  foreach ($item in Get-ChildItem -LiteralPath $src -Force) {
    $to = Join-Path $dst $item.Name
    if ($item.PSIsContainer) { Copy-OnlyMissing $item.FullName $to }
    elseif (-not (Test-Path -LiteralPath $to)) {
      $script:createdFiles += $to
      Copy-Item -LiteralPath $item.FullName -Destination $to -Force
    }
  }
}
function Copy-ServerSeed([string]$dst) {
  if (-not (Test-Path -LiteralPath $extractServer)) { return }
  New-Item -ItemType Directory -Path $dst -Force | Out-Null
  foreach ($item in Get-ChildItem -LiteralPath $extractServer -Force) {
    $to = Join-Path $dst $item.Name
    $rel = $item.FullName.Substring($extractServer.Length).TrimStart('\','/')
    if ($item.PSIsContainer) {
      if ($item.Name -ieq 'cosmetics' -or $item.Name -ieq 'challenge-data') { Copy-OnlyMissing $item.FullName $to }
      else {
        foreach ($sub in Get-ChildItem -LiteralPath $item.FullName -Recurse -File -Force) {
          $subRel = $sub.FullName.Substring($extractServer.Length).TrimStart('\','/')
          $subTo = Join-Path $dst $subRel
          $subDir = Split-Path -Parent $subTo
          if (-not (Test-Path -LiteralPath $subDir)) { New-Item -ItemType Directory -Path $subDir -Force | Out-Null }
          Backup-Existing $subTo ('Server\' + $subRel)
          if (-not (Test-Path -LiteralPath $subTo)) { $script:createdFiles += $subTo }
          Copy-Item -LiteralPath $sub.FullName -Destination $subTo -Force
        }
      }
    } else {
      if ($item.Name -ieq 'ltm-slots.json' -and (Test-Path -LiteralPath $to)) { Write-Log "preserving $to"; continue }
      Backup-Existing $to ('Server\' + $rel)
      if (-not (Test-Path -LiteralPath $to)) { $script:createdFiles += $to }
      Copy-Item -LiteralPath $item.FullName -Destination $to -Force
    }
  }
}
function Start-Launcher {
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path -Parent $ExePath) | Out-Null
}
try {
  $waitStart = Get-Date
  while (Get-Process -Id ([int]$LauncherPid) -ErrorAction SilentlyContinue) {
    if (((Get-Date) - $waitStart).TotalSeconds -ge 300) { break }
    Start-Sleep -Milliseconds 250
  }
  Start-Sleep -Milliseconds 1500
  $lockPath = Join-Path $work 'apply.lock'
  try {
    $lockStream = [System.IO.File]::Open($lockPath, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
  } catch {
    Write-Log 'another update is already applying; skipping'
    Remove-Item -LiteralPath $ExtractDir -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $self -Force -ErrorAction SilentlyContinue
    exit 0
  }
  if (Test-Path -LiteralPath $backup) { Remove-Item -LiteralPath $backup -Recurse -Force }
  New-Item -ItemType Directory -Path $backup -Force | Out-Null
  foreach ($required in @('Athena.exe','runtime','dlls')) {
    if (-not (Test-Path -LiteralPath (Join-Path $ExtractDir $required))) { throw "extracted bundle missing $required" }
  }
  New-Item -ItemType Directory -Path $RuntimeDir -Force | Out-Null
  $oldBots = Join-Path $RuntimeDir 'src\local\tiltedPartyBots.json'
  if (Test-Path -LiteralPath $oldBots) { Copy-Item -LiteralPath $oldBots -Destination $preservedBots -Force }
  foreach ($name in @('src','Matchmaker','node_modules','Dependencies')) {
    $source = Join-Path $ExtractDir "runtime\$name"
    $target = Join-Path $RuntimeDir $name
    if (-not (Test-Path -LiteralPath $source)) { throw "bundle missing runtime\$name" }
    Move-Aside $target ("runtime-$name")
    Copy-Dir $source $target
  }
  if (Test-Path -LiteralPath $preservedBots) {
    $newBotsDir = Join-Path $RuntimeDir 'src\local'
    New-Item -ItemType Directory -Path $newBotsDir -Force | Out-Null
    Copy-Item -LiteralPath $preservedBots -Destination (Join-Path $newBotsDir 'tiltedPartyBots.json') -Force
  }
  foreach ($name in @('package.json','package-lock.json')) {
    $srcFile = Join-Path $ExtractDir "runtime\$name"
    $tgt = Join-Path $RuntimeDir $name
    if (Test-Path -LiteralPath $srcFile) {
      Backup-Existing $tgt $name
      if (-not (Test-Path -LiteralPath $tgt)) { $script:createdFiles += $tgt }
      Copy-Item -LiteralPath $srcFile -Destination $tgt -Force
    }
  }
  Copy-ServerSeed (Join-Path $RuntimeDir 'Server')
  $dllParent = Split-Path -Parent $DllsDir
  if ($dllParent -and -not (Test-Path -LiteralPath $dllParent)) { New-Item -ItemType Directory -Path $dllParent -Force | Out-Null }
  Move-Aside $DllsDir 'dlls'
  Copy-Dir (Join-Path $ExtractDir 'dlls') $DllsDir
  Backup-Existing $ExePath 'Athena.exe'
  Copy-Item -LiteralPath (Join-Path $ExtractDir 'Athena.exe') -Destination $ExePath -Force
  Write-Log 'installed'
  Start-Launcher
  if ($lockStream) { try { $lockStream.Dispose() } catch {} }
  Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $ExtractDir -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $ZipPath -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $self -Force -ErrorAction SilentlyContinue
} catch {
  Write-Log ("failed: " + $_.Exception.Message)
  $rollbackOk = $true
  try {
    for ($i = $createdFiles.Count - 1; $i -ge 0; $i--) {
      $f = $createdFiles[$i]
      if (Test-Path -LiteralPath $f -PathType Leaf) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue }
    }
    for ($i = $createdDirs.Count - 1; $i -ge 0; $i--) {
      $d = $createdDirs[$i]
      if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    }
    for ($i = $backupFiles.Count - 1; $i -ge 0; $i--) {
      $b = $backupFiles[$i]
      if (Test-Path -LiteralPath $b.Backup) { Copy-Item -LiteralPath $b.Backup -Destination $b.Target -Force }
    }
    for ($i = $moved.Count - 1; $i -ge 0; $i--) {
      $m = $moved[$i]
      if (Test-Path -LiteralPath $m.Target) { Remove-Item -LiteralPath $m.Target -Recurse -Force -ErrorAction SilentlyContinue }
      if (Test-Path -LiteralPath $m.Backup) { Move-Item -LiteralPath $m.Backup -Destination $m.Target -Force }
    }
  } catch {
    $rollbackOk = $false
    Write-Log ("rollback failed: " + $_.Exception.Message)
  }
  if ($lockStream) { try { $lockStream.Dispose() } catch {} }
  Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
  if ($rollbackOk) {
    try { Start-Launcher } catch { Write-Log ("relaunch failed: " + $_.Exception.Message) }
  }
  Remove-Item -LiteralPath $ExtractDir -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $self -Force -ErrorAction SilentlyContinue
}
"#;

const APPLY_EXE_PS1: &str = r#"param(
  [Parameter(Mandatory=$true)][string]$Staged,
  [Parameter(Mandatory=$true)][string]$ExePath,
  [Parameter(Mandatory=$true)][string]$LauncherPid
)
$ErrorActionPreference = 'Stop'
function Clean-PathArg([string]$p) {
  if ($p.StartsWith('\\?\UNC\')) { return '\\' + $p.Substring(8) }
  if ($p.StartsWith('\\?\')) { return $p.Substring(4) }
  return $p
}
$Staged = Clean-PathArg $Staged
$ExePath = Clean-PathArg $ExePath
$self = $PSCommandPath
$work = Split-Path -Parent $self
$backup = Join-Path $work ("backup-exe-{0}.bin" -f $LauncherPid)
try {
  $waitStart = Get-Date
  while (Get-Process -Id ([int]$LauncherPid) -ErrorAction SilentlyContinue) {
    if (((Get-Date) - $waitStart).TotalSeconds -ge 300) { break }
    Start-Sleep -Milliseconds 250
  }
  Start-Sleep -Milliseconds 1200
  $lockPath = Join-Path $work 'apply.lock'
  try {
    $lockStream = [System.IO.File]::Open($lockPath, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
  } catch {
    Remove-Item -LiteralPath $Staged -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $self -Force -ErrorAction SilentlyContinue
    exit 0
  }
  if (Test-Path -LiteralPath $ExePath) { Copy-Item -LiteralPath $ExePath -Destination $backup -Force }
  Copy-Item -LiteralPath $Staged -Destination $ExePath -Force
  Remove-Item -LiteralPath $Staged -Force -ErrorAction SilentlyContinue
  Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path -Parent $ExePath) | Out-Null
  if ($lockStream) { try { $lockStream.Dispose() } catch {} }
  Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
} catch {
  if (Test-Path -LiteralPath $backup) {
    try { Copy-Item -LiteralPath $backup -Destination $ExePath -Force } catch {}
  }
  try { Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path -Parent $ExePath) | Out-Null } catch {}
  if ($lockStream) { try { $lockStream.Dispose() } catch {} }
  Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
}
Remove-Item -LiteralPath $self -Force -ErrorAction SilentlyContinue
"#;

fn powershell_exe() -> PathBuf {
    let bundled = PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
    if bundled.is_file() { bundled } else { PathBuf::from("powershell.exe") }
}

fn install_bundle_update(app: &AppHandle, build: u32, zip: &Path) -> Result<(), String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().clone();
    let exe_raw = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = strip_verbatim_prefix(&exe_raw.to_string_lossy());
    let exe_path = PathBuf::from(&exe);
    let exe_dir = exe_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let pid = std::process::id();
    let dir = updates_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("update install: {e}"))?;
    let extract_dir = dir.join(format!("install-{build}-{pid}"));
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).map_err(|e| format!("update install: {e}"))?;
    let tar = if Path::new(r"C:\Windows\System32\tar.exe").is_file() {
        PathBuf::from(r"C:\Windows\System32\tar.exe")
    } else {
        PathBuf::from("tar")
    };
    let status = Command::new(&tar)
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(&extract_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("update install: could not run tar: {e}"))?;
    let required = ["Athena.exe", "dlls", "runtime"];
    let missing = !status.success() || required.iter().any(|n| !extract_dir.join(n).exists());
    if missing {
        let _ = fs::remove_dir_all(&extract_dir);
        return Err("update install: could not extract release bundle".into());
    }
    let runtime_target = if cfg.runtime_dir.trim().is_empty() {
        exe_dir.join("runtime")
    } else {
        clean_path(PathBuf::from(&cfg.runtime_dir))
    };
    let dlls_target = clean_path(resolve_dlls_dir(&cfg).unwrap_or_else(|| exe_dir.join("dlls")));
    fs::create_dir_all(&runtime_target).map_err(|e| format!("update install: {e}"))?;
    fs::create_dir_all(&dlls_target).map_err(|e| format!("update install: {e}"))?;
    let script = dir.join(format!("apply-{pid}.ps1"));
    fs::write(&script, APPLY_BUNDLE_PS1).map_err(|e| format!("update install: {e}"))?;
    Command::new(powershell_exe())
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-File")
        .arg(&script)
        .arg(&extract_dir)
        .arg(&runtime_target)
        .arg(&dlls_target)
        .arg(&exe)
        .arg(zip)
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("update install: {e}"))?;
    log_line(app, format!("update: installing bundle build {build}, restarting"));
    Ok(())
}

fn install_exe_update(app: &AppHandle, build: u32, staged: &Path) -> Result<(), String> {
    let exe_raw = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = strip_verbatim_prefix(&exe_raw.to_string_lossy());
    let pid = std::process::id();
    let dir = updates_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("update install: {e}"))?;
    let script = dir.join(format!("apply-{pid}.ps1"));
    fs::write(&script, APPLY_EXE_PS1).map_err(|e| format!("update install: {e}"))?;
    Command::new(powershell_exe())
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-File")
        .arg(&script)
        .arg(staged)
        .arg(&exe)
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("update install: {e}"))?;
    log_line(app, format!("update: installing build {build}, restarting"));
    Ok(())
}

#[tauri::command]
async fn update_install(app: AppHandle, build: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bundle = staged_bundle_path(build);
        if bundle.is_file() {
            return install_bundle_update(&app, build, &bundle);
        }
        let staged = staged_update_path(build);
        if !staged.is_file() {
            return Err("update is not downloaded yet".into());
        }
        install_exe_update(&app, build, &staged)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?
}

fn main() {
    // Single instance: if another launcher holds the port, exit quietly.
    let Some(instance) = acquire_instance() else { return };
    let config = load_config();
    // Headless test hook: `Athena.exe --launch <username>` runs the launch flow and exits.
    let headless_user = std::env::args().skip_while(|a| a != "--launch").nth(1);
    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(config),
            children: Mutex::new(Vec::new()),
            _instance: Mutex::new(Some(instance)),
        })
        .setup(move |app| {
            // Ask DWM to round the window corners (Windows 11 native radius) so the OS
            // shadow/frame follows the CSS-clipped corners instead of showing a faint
            // square edge around the transparent window.
            #[cfg(windows)]
            if let Some(w) = app.get_webview_window("main") {
                if let Ok(hwnd) = w.hwnd() {
                    #[link(name = "dwmapi")]
                    extern "system" {
                        fn DwmSetWindowAttribute(hwnd: *mut std::ffi::c_void, attr: u32, value: *const std::ffi::c_void, size: u32) -> i32;
                    }
                    let pref: u32 = 2; // DWMWCP_ROUND
                    unsafe {
                        DwmSetWindowAttribute(hwnd.0 as *mut _, 33, &pref as *const u32 as *const _, std::mem::size_of::<u32>() as u32);
                    }
                }
            }
            if let Some(user) = headless_user {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let res = run_launch(&handle, user);
                    match res {
                        Ok(logs) => {
                            eprintln!("[athena] launch ok, logs: {logs}");
                            // Keep the stack alive until the player's game exits.
                            let state = handle.state::<AppState>();
                            loop {
                                std::thread::sleep(Duration::from_millis(1000));
                                let mut ch = state.children.lock().unwrap();
                                ch.retain_mut(|(name, c)| match c.try_wait() {
                                    Ok(Some(code)) => {
                                        eprintln!("[athena] {name} exited ({code})");
                                        false
                                    }
                                    _ => true,
                                });
                                let game_alive = ch.iter().any(|(n, _)| n == "game");
                                if !game_alive {
                                    break;
                                }
                            }
                        }
                        Err(e) => eprintln!("[athena] launch failed: {e}"),
                    }
                    stop_children(&handle.state::<AppState>());
                    std::process::exit(0);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config_get,
            config_set,
            set_ltm_override,
            builds,
            pick_build_dir,
            validate_build,
            open_url,
            players,
            start_services,
            create_player,
            rename_player,
            delete_player,
            unlockall_status,
            unlockall_set,
            extras_set,
            player_stats,
            update_check,
            update_install,
            launch,
            stop_all,
            status
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app_handle.state::<AppState>();
                stop_children(&state);
            }
        });
}
