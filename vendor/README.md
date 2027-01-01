# Bevy 0.20.1 DX12 sprite backport

This experimental GridCalm build uses the published `bevy_sprite_render` 0.20.1
crate with the shader fix from [Bevy PR #26657](https://github.com/bevyengine/bevy/pull/26657).
The rest of Bevy remains on 0.20.1. This is not an official patched Bevy release.

## Source and change

- Published archive: https://static.crates.io/crates/bevy_sprite_render/bevy_sprite_render-0.20.1.crate
- Archive SHA-256: `992e4dd140c8961242c164d6b458c7b53b6e983c4601baac2714fc2083cbe2b8`
- Published crate VCS revision: `a0577b5c6a7b208719dd761c5c6a7a539e472a97`.
- Backport source: Bevy merge commit `5c485c424a0834de2a701c85af364ec72367bb22`.
- Included files: the archive's normalized `Cargo.toml`, `README.md`,
  `LICENSE-MIT`, `LICENSE-APACHE` and all of `src/`.
  Registry markers, the original manifest and the crate's own lockfile are omitted.
- The only changed upstream file is
  `bevy_sprite_render/src/sprite_mesh/sprite_material.wesl`. Its bytes match that
  file at the backport source commit. Every other included file is unchanged.

The shader reads `vertex.instance_index` directly instead of copying it to a
local variable. This avoids a DX12 shader translation bug that can select another
sprite's transform or make sprites disappear. No runtime shader replacement is used:
Cargo's `[patch.crates-io]` selects the vendored crate when compiling the game.
The vendored crate is excluded from GridCalm's workspace members.

Upstream licensing is MIT OR Apache-2.0; both license files are preserved here
and copied into the portable build. Upstream Rust source has not been reformatted.

## Acceptance on Windows / Intel HD 620

Download the artifact ending in `dx12-backport` from the experimental branch's CI,
extract the entire folder and run `GridCalm.exe`. The game defaults to DX12 on
Windows; remove a previously set `WGPU_BACKEND` override if necessary.
Do not copy this build over the previous build. Both builds use the existing
`%APPDATA%\GridCalm` scores/settings and the same Credential Manager session;
back up local JSON files first if you need an isolated acceptance baseline.

Check the menu, account/settings dialogs and Classic board: all 64 cells,
aligned button artwork/text/hit regions, three tray pieces, score cards,
selection, ghost, simultaneous clears and VFX. Exercise pause/resume, Alt-Tab,
game over and replay. Record GPU/driver, build SHA, resolution, DPI, screenshots
and any remaining issue. CI builds/tests do not prove rendering is fixed.

R-8 stays open until this is checked on the reference machine. A successful
backport test permits gameplay acceptance on this build; it does not establish
that the unpatched 0.20.1 build works. Upstream reported NVIDIA tests and an Intel
reproduction of the original bug, but did not validate this fix on Intel.

## Removal

When a stable Bevy release includes this fix, upgrade Bevy and its lockfile in a
separate change, remove `[patch.crates-io]`, the workspace exclusion and this vendor
directory, and remove the experimental branch trigger/artifact label/license-copy
steps. Run GitHub CI and repeat visual acceptance before retiring the backport.
