# Athena — agents.md

Open-source frontend ("Athena") for bot play in old Fortnite builds (Chapter 1 / Chapter 2
seasons). Athena is a Tauri/Rust launcher driving the Syndicate backend + Erbium/Cobalt
game-side DLLs. This file is the single source of truth: architecture, build/deploy workflow,
design process, findings, known issues, roadmap, constraints, collaboration rules.

---

## 1. Goal and context

- **Athena** = own launcher frontend + Rust orchestration over the existing stack. Built
  collaboratively; the constraint is time, not skill.
- **Decision (settled):** Athena = Tauri/Rust launcher driving the **Syndicate backend** + the
  local `Erbium.dll` / `cobalt.dll` / Syndicate client mods. No external launcher exe, no exe
  patching, no relay. Modern target: **all Chapter 1 / 2 builds**, no hardcoded 10.40 offset
  fallbacks (owner, m00099-era; confirmed when auditing ErbiumClient).
- **Open-source project** — keep GPL-3.0 upstream licenses and notices intact (Lawin/Erbium are
  GPL-3.0; Cobalt is BSD-3-Clause).

## 2. Repo layout (current)

```
project-icicle/
  AGENTS.md
  src/
    launcher/              Rust/Tauri v2 app (package `athena`)
      src/main.rs          ~2,000-line single file: config, inject module, process
                           supervision, launch flow, host recycle, Tauri commands
      tauri.conf.json      window 980x660, resizable:false, decorations:false,
                           transparent:true, withGlobalTauri, frontendDist ../frontend
      build.rs, capabilities/, icons/, Cargo.toml
    frontend/              plain HTML/CSS/JS, no bundler; embedded at build time
      index.html / app.js / styles.css / assets/
    cobalt/                Cobalt source (git checkout; Cobalt.sln, Cobalt/Cobalt.vcxproj)
    erbium/                upstream plooshi/Erbium source copy (reference only; build
                           from the merged tree below)
    syndicate/             Syndicate Classic + components copy
      SyndicateClassic/
        backend/           node backend (`src/index.js`, Routes/launcher.js,
                           Utils/syndicateCareerCore.js, Matchmaker/, Server/ seed data)
        game-server/
          Erbium/          CANONICAL merged Erbium source (build this)
          ErbiumClient/    SyndicateClient.vcxproj -> SyndicateClient.dll
          SyndicateStudio/ SyndicateStudio.vcxproj -> SyndicateStudio.dll
        build-scripts/     upstream scripts (build-erbium.ps1 etc.)
      ServerAndConsole/    Legacy `10.40.vcxproj` -> SyndicateConsoleRecovery.dll /
                           Syndicate1040.dll; includes SyndicatePadAssist.vcxproj
      SyndicateMenu/       SyndicateMenu.vcxproj -> SyndicateMenu.dll
  runtime/                 local dev runtime (gitignored): built from backend/ source +
                           node_modules, bundled Node/MongoDB, Server state/lockers/Database,
                           tokens.json, jwt.secret.
  dev/
    Athena.exe             deployed launcher binary (copied from src/launcher/target)
    dlls/                  runtime DLLs injected by the launcher (source of truth for run)
    build/<module>/{int,out}  MSBuild intermediates/outputs + <module>.log
    scratch.md             owner to-do (see §9)
  scripts/                 dev screenshots, cu.py, db*.cjs, fav.cjs
```

Runtime paths outside the repo (defaults in `Config`):

- `%APPDATA%\Athena\config.json` — config.
- `%APPDATA%\Athena\Logs\launcher.log` — launcher log (also emitted to the UI `log` event).
  Per-child stdio: `game-stdout.log`, `host-stdout.log`, `backend-stdout.log`,
  `matchmaker-stdout.log`, `mongod-stdout.log`. Per-session dirs: `Logs\<unix>-<hex>/` with
  `host.log` / `host-<N>.log`, `client.log`.
- `<project>\runtime` — local dev backend runtime (`runtime_dir`); mongod dbpath
  `<project>\runtime\Server\Database`. In a release bundle the layout is
  `Athena.exe` + `dlls/` + `runtime/` in one folder.
- `C:\Users\James\Games` — builds dir; `Fortnite-<version>\...` folders (1.8.2 and 10.40 on disk).
- `Runtime\Server\` — launcher↔backend↔host state: `active-build.json`, `ready.pid`,
  `restart.request`, `server.json`, `locker\`.

## 3. Architecture

### 3.1 Frontend (`src/frontend/`)

- Plain HTML/CSS/JS, no bundler. `app.js` talks to Rust via `window.__TAURI__.core.invoke` and
  `window.__TAURI__.event.listen`, with a built-in `mock` for opening in a browser.
- **Important:** Tauri embeds `../frontend` into the exe at build time (brotli). Frontend edits
  only take effect after `cargo build --release` + redeploy of `dev/Athena.exe`.
- **Panes** (rail buttons `data-pane`): `play`, `library`, `statistics`, `profiles`, `settings`.
  Dialogs: `consoleDlg` (sheet), `newPlayerDlg`, `avatarDlg`, `deletePlayerDlg`.
- **Play**: keyart stage, season chip (`Chapter 1 Season X (10.40)`, auto-width pill),
  title lines, Play/Stop button, Console button, profiles aside, status line.
- **Library**: `SEASONS` catalog in `app.js` — C1 entries P (1.7.2) through X (10.40) and C2
  entries S1 (11.00) through S8 (18.40), each with chapter, name, version, dates, tagline, title,
  desc, keyart (`assets/keyart-ch2sN.png`), rebootfn download URL. C2 descriptions/taglines come
  from the Syndicate launcher's `SeasonCatalog.cs`; keyart is official Epic art (wikis).
  Canvas pill carousel: windowed to 5 visible pills, arrow scrolling, wraps around (render copies
  follow scroll position — fixed `repBase` bug), selecting persists `selected_build`.
  Detail actions: installed → **Select build** + Find build; not installed → Download + Find build.
  Download opens the rebootfn URL in the browser (`open_url`, allowlisted to
  `https://builds.rebootfn.org/`); in-app download manager deferred. Find build → native
  `IFileDialog` folder picker (`pick_build_dir`) → `validate_build` (FortniteGame + Engine dirs +
  exe; version from `Fortnite-<version>` ancestor) → stored in localStorage `athena.buildPaths`
  and config `build_paths`. Installed state derives from the `builds` command. A `libProgress`
  bar exists for the future download manager.
- **Season theming**: `extractAccent()` samples the season keyart canvas → HSL → CSS `--accent`
  animated (`animateAccent`); chip/title/rail/button/borders follow accent. Selected player card
  border + avatar ring and the console icon terminal stroke use `var(--accent)`.
- **Statistics**: wins bar (Wins / Top 3/5/10 / Top 6/12/25 / Total Matches); 3×2 grid
  (Win %, Wins, K/D, Deaths, Kills, Playtime); By mode panel (Solo/Duo/Squad × Matches, Wins,
  Deaths, Kills, Win rate, K/D; auto-height, starts y=395; grid 161..381). Data from
  `player_stats`; no backend → dashes.
- **Profiles**: split editor — list + detail (avatar, name, progression mode segmented
  unlock all / progression, Edit profile, playtime/sessions/kills). Avatars: `AVATAR_POOL`
  of 10 in `assets/avatars/`, chosen in `avatarDlg`, stored in localStorage `athena.avatars`;
  avatars are a frontend-only mechanism (not a backend field).
- **Settings**: tabs Gameplay / Launcher / Mods / Advanced. Gameplay: difficulty
  (bot/easy/medium/hard/variety/zerobuild + descriptions), Number of bots, Bot names (textarea,
  saved to localStorage `athena.botNames`), Edit on release (config `edit_on_release`),
  Reset on release, FOV range + numeric input. Launcher: V-Bucks overload, Free Shop,
  Performance mode. Mods: Building (Edit on release, Reset on release, Turbo build), Movement
  (Sprint by default, Auto run + bind select). Advanced: paths (runtime_dir, users_dir, game_dir,
  logs_dir, node_exe) + ports (mongo · backend · matchmaker · xmpp).
  `localCfg` fields (resetOnRelease, turboBuild, sprintDefault, autoRun, autoRunBind,
  vbucksOverload, freeShop, performanceMode, fov) are currently frontend-only/unwired — only
  `edit_on_release`, paths/ports, difficulty, bots and build paths reach config.
- Window chrome: rail (4+1 icons, sliding `.rail-thumb`), topbar drag strip (22px), minimise and
  close (no maximise — window is fixed size). DWM corner radius set in Rust (`DWMWCP_ROUND`).
  GlazeWM config (`~/.glzr/glazewm/config.yaml`) ignores the `Athena` process (no border/tiling).
- CSS conventions: uniform rounded corners; ghost buttons use the same inset border
  `rgba(255,255,255,.16)` as pills/segmented/switches; danger-button convention for destructive
  actions; `[hidden]{display:none!important}` guard.

### 3.2 Launcher (`src/launcher/src/main.rs`)

- Single instance: binds `127.0.0.1:49731`; second instance exits.
- Headless test hook: `Athena.exe --launch <username>` runs the launch flow and exits when the
  game exits.
- Tauri commands: `config_get`, `config_set`, `builds`, `pick_build_dir`, `validate_build`,
  `open_url`, `players`, `start_services`, `create_player`, `delete_player`, `player_stats`,
  `update_check`, `update_install`, `launch`, `stop_all`, `status`.
- Config fields (`Config`, `%APPDATA%\Athena\config.json`): `runtime_dir`, `game_dir`,
  `node_exe`, `users_dir`, `logs_dir`, `mongo_port` (27028), `backend_port` (3551),
  `matchmaker_port` (6969), `xmpp_port` (70), `difficulty` ("mixed"), `bots_min`/`bots_max` (99),
  `edit_on_release` (true), `dlls_dir`, `builds_dir` (`C:\Users\James\Games`),
  `selected_build` ("10.40"), `build_paths` (`HashMap<version, path>`), `auto_update` (true).
- `builds` scans `builds_dir/Fortnite-*`, `build_paths` keys, and the `Fortnite-*` segment in
  `game_dir`. `resolve_build_root` checks `build_paths`, then `builds_dir/Fortnite-<version>`
  (recursive find), then `game_dir`. `main_season_for_version()`: 1.7.x → "0" (pre-season), else
  major version — passed as `MAIN_SEASON` env at backend spawn only (changing build while the
  backend is running does not re-env it).
- **Auto-updater** (Launcher settings > Updates, `auto_update` default on): `update_check`
  queries the newest prerelease, prefers the `Athena.zip` bundle (falls back to `Athena.exe` for
  older releases), verifies size, SHA-256 and ZIP/PE header, and stages it under
  `%APPDATA%\Athena\updates\Athena-<build>.zip`. `update_install` is async (blocking work runs
  in `spawn_blocking`), extracts with Windows `tar.exe`, then a detached PowerShell script
  (`apply-<pid>.ps1`, paths passed as argv so `%`/spaces in usernames are safe) waits for the
  launcher to exit and replaces `src`, `Matchmaker`, `node_modules`, `Dependencies`, `dlls` and
  `Athena.exe` (stale files are removed), while merging `Server/` seed data non-destructively:
  `Server/ltm-slots.json` is kept when present, `Server/cosmetics` and `Server/challenge-data`
  only receive missing files, and player data (`Server/Database`, `Server/UserData`, `locker`,
  `tokens.json`, `jwt.secret`, `src/local/tiltedPartyBots.json`) is preserved. Failures roll back
  the old runtime/DLLs/exe before relaunching and log to `apply-<pid>.log`. Exe-only fallback
  stays for old releases.
- **Bundled Node/MongoDB**: `resolve_node_exe` prefers `runtime/Dependencies/Node/node.exe` next
  to the exe/config runtime; `find_mongod` already prefers `runtime/Dependencies/MongoDB/`.
- **HTTP to the Syndicate backend is always in Rust** (`reqwest` blocking, `no_proxy`) — the
  backend 403s any `/launcher/*` request carrying an `Origin` header. Never call `/launcher/*`
  from the webview.
- Child stdio: all children spawn `CREATE_NO_WINDOW` with stdout/stderr redirected to
  `Logs\<name>-stdout.log` and stdin null (so crashes have logs; node/backend reasons visible).
- `stop_all` / launch failure / game exit kills every child the launcher started (mongod =
  external process killed by pid/named handling in `stop_children`/`kill_named`).

#### Launch flow (`run_launch` → `run_launch_once`)

`run_launch` retries once if the client aborts login (`LOGIN_ABORTED = "Fortnite aborted the local
login"`), waiting for port 7777 to close before a fresh exchange-code attempt.

1. Resolve build version/path (`selected_version`, `resolve_build_root`), log
   `build: <version> at <path> (MAIN_SEASON <n>)`; set `cfg.game_dir`.
2. `ensure_services`: `mongod` 27028 (`Runtime\Dependencies\MongoDB\mongod.exe`), `node src/index.js`
   backend on 3551 (env `PORT=3551 XMPP_PORT=70 MONGO_URI=mongodb://127.0.0.1:27028/project_tilted
   MATCHMAKER_IP=127.0.0.1:6969 GAMESERVER_IP=127.0.0.1:7777 MAIN_SEASON=<n> EVENT_TYPE=Arena
   BACKEND_NAME=Syndicate` + loopback `NO_PROXY`; proxies removed; legacy Discord-auth env unset),
   `node Matchmaker/index.js` on 6969. Starting only happens for ports not already listening.
3. `POST /launcher/quick {username, remember:true}` → session `token` (creates new player);
   `POST /launcher/exchange` (Bearer token) → `{code}`.
4. Writes `Runtime\Server\active-build.json {Build: version}`, removes stale `ready.pid`.
5. Resolve `dlls` dir (`resolve_dlls_dir`: `dev\dlls` next to exe, or `cfg.dlls_dir`). Requires
   `Erbium.dll`, `cobalt.dll`, `SyndicateClient.dll`, `SyndicatePadAssist.dll`. Pre-reads
   `cobalt.dll` to warm Defender before the client race.
6. **Host (`start_host`)**: headless `FortniteClient-Win64-Shipping.exe` spawns
   `CREATE_SUSPENDED`, `hide_windows_thread(pid,false)` armed, then `NtResumeProcess`. Args:
   `-epicapp=Fortnite -epicenv=Prod -epiclocale=en-us -epicportal -nullrhi -nosound -nosplash
   -NoMovie -FORCELOGFLUSH -nothreadtimeout -NoHangDetection
   -ini:Engine:[Core.System]:HangDuration=0 -LogCmds=... -nobe -fromfl=eac -fltoken=<FLTOKEN>
   -caldera=<CALDERA> -SyndicateDifficulty -SyndicateBotsMin/Max -abslog=<host.log>
   -SyndicateServerRun=<hex32> -UserDir`. Env: `TILTED_PLAYLIST=solo`, `TILTED_BOT_COUNT`,
   `TILTED_BOT_SKILL`, `TILTED_SERVER_READY_FILE`, `TILTED_SERVER_LOG`, `TILTED_TICK_RATE`
   (60 if ≤30 bots else 30), `TILTED_SERVER_PORT=7777`, `SYNDICATE_SERVER_RUNTIME`,
   `SYNDICATE_LOCKER_DIR`. Writes `Server/server.json` (Mode solo, Build 10.40 hardcoded there,
   Skill, Port, Ready). Waits in host log for `Bringing World /Game/Maps/Frontend.Frontend up for
   play`, settles until LogStreaming/ActivateLevel quiet 3s and frames ticking (blocking loop
   capped 45s / 120s emergency), injects `Erbium.dll`, then waits until `ready.pid` contains the
   host pid (300s timeout) and logs `host: island ready after Xs`.
7. **Client**: `FortniteClient-Win64-Shipping.exe -epicapp=Fortnite -epicenv=Prod -epiclocale=en-us
   -epicportal -game -AUTH_TYPE=exchangecode -AUTH_LOGIN=unused -AUTH_PASSWORD=<code>
   -skippatchcheck -USEALLAVAILABLECORES -nosplash` + EAC args + `-abslog=<client.log>` +
   `-UserDir=<users_dir>` (+ `-SyndicateEditOnRelease=1` if configured). Spawned
   `CREATE_SUSPENDED`. **Cobalt injection**: `inject_suspended` (local `LoadLibraryW` address is
   valid in the target — system DLLs share one ASLR base per boot), wait for
   `%TEMP%\athena-cobalt-ready-<pid>.txt` (cobalt writes it right after the curl hook installs;
   45s cap), `NtResumeProcess`, hide console windows. Then inject early client mods
   (`SyndicateClient.dll`, `SyndicatePadAssist.dll`), wait for engine-init total-time line AND
   `[UOnlineAccountCommon::ContinueLoggingIn] ... (Completed)` (150s cap; break on
   `[UOnlineAccountCommon::AbortLoggingIn]` → abort/retry). Then late mods if present:
   `console.dll`, `SyndicateConsoleRecovery.dll`, `SyndicateMenu.dll`. `ATHENA_SKIP_MODS` env
   (comma-separated) skips named client mods for bisecting; cobalt is never skippable.
8. **`watch_session` thread**: tails the client log for `/Game/Athena/Maps/Athena_Terrain`
   (match entered) and `Browse: /Game/Maps/Frontend?closed` (back at lobby), plus
   `Server/restart.request` (`<pid> <reason>`: left / eliminated / win). On match end or host
   death: delay (left 1s, eliminated 5s, win 10s, other 1.5s), `kill_named(host)`, wait port 7777
   free, `start_host` up to 3 attempts → `next match ready (press Ready in Fortnite)`. Ignores a
   stale `restart.request` within 20s of match start. On game exit, stops all children.

`find_log` locates a process's real log either at the requested `-abslog` path or by scanning
`%LOCALAPPDATA%\FortniteGame\Saved\Logs\FortniteGame*.log` for a unique command-line marker
(10.40 sometimes ignores `-abslog`).

### 3.3 Game-side DLLs (`dev/dlls/`)

- `cobalt.dll` (from `src/cobalt`) — SSL/curl redirect hook; timing log `%TEMP%\cobalt-timing.log`
  (`main-start`, `curl-hook-done`, `event-signalled`, `init-done`); writes ready file after hook
  install. Under Athena its console is hidden (`CREATE_NO_WINDOW`, stdout redirected) — use the
  timing/ready files, never expect stdout.
- `Erbium.dll` — game server logic injected into the headless host (from merged
  `src/syndicate/SyndicateClassic/game-server/Erbium/`).
- `SyndicateClient.dll` (ErbiumClient) — client mod: edit/reset on release, settings save
  (`FastSettingsSaveTick`, gated by `settings-save-on.txt`, hardcoded 10.40 offsets — see §7),
  shared state PadAssist reads.
- `SyndicatePadAssist.dll` — controller-side edit/turbo input handling (reads shared state).
- `SyndicateConsoleRecovery.dll` + `SyndicateMenu.dll` — both required: pulling either causes the
  `NotificationMessage_UnsafeEnvironment_BodyMissingLauncher` ForceLogout dialog on Ready.
- `Syndicate1040.dll`, `SyndicateStudio.dll`, optional `console.dll`.

## 4. Build & deploy workflow

- **Launcher**: `cd src/launcher && cargo build --release` → `target/release/athena.exe`; kill
  `Athena.exe`, copy over `dev/Athena.exe`, start it. Frontend is embedded at build time.
  MSVC BuildTools 2022 present; VS MSBuild at
  `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe`.
- **Release bundle**: `.github/scripts/package-release.ps1` assembles `Athena.zip` containing
  `Athena.exe`, `dlls/` (all game/client DLLs), and `runtime/` (repo backend + Matchmaker +
  seed `Server` + `npm ci` `node_modules` + bundled `node.exe` + only `mongod.exe`/required DLLs/
  licenses). CI (`.github/workflows/release.yml`) builds the launcher + all C++ DLLs with MSBuild
  (restoring the `Detours` NuGet package for Cobalt), downloads MongoDB 8.3.11 with SHA-256
  verification (the archive lacks the VC runtime DLLs, so CI falls back to the runner's System32
  copies), runs the script (fast .NET zip), and publishes `Athena.exe`, `Athena.exe.sha256`,
  `Athena.zip`, `Athena.zip.sha256` on each `prerelease-<run_number>`. It also runs on pull
  requests (building without publishing). Local test:
  `pwsh .github/scripts/package-release.ps1 -DistDir dist -DllsDir dev/dlls -ExePath dev/Athena.exe -MongoDir runtime/Dependencies/MongoDB -NodeExe "C:\Program Files\nodejs\node.exe"`.
- **DLLs** (MSBuild Release x64, `OutDir=dev/build/<module>/out`, `IntDir=dev/build/<module>/int`,
  logs in `dev/build/<module>.log`, copy outputs into `dev/dlls/`):
  - Erbium: `src/syndicate/SyndicateClassic/game-server/Erbium/Erbium.vcxproj` (merged tree is
    canonical; `src/erbium/` is an upstream reference copy — keep only in sync).
  - Client mods: `game-server/ErbiumClient/SyndicateClient.vcxproj`;
    `SyndicateMenu/SyndicateMenu.vcxproj`; `ServerAndConsole/10.40.vcxproj`
    (SyndicateConsoleRecovery / Syndicate1040); `SyndicatePadAssist.vcxproj`;
    `game-server/SyndicateStudio/SyndicateStudio.vcxproj`.
  - Cobalt: `src/cobalt/Cobalt.sln` (Release x64) → `cobalt.dll`.
- **Runtime patches**: the live dev backend is `<project>\runtime` (gitignored); the repository
  copy `src/syndicate/SyndicateClassic/backend/src` is the source of truth packaged into the release
  bundle (one `syndicate*` tree, no duplicate `tilted*` modules). It includes the keep-alive patch
  (`src/index.js` `httpServer.keepAliveTimeout = 120000;
  httpServer.headersTimeout = 121000;` — fixes 5s Node keep-alive closing pooled libcurl
  connections → `ECONNRESET` on `profileToken/verify` → stuck QoS). Keep the live runtime and repo
  copy in sync when touching backend code, and run `node --test src/Utils/telemetry/test/*.test.js
  src/Utils/test/syndicate*.test.js` from the backend folder before pushing.
- **Runtime test**: `dev/Athena.exe --launch <username>` headless. Logs at
  `%APPDATA%\Athena\Logs\launcher.log`; session logs under `Logs\<stamp>\`.
- **Bisect env**: `ATHENA_SKIP_MODS=SyndicateClient.dll,SyndicateMenu.dll` etc.
- **GitHub workflow**: `dev` is the default integration branch; `main` is shared and protected
  (no direct pushes).
  - **All new pull requests target `dev` first.** Branch from `origin/dev` as
    `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `refactor/<slug>` or `chore/<slug>`; keep the
    branch short-lived and focused on one logical change, and don't bundle unrelated fixes.
  - **Each bug fix or major change/feature gets its own PR.** Open it against `dev` unless the
    owner asks for a different base (for example a stacked branch).
  - Commit subject: short imperative sentence (<=72 chars), no "wip"/"fix stuff"; put the why in
    the body when useful. Rebase/fixup local commits before pushing a shared branch; never
    rewrite `main` history or force-push a branch someone else is using without coordinating.
  - Open a pull request for every change (draft for work-in-progress); include what changed, why,
    and how it was tested. Keep PRs small; link issues; request review from an owner/collaborator.
  - Merge only after approval and green checks (when CI exists); resolve review comments, then
    squash-merge (or owner's chosen strategy) and delete the branch afterwards.
  - Before pushing/merging: `git fetch origin`, rebase onto `origin/dev`, rebuild/test affected
    components, and check `git diff` for unrelated changes. Never commit ignored/generated files
    (`runtime/`, `dev/`, `target/`, logs, local config, secrets).
  - AI agents follow the same rules: work on a branch, open/update a PR into `dev`, don't push or
    force-push `main` or `dev`, don't delete another collaborator's branch, and report the
    branch/PR in the final note.
  - End every PR description and every comment with a horizontal rule and an italicised sentence
    `Generated by {harness} using {slug}` (e.g. `Generated by pi 1.12.0 using deepseek-v4.1-flash`).
  - **OpenCode automation**: `.github/workflows/opencode-review.yml` reviews every same-repo PR
    when it is opened, reopened, marked ready, or updated with commits; `.github/workflows/opencode-issue.yml`
    investigates every newly opened issue and comments its findings. `.github/workflows/opencode-command.yml`
    automatically responds to new PR/issue comments from owners, members and collaborators
    (including `/oc` or `/opencode`; remaining text is treated as the instruction). All run
    `opencode run` with `opencode-go/deepseek-v4.1-flash` (pinned CLI 2.6.7), require the
    `OPENCODE_API_KEY` repository secret, and activate from the default branch (`dev`). The CI
    agent is read-only: shell, edit, network and outside-workspace access are denied. Do not
    remove those rules or let project config override them.
  - Every merge/push to `main` triggers `.github/workflows/release.yml` and publishes the next
    `prerelease-<run_number>` (exe + full bundle); only promote `dev` to `main` when it is ready
    for testers.

## 5. Design / prototyping workflow

- **Prototype UI changes in Penpot first** (owner m01440): layout/visual changes are mocked on the
  `v2 design` Penpot page and owner-verified before being implemented in `src/frontend/`.
  Penpot MCP tools (`mcp__penpot__*`) are used to inspect/edit boards; export boards to images to
  compare with the app.
- Boards follow the launcher shell: `v2 / play`, `v2 / library`, `v2 / statistics`,
  `v2 / profiles`, `v2 / settings` (gameplay/launcher/mods/advanced pages), states board, variant
  rows kept below (library button prototypes; archive of rejected profile layouts etc.).
- Style conventions live in the user's annotations: radius consistent everywhere; cut-off content
  gets a scrollbar; panes have equal top/bottom padding; no protrusions over the dim scrim edge;
  danger buttons distinct; no "Cancel" in picker dialogs; modal behaviour mirrors the app.
- Stats/Profiles/Settings boards are synced to the current frontend; when a board changes, update
  both Penpot and `src/frontend/`, then rebuild.

## 6. Investigation findings (Syndicate backend & stack)

### 6.1 The backend is complete and reusable

- `src/Routes/launcher.js` `/launcher/*` routes: `resume`, `players`, `quick`, `players/rename`,
  `players/delete`, `import-legacy`, `register`, `login`, `reset-password`, `logout`, `exchange`,
  `travel/finish`, `redeem`, `stats`, `achievements`, `achievements/claim`, `menu`, `level`,
  `unlockall/status`, `unlockall/set`, `extras/set`, plus `import`, `hidedefaults/*`,
  `hideumbers/*`, `stwhero/*`, `stwskins/*`, `passes/{catalog,purchase}`,
  `shop/{catalog,purchase}`, `lawin`, `reset`.
- `POST /launcher/stats` (launcher.js:304): Bearer session → reads
  `profiles.athena.stats.attributes.tilted_career` (modes solo/duo/squad), returns
  `{username, modes:{solo,duo,squad,{matches,wins,kills,deaths,seconds,score,top,topWide}}, total}`.
  Career written by `Utils/syndicateCareerCore.js`; `deaths` increments once per non-win match
  (place ≥ 2).
- `POST /launcher/achievements` → achievement progress + `vbucks` (currency:mtx items in
  `common_core`); `achievements/claim` pays into the wallet under account lock.
- `POST /launcher/level {season}` → `{season, level, xp, xpToNext, tier}`; seasons 0/1 show the
  active season; seasons 2..12 supported.
- `POST /launcher/menu {active}` → `syndicate_menu_active` (stops menu matches counting toward
  achievements).
- The backend has an uncaughtException/unhandledRejection guard and own log file
  (`syndicateConsoleLog`).
- `Fortnite.js` is the game-facing route (`/fortnite/api/game/v2/profile/*`: QueryProfile, locker
  slot ops, purchases, quest rewards, STW hero equipping). Athena only drives `/launcher/*`.

### 6.2 Settings split — launch args vs backend

- Launch-arg settings: difficulty, bots min/max, edit-on-release, FOV (client-side, not backend).
- Backend extras: `/launcher/extras/set` handles exactly two switches — `vbuckOverload` and
  `freeShop` (stored as legacy boolean attributes on `profiles.common_core.stats.attributes`).
- The three legacy gameplay toggles (New healing mechanics / Double Pump / Glider Redeploy) are
  not in the backend, have no launch arg, and were dead UI — **dropped** (decision: never ship
  dead toggles; revisit only if a build actually implements them).

### 6.3 Discord auth

- No Discord auth whatsoever (owner m00099): backend-level bypass via the legacy auth env unset;
  Athena is its own launcher so no TesterGate, no relay, no UI/gate.

### 6.4 Avatars

- No typed backend avatar field (profile schema opaque). Avatar is a frontend file mechanism;
  currently implemented in the app as a picker over `assets/avatars/*.png` stored in
  localStorage (`athena.avatars`). The game-side write path (UserDir) was not needed/confirmed;
  treat as frontend-only until proven otherwise.

### 6.5 Upstream stack map + licensing

| Project | What it is | License | Local |
|---|---|---|---|
| **LawinServer** (Lawin0129/LawinServer) | JS SP Fortnite backend (BR+STW) | GPL-3.0 | `Runtime/backend/LawinServerSource` |
| **Erbium** (plooshi/Erbium) | C++ universal gameserver | GPL-3.0 | `src/erbium`, `src/syndicate/.../game-server/Erbium` |
| **Cobalt** (Milxnor/Cobalt) | C++ universal SSL bypass | BSD-3-Clause | `src/cobalt` |
| **Sinum** (projectnovafn/Sinum) | C redirector | NOASSERTION | not visible |
| **Syndicate** | orchestration + matchmaker + launcher backend | MIT (Lawin-derived GPL) | `Runtime/`, `src/syndicate` |

### 6.6 Builds & downloads

- `builds.rebootfn.org` hosts builds (direct 200s with Content-Length; 1.8.2.rar 7.9GB,
  10.40.rar 26.5GB). Catalog URLs live in `SEASONS[].url`; Download opens the browser
  (allowlist `https://builds.rebootfn.org/`).
- In-app download manager deferred (owner m01977): plan = background reqwest stream → progress
  events to `libBar`, cancel flag, free-space precheck vs Content-Length, extract via
  `C:\Windows\System32\tar.exe` (bsdtar supports zip+rar) to `builds_dir/Fortnite-<version>/`,
  register via `validate_build` path; no resume/hash verify (rebootfn publishes none), delete
  archive after extract.

## 7. Issues found & fixed (live testing history)

- **Controller edit click crashed the game (10.40, every time)** — fixed. Root cause:
  `Offsets::ProcessEventVft` was 0 on 10.40. The `<14.00` init path searches for the
  `AccessNoneNoContext` string, which does not exist in the 10.40 exe, so the slot stayed 0;
  every `ProcessEvent` call hit vtable slot 0 (deleting-destructor helper, frees `[this+0x88]`
  etc.) and corrupted the player controller until the game crashed in the net driver
  (`exe+0x31ca09b`, 5 identical dumps). Fix in the shared SDK headers (affects Erbium +
  SyndicateClient): 10.x fallback sets slot 64 (verified live against UClass/UObject vtables:
  tests `FUNC_Native`/`FUNC_BlueprintCallable`), gated on `FortniteVersion` — NOT
  `EngineVersion`, which parses as 0 on 10.40 (its patterns miss). `UObject::ProcessEvent`
  is also a no-op when the slot is 0 instead of calling slot 0.
- **Controller reset-on-release never fired** — fixed by moving it to PadAssist. The
  SyndicateClient path (`WasInputKeyJustPressed`, then `IsInputKeyDown` via TurboScan) resolved
  fine (`Gamepad_RightThumbstick` nameIdx=18067) but never returned true from the message-pump
  hook on 10.40 — probe logs in `syndicate-client.log` (`padkey probe:` lines). PS: this is the
  direct cause of the original edit-click crash too: the first controller edit called
  `ProcessEvent` on the freed controller. PadAssist's existing `ResetOnRelease` state machine
  (raw XInput, was defined but never called) is now wired into `ProcessPad`; XInput pads only —
  native/DirectInput pads lose controller reset. Keyboard reset still goes through
  SyndicateClient's `ResetTick`.
- **Cobalt first-launch "Checking for updates" hang** — fixed. Root cause measured: cobalt init
  ~0.5s, but remote `LoadLibraryW` into the running game ~6s cold; splash update check escaped to
  Epic first. Fix: spawn client `CREATE_SUSPENDED`, inject cobalt via `inject_suspended` (local
  LoadLibraryW VA; await `%TEMP%\athena-cobalt-ready-<pid>.txt`), then `NtResumeProcess`.
  Dead ends not to repeat: pre-reading the dll does not help; thread-snapshot resume
  (`initial_thread` empty on suspended process); ready-event after exit hook (dies on null
  patterns on 10.40).
- **Phantom second window** — host process renders its own (hidden) window; client UE splash
  lingers during load. Fix: host spawn suspended, `hide_windows_thread` armed before resume;
  client windows hidden after cobalt injection.
- **Client crash ~15s after return-to-lobby** — bisected via `ATHENA_SKIP_MODS`: culprit
  `SyndicateClient.dll` fast-settings-save tick (`FastSettingsSaveTick`, `SyndicateClient.cpp:257-270`)
  using hardcoded 10.40 offsets (0x348/0x6CE/0x6D4/0x6F0) for fields that are non-reflected on
  every build. Gated by `settings-save-on.txt` in ProjectTilted — flag OFF for now; SyndicateClient
  re-injected with flag off. Remaining lifecycle notes: Menu + ConsoleRecovery both required
  (either missing → unsafe-env ForceLogout dialog on Ready); PadAssist not a crasher and carries
  controller edit/turbo input — keep. Global fix = sigscan-probe offsets per build (Erbium
  pattern) or drop fast-settings-save; hardcoded offsets unacceptable for C1/C2 targets.
- **Recycled-host crash in OnDamageServer** — `ABuildingSMActor::OnDamageServer` (0x118) crashed
  on hosts #2/#3 during island load because `UWorld::GetWorld()` can be null during
  map transitions. Fix in merged Erbium tree
  (`src/syndicate/SyndicateClassic/game-server/Erbium/FortniteGame/Private/BuildingSMActor.cpp`):
  get World once, null-guard World/Actor/GameMode/WeaponData/GameData/Controller/ClassData/Playlist
  and fall back to `OnDamageServerOG`.
- **Host-recycle race (Play right after leaving → LOADING stuck)** — fixed in `watch_session`:
  recycle on client landing on Frontend map and ignore stale `restart.request` within 20s of match
  start.
- **Stuck matchmaking (QoS "No region currently set" spin)** — caused by Node 5s keep-alive
  closing pooled connections libcurl reused → `ECONNRESET` on `profileToken/verify`; patched live
  Runtime `src/index.js` keepAliveTimeout=120000 / headersTimeout=121000. Repo backend copy is
  older and unpatched. Watch for a launcher-side stuck-matchmaking recovery.
- **Multiple Play attempts** — owner reports fixed by the above keep-alive patch (m02046).
- **Library carousel running off the end when hammering arrows** — fixed: canvas draw copies use
  `repBase = Math.floor(libX / total)` and render `repBase-1 .. repBase+1`.
- **Library/topbar dead clicks** — 70px topbar drag strip covered panes at y23; shrunk to a 22px
  drag strip. `[hidden]` overridden by `display:flex` on `.thumb-tag` → added global
  `[hidden]{display:none!important}`.
- **Season chip width mismatch** — fixed: `width: fit-content` + `padding: 0 12px`.
- **Find-build modal/old picker** — removed in-app modal; native IFileDialog folder picker;
  validation errors shown via native MessageBox (`show_error_box`).
- **Stats grid overflowing / By mode dead space** — grid 161..381, By mode auto-height starting y=395; added per-mode Win rate + K/D columns (6 cells/row).
- **GlazeWM border on Athena** — ignore rule for `Athena` added to
  `C:\Users\James\.glzr\glazewm\config.yaml`.
- **Founding-foundation fixes (m00150)**: client gets `-UserDir`; `status` prunes exited children
  and Play state tracks live `owned`; `create_player` calls `/launcher/quick` and refreshes;
  `players` returns `[]` when backend is down + explicit `start_services`; single-instance port
  49731; config/wordmark renamed to Athena. Runtime moved into `<project>\runtime` (with MongoDB
  dbpath `<project>\runtime\Server\Database`) — no external runtime dependency.

## 8. Open items / unresolved

- **10.40 LTM tiles: client only renders 4 hardcoded playlist names** — on 10.40 the Playlist
  Select modal shows exactly Playground, Solid Gold, 50v50, One Shot and drops every other CMS
  `playlistinformation.playlist_info.playlists` entry, no matter the fields. Measured: serving
  Unvaulted / Close Quarters / Floor Is Lava (`Playlist_Unvaulted_Solo`, `Playlist_Close_Solo`,
  `Playlist_Respawn_20_Lava`) with valid `display_name` + `image` still yields only those 4 tiles;
  `LogEpicCMS: Adding Request` only ever requests those 4 images (`solid-gold/50v50/one-shot/
  playground.jpg`), client never fetches the others. Reordering the array does nothing; tile order
  is Playground, then Solid Gold, 50v50, One Shot. A diagnostic rename proved CMS data IS used for
  label/image/description of the accepted 4 (
  `display_name:'MELON GOLD'` showed on the Solid Gold tile). Ten other playlist names from the
  client's 246-playlist `FortPlaylistManager` list (SolidGold_Duos, Unvaulted_Squads, Close_50,
  Respawn_24, Sneaky_Solo, Snipers, Blitz_Solo, FlyExplosives_Solo, 50v50SAU, Tank_Solo) were also
  dropped — the accepted set is the 10.40 client's baked frontend playlist list (season's final
  rotation). Consequence: a 10.40 LTM is only selectable as one of those 4 `playlist_name`s (max 3
  LTM + Playground); to show other LTMs the launcher would need to repurpose one of the 3 slots
  (CMS label/desc/image + backend `playlists.cjs` mode mapping keyed on the accepted name), or the
  client's frontend playlist asset must be patched.
- **LTM slots are modular via `Runtime/Server/ltm-slots.json`** — a JSON object keyed by the
  10.40 tile slot `playlist_name` (`Playlist_SolidGold_Solo`, `Playlist_50v50`,
  `Playlist_Low_Solo`; `Playlist_Playground` is fixed). Each value
  `{mode, display_name, description, image}`: `contentpages.js` (runtime + repo) builds the CMS
  tile label/description/image (`/contentpages/ltms/<image>` served for any `[a-z0-9-]+\.jpg` in
  `src/local/ContentPages/images/ltms/`) from it each request, and `Matchmaker/playlists.cjs`
  (`ltmSlotModes`/`slotMode`, 10.40 only) maps the slot name to the launch mode in `playlistMode`
  (matchmaking ticket) and `modeFromName` (party lobby prewarm), overriding the static `modes`
  table. So swapping which LTM a tile launches = edit the JSON only (no code edit); mode must be a
  key in `playlistNames` and pass the 10.40 gates in `reserve`/`prewarm`. Default when the file is
  missing: Solid Gold / 50v50 / One Shot. Currently set to the test trio: Unvaulted (slot
  Solid Gold), Close Quarters (slot 50v50), Floor Is Lava (slot Low Solo). Tile images are Epic CDN
  originals (distinct, 1024x512) saved under `src/local/ContentPages/images/ltms/` (runtime + repo):
  unvaulted-s10.jpg = `cdn2.unrealengine.com/Fortnite/fortnite-game/playlistinformation/BR_LTM_Unvaulted-1024x512-d3cbe3c4a756190279af4ce98773d6599f7aab4f.jpg`;
  close-quarters-s10.jpg = `.../playlistinformation/v94/11BR_Close_EncountersMOTD_1024x512-1024x512-b8ae46224a1de0d4db833c23755f4afabffb34b9.jpg`
  (Playlist_Close_Solo's Epic CMS art); floor-is-lava-s10.jpg = `.../playlistinformation/14DaysofSummer/09BR_14DoS_LTM_LavaRumble_ModeTile-1024x512-29cc6ad680519d8f792bf1fa4053cf9191f84b6e.jpg`
  (Epic CMS art for Playlist_Respawn_20_Lava, the Floor Is Lava playlist).
- **Chapter 1 LTM catalog preloaded** — `src/local/ContentPages/ltm-catalog.json` (runtime + repo,
  also served at `GET /contentpages/ltm-catalog`): 77 Chapter 1 LTM entries `{id, name, season,
  description, playlist, slotMode?, image}` with every tile image local under
  `src/local/ContentPages/images/ltms/`. Art sourced from the Epic CMS `content.json`
  `playlistinformation` image URLs; the 7 with no usable Epic art (Getaway, Air Royale, NFL Rumble,
  Downtown Drop, Splashdown, Arsenal, Prop Hunt) use Fortnite Wiki (weirdgloop) images. Only the 7
  entries carrying `slotMode` are wired to launch (keys in `playlistNames` + Erbium `TILTED_PLAYLIST`
  branch); the rest are preloaded art/metadata for future Erbium+playlists.cjs wiring. Same-named
  playlists share images (e.g. 50v50 v1/v2 = 50v50.jpg).
- **Intermittent 10.40 failures** (owner reports S1/1.8.2 flawless; S10 intermittent; "sometimes
  it works and sometimes it doesn't", m02325/m02420). Current evidence: cobalt itself hooks every
  session (`cobalt hook live`; init ~0.4s; 6.7s remote vs 0.1s suspended-spawn load — both reach
  hook live). Remaining failure modes seen:
  - login abort (`Fortnite aborted the local login` — a concurrent login request slipped past
    cobalt's page-guard hook to Epic; retry with fresh exchange code normally signs in).
  - recycled host exiting cleanly before the frontend loaded (`next match failed: host exited
    before the frontend loaded`, no crash log; retry loop up to 3). Causes not yet pinned down.
  - client stalling at `ContinueLoggingIn` (no `Completed`) waiting on a backend response.
  - investigate: why 10.40 is intermittent vs 1.8.2 stable. Keep logs per session; check
    `%APPDATA%\Athena\Logs\launcher.log`, session `host.log`/`client.log`, backend stdout.
- **Local-login watchdog** — if `ContinueLoggingIn ... (Completed)` never appears, currently waits
  150s then injects late modules anyway. Wanted: kill client and retry/stop sooner.
- **Lobby character missing / empty pedestal** — unlock-all profiles store prefixed ids
  (`tilted_unlockall_athenacharacter:cid_246_...`) in `favorite_character`; client pedestal cannot
  resolve. DB patch applied for `ginger`, result unconfirmed. If it works, normalize the rest
  (favorite_pickaxe, glider, dance, loadingscreen, contrail) in the launcher.
- **Host deadlock at FinishWorldInitialization** — intermittent host hang (e.g. pid 20832), no fix.
- **Settings not wired/persisted** — `resetOnRelease`, `turboBuild`, `sprintDefault`, `autoRun`,
  `autoRunBind`, `fov`, `vbucksOverload`, `freeShop`, `performanceMode`, `botNames` are
  frontend-only (not saved to config / not applied to launch args or `/launcher/extras/set`).
  Backend extras endpoints and launch args exist; wire them.
- **MAIN_SEASON only applied at backend spawn** — changing build while backend is running does
  not re-env; consider restarting backend on build change.
- **Server state `Build` hardcoded "10.40"** in `start_host`'s `server.json` while
  `active-build.json` uses the selected version.
- **Partial launch leaks services** — if a later step fails after services start, some paths
  return errors without `stop_children` (verify all error paths).
- **Config validation/preflight** — `config_set` accepts any ports/paths; no preflight for
  collisions, missing dirs, or node exe.
- **Client game / host**: no explicit host-window ownership check beyond hide timer.
- **Progression mode UI (`unlock all` / `progression`)** — segmented control exists in Profiles but
  is not wired to `/launcher/unlockall/{status,set}`; profile stats/sessions mock values remain in
  the Profile detail pane.
- **Season catalog** — C1 and C2 complete (C2: 11.00, 12.50, 13.40, 14.40, 15.10, 16.00,
  17.50, 18.40 with keyart + rebootfn URLs). C1 S2 has no rebootfn URL; `5.40` mapped under C1S5
  (it's the last S6 patch) — fix when entries are added.
- **Chapter 2 launching** — backend `syndicateBuild.js` recognizes C2 releases, `Matchmaker/playlists.cjs`
  accepts 14.40/14.60, and C2 builds map to profile season 12 (progress/Battle Pass tables) in both
  repo and live Runtime copies (runtime patched in place). Launcher match detection watches both
  `Athena_Terrain` and `Apollo_Terrain`.
- **In-app download manager** — deferred (§6.6).
- **Library/Profiles/Stats rail shaky spots** — none known after fixes; stats pane handles
  backend-down with dashes.
- **No CI/smoke test** — nice-to-have: boot launcher + backend responds; catch regressions.

## 9. Roadmap / to-dos

Owner's scratch list (`dev/scratch.md`, ranked roughly by difficulty):

- [ ] Proper branding and name for launcher.
- [ ] Make launch times faster (currently over a minute — unacceptable). Host start takes
      ~30s+ (log shows frontend load, settle, Erbium, island ready; client splash/cobalt inject).
- [ ] Launch a working LTM (The End [10.40], Solid Gold, 50v50, The Getaway [5.10]) and make LTMs
      appear in playlists.
- [ ] Toggle which LTMs are online at will (enable/disable individual LTM playlists without
      rebuilding the backend/launcher).
- [x] Initialise the Git repository and push to https://github.com/psi00/athena.
- [ ] Fix/implement reset on release properly.
- [ ] Proper FOV scalar (ADS also scales) instead of the broken legacy one.
- [ ] Builder Pro + custom controller binds on old versions (test 1.8.2; Builder Pro pre-season
      to C1S4, custom controller binds believed S7 — verify).
- [ ] **LTMs (per-build)** — LTM playlists are assets inside each build's paks; per-version
      manifest fed into matchmaker mode map. Gates per build: build in matchmaker `playlists.cjs`
      `requireBuild` allowed list (5.10, 6.20, ...; host+player same version via
      `active-build.json`); Erbium patterns verified (README: partial 1.7.2–3.3 + 20.00–30.00,
      mainline between); Cobalt patterns verified. Ticket-based playlists already map `50v50`,
      `playground`, `arenasolo`, `creative` — LTM = new entries pointing at in-pak playlist assets.
      10.40 has S10 LTMs on disk (first test target); 1.8.2 predates mature LTMs.
- [ ] Save the World support (long-term; backend has `stwhero/*`, `stwskins/*`; Lawin supports
      STW). Owner m00146.
- [ ] Bot behaviour / realistic human-like bots (hardest; long-term, maybe separate project
      `athena-bots`). Ignored for now.
- [ ] Node version: upgrade to latest LTS (node 26 at time of note; node stays, backend is node).
- [ ] Settings resetting on close (look dampening and turn time boost resetting) — low priority.
- [ ] Statistics/progression extras: graph / play-time trend (fortnite.gg / Fortnite Tracker are
      design refs only, no external network at runtime).
- [ ] In-app download manager (see §6.6).
- [ ] FOV / gameplay toggles wiring (§8).
- [ ] Lobby-return playability verification on current build (repeat cycles).
- [ ] Test `settings-save-on.txt` flag + SyndicateClient re-injection after the fix (§7).

## 10. Key constraints (do not violate)

- Keep all `/launcher/*` HTTP in Rust, never the webview (Origin header → 403).
- **No network at runtime**: Athena should not hit external services, except the opt-in GitHub
  prerelease update check (`psi00/athena`, when `auto_update` is on). Stats stored locally;
  fortnite.gg / Fortnite Tracker are design references only. No Discord auth (Discord bot only
  when `SNOW_DISCORD_AUTH=1`). Telemetry upload is opt-in (`upload: false` by default, no relay
  URL unless `TILTED_RELAY_URL`/`TILTED_DISCORD_WEBHOOK` is set) and redeem codes are off unless
  `TILTED_REDEEM_URL` is set. (rebootfn download links only via user-clicked `open_url`.)
- **Open-source**: keep upstream license notices intact and don't commit secrets/tokens.
- Gameplay/config settings are launch args, not backend calls; the two real backend extras go via
  `/launcher/extras/set`.
- Do not ship dead toggles — drop the three unwired gameplay extras; wire a toggle only when a
  build actually implements it.
- No bundler for the frontend; keep plain HTML/CSS/JS + browser mock. Remember to rebuild
  `Athena.exe` after any frontend edit (assets embedded at build time).
- **Prototype UI changes in Penpot first** (owner m01440): mock on `v2 design` page, owner-verify,
  then implement in `src/frontend/`.
- Target all Chapter 1 / 2 builds; no hardcoded per-build offsets (ErbiumClient FastSettingsSaveTick
  is the known exception to audit/remove).
- v1 rule was "don't fork Syndicate broadly"; current direction is a full frontend/backend combo
  with changes to Syndicate to fit Athena's goals — no-fork is not permanent.
- `SyndicateClient.dll` / `SyndicateMenu.dll` / `SyndicateConsoleRecovery.dll` / PadAssist roles
  are load-bearing — don't drop without re-running the bisect notes in §7.
- Prefer measured root causes over guesses (cobalt timing log, session logs, bisect env).
- **Never `taskkill //F //IM node.exe`** (owner, Dec 25): pi itself runs as a `node.exe` process, so image-name kill suicides the agent mid-task. Kill node processes by PID only (`netstat -ano` → PID column, or `tasklist`), and never kill the bash tool's parent PID (`$PPID` = pi). `taskkill //F //IM Athena.exe` / `mongod.exe` by name is fine.
