# Architecture notes (FilmCraft Easy)

What the code looks like where Easy Mode touches it. Upstream's own documentation is
`docs/architecture.md`; this file only records what was found and where the fork hooks in.

## The existing model

| Concept | Where |
|---|---|
| Time | `crates/time`, re-exporting craft-libs `craft_timeline::time`: integer `Tick`s (254 016 000 000 a second), `FrameRate`, half-open `TimeRange` |
| Sequence, tracks, clips | `crates/project` (layer 1): `Sequence` (`sequence.rs`) holds `video_tracks`, `audio_tracks`, markers, In/Out; `Track` (`track.rs`) holds sorted, never overlapping `TrackItem`s and `Transition`s; a `TrackItem` is a clip placed on a track (`start` in sequence ticks, `duration`, `source_in`, `speed`, `link`, `group`, effects) |
| Gaps | implicit: empty time between two items; no gap object |
| Edit algebra | `crates/edit` (layer 2): pure functions on `&mut Sequence` (overwrite, insert, razor, lift, extract, ripple delete, trims, roll, slip, slide). Each applies fully or returns an `EditError` and leaves the sequence as it was |
| Commands | `crates/engine` (layer 4): the registry in `commands.rs` plus modules that add commands (`sequence_tools.rs`, `masks.rs`, `essential_sound.rs`, …). UI, CLI, control channel and MCP all dispatch by command id |
| Undo | `engine/src/lib.rs`: `History` of whole-project snapshots (`Arc<Project>`), 200 deep. `Session::edit` clones the project, runs the edit, and pushes the previous snapshot as one step. `edit_group` folds several edits into one step |
| Preferences | `engine/src/settings/prefs.rs` (structs), `schema.rs` (the Settings dialog), persisted as `preferences.json` |
| Shortcuts | `engine/src/shortcuts.rs`, presets in `shortcut_presets.rs`; the UI turns them into chords in `ui-egui/src/menus.rs::bindings` and fires them in `app/keys.rs` |
| Snapping | `ui-egui/src/panels/timeline/snap.rs` (targets: clip edges, playhead, markers, In/Out) |
| Masks | `project/src/mask.rs` (Bézier masks on any video effect), `engine/src/masks.rs` (commands, including Lucas-Kanade tracking as a background job) |

## What Easy Mode adds

```
crates/edit/src/easy.rs            pure: normalize(before, after) – close Main Track gaps, move followers
crates/engine/src/easy.rs          commands: switch, close gaps, split, slow zoom, auto enhance,
                                   remove silence, magnetic mask, plain-name aliases
crates/engine/src/easy_analysis.rs pure: picture statistics, silence search, region grower (Segmenter)
crates/engine/src/lib.rs           the hooks (see below)
crates/ui-egui/                    toolbar pill, Easy workspace, Easy menu, Easy keys, skimming,
                                   mask click, attached/free dots, snap distance
```

### The hooks in upstream files (kept small on purpose)

1. `Session::edit_sequence_as` – after the edit closure, when `state.easy_mode` is on and the
   command was not run with `"magnet": false`, `filmcraft_edit::easy::normalize(before, seq)` runs
   inside the same project copy. So every sequence edit, from any command, gets the Easy
   behaviour and stays one undo step.
2. `Session::execute` – for the outermost command only: reads `"magnet": false`, notes the next
   clip id and the Main Track cuts, and afterwards folds the automatic slow zoom for new stills and
   the automatic transitions into the command's undo step (they are run as nested commands, then
   their own history entries are dropped); also raises the status-line toast.
3. `Session::set_prefs` / `start_autosave` – mirror `timeline.easyMode` into `EditorState`.
4. `ui-egui`: `menus::bindings` (Easy keys), `app/keys.rs` (rebuild when the mode changes),
   `panels/timeline.rs` + `ruler.rs` (skim, dots, pill), `panels/monitor.rs` (skim time, mask
   click), `dock.rs` (the Easy workspace; `WORKSPACES` is now 11 long), `state.rs` (two fields).

### Layer rules

`edit::easy` is layer 2 and depends only on `project` and `time`. `engine::easy_analysis` reads
`filmcraft_frame` pixels and does no I/O. Nothing below layer 5 depends on egui.

## Things found that matter for the design

- `Track::items` is sorted and never overlaps (`Sequence::check()` runs after every engine edit),
  so a normalising pass must keep that invariant; `normalize` undoes a track's moves if they would
  overlap.
- Sync lock already moves linked tracks for ripple edits. `normalize` therefore leaves a clip alone
  when the edit already moved it, which is how double movement is avoided.
- Intrinsic effects (Motion, Opacity) are laid out in the sequence frame, so Opacity-effect masks
  are in sequence-frame pixels.
- Cmd+B is New Bin in the default preset and Add Edit in the Final Cut preset; Cmd+K is Add Edit.
