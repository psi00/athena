# Athena

Personal frontend/launcher for old Fortnite builds (Chapter 1 / Chapter 2), replacing Project Snow.
Athena is a Tauri/Rust launcher driving the Syndicate backend + Erbium/Cobalt game-side DLLs.

See `AGENTS.md` for architecture, build/deploy workflow, findings, open items and constraints.

## Build

### Launcher (Windows)

Requires Rust stable and the MSVC Build Tools.

```
cd src/launcher
cargo build --release
```

The executable is `src/launcher/target/release/athena.exe`.
The frontend (`src/frontend/`) is embedded into the executable at build time.

### Game-side DLLs

Built with MSBuild Release x64 (see `AGENTS.md` §4 for project paths and output copy steps).

## Releases

Every push to `main` runs `.github/workflows/release.yml`, which builds `Athena.exe` and
publishes it to a new GitHub prerelease (`prerelease-<run number>`).
