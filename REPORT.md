# Report: FilmCraft Easy

Branch `feature/usability-magnetic` of the fork `MetroMcD/filmcraft`, on top of upstream
`58a0490f`. The brief was `Imovie_Clone.md`; the decisions taken with the owner before the work
are in DECISIONS.md.

## What is done

**Phase 1, magnetic editing: complete except the model behind Magnetic Mask.**

| Feature | Status |
|---|---|
| Gapless Main Track (delete, trim, move, cut), switchable | done |
| Cut at the playhead without a gap; Shift keeps the gap for one drag | done |
| Split at the playhead, Cmd/Ctrl+B in Easy Mode | done |
| Range cut (In/Out) closing up | done (Extract already did; Easy Mode also closes after Lift) |
| Trim by edge with followers | done (ripple trim existed; a plain trim now closes its gap too) |
| Attached Clips that follow their Anchor Clip | done (derived at edit time, not stored) |
| Magnetic Mask: click, outline, track, feather/grow/invert | **partly**: colour-based outline, no neural model yet |
| Snapping with a threshold setting | done (the setting is new; snapping existed) |
| Undo/redo, one command one step | done through upstream's history (see DECISIONS.md 12) |

**Phase 2, comfort: complete, three items partly.** Skimming, automatic transitions (setting),
slow zoom, Auto Enhance and Remove Silence (by level) are new. J/K/L, speed ramps, ducking,
loudness, chapters, lower thirds and nested sequences existed and are reachable from the Easy menu
under plain names. *Partly:* Reframe (applies the existing Auto Reframe effect to the selection;
no one-command re-aspect of a sequence), and the Magnetic Mask above.

**Phase 3, Premiere compatibility:** nothing to build: Classic Mode is the free-track editor,
nested sequences and keyframes exist.

Also: the Easy workspace, the Easy menu, Easy-only keys (docs/easy/keys.md), German labels, a
status-line message for what Easy Mode did, filled/hollow dots on attached/free clips.
Full table with where each lives: FEATURES.md.

## What is not done, and known limits

- **No neural segmentation.** Magnetic Mask finds a subject by colour; it does not know what a
  person is, and finds nothing (and says so) when nothing differs in colour at the click. The seam
  for a model exists (`Segmenter`); what a model needs is in docs/easy/magnetic-mask.md.
- **Mask position assumes the clip fills the frame as fitted.** A clip whose Motion position or
  scale was changed first gets an outline offset by that change.
- **Auto Enhance reads 8-bit pictures only** (RGB or planar YUV); 16-bit and float sources are
  refused with a message.
- **Remove Silence** works on level, with fixed 10 ms windows; refuses clips over 30 minutes or at
  another speed. It needs the clip's sound and picture to be linked to cut them together.
- **A deleted Anchor Clip leaves its Attached Clips behind** (they become Free Clips).
- **Easy Mode only normalises edits that go through `Session::edit_sequence`.** A command that
  edits the project through `Session::edit` directly (not the sequence) is not covered. All
  timeline edits found go through `edit_sequence`; the ones I exercised are tested.
- The Easy keys are listed in docs/easy/keys.md, not shown in the menus (they are bound only
  while Easy Mode is on, so the menu cannot show them from the default shortcut table).
- Screenshots in `docs/images` still show Classic Mode.
- Not run: the web app in a browser (the code compiles for wasm), and a real mouse session in the
  desktop app. The UI was exercised through the headless control channel and rendered offscreen
  once; the Easy layout and the pill look as intended.

## Tests and build

New tests: 12 in `crates/edit` (the algebra, including 20 000 clips), 32 in `crates/engine`
(analysis, commands, undo steps, hostile arguments) and 7 in `crates/ui-egui/tests/it` (switch and
layout, Cmd+B in both modes, the Easy menu, mask arming, skimming). One existing test was
updated: the workspace list in `workspaces_ui.rs` now includes the built-in "Easy".

Results on this machine (macOS, Rust 1.100.1), whole workspace, `cargo test --workspace --no-fail-fast`:
everything passes except **one flaky test in `crates/platform`**
(`hardware_encode::rate_conversion_and_cancel_then_export_again`): it passed one run in three and
asserts on hardware encoder session counts. I did not change that crate; I did not run it on a
clean upstream checkout to confirm it flakes there as well.

Also clean: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo xtask layers`, `cargo xtask wasm` (30 crates). `cargo xtask ci` as a whole was not run.

## Reproduce

```sh
git clone https://github.com/MetroMcD/filmcraft && cd filmcraft
git checkout feature/usability-magnetic
cargo run --release -p filmcraft                 # the app; the Easy pill is in the Timeline header
cargo test -p filmcraft-edit -p filmcraft-engine -p filmcraft-ui-egui
cargo clippy --workspace --all-targets -- -D warnings && cargo xtask layers && cargo xtask wasm
# a picture of Easy Mode, rendered offscreen:
FILMCRAFT_UI_SNAPSHOT_DIR=/some/dir cargo test -p filmcraft-ui-egui --test it the_pill_switches
```
