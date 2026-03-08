# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo run          # build and run
cargo build        # build only
cargo clippy       # lint
cargo check        # fast type-check without codegen
```

There are no tests in this project.

## Bevy 0.18 API notes

This project targets **Bevy 0.18** specifically. Keep these patterns consistent with the other game repos:

- Use `.single()` / `.single_mut()` and handle the `Result`
- Use `Mesh3d(...)` + `MeshMaterial3d(...)` for 3D renderables
- Spawn components directly with tuple syntax, not legacy bundle structs
- Use `Camera3d` instead of `Camera3dBundle`
- Use `time.delta_secs()`
- Keep the WebGL2-compatible camera setup for WASM (`CameraRenderGraph::new(Core3d)` and `Msaa::Off`)
