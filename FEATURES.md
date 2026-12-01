# FilmCraft Easy: features

One switch, **Easy Mode** (a pill labelled *Easy* in the Timeline toolbar, Easy ▸ Easy Mode, or
Settings ▸ Timeline ▸ Easy Mode), changes how editing behaves and which layout is shown. Off is
**Classic Mode**: upstream FilmCraft, unchanged. The switch is a user setting, on by default; the
project file is the same in both modes.

Status: ✅ done and tested · ◐ partly · ➖ not done (reason given).

## Phase 1: magnetic editing

| # | Feature | Status | Where / how |
|---|---|---|---|
| 1 | Gapless Main Track (video track 1): delete, trim, move and cut leave no gap | ✅ | `edit::easy::normalize`, run after every sequence edit in Easy Mode |
| 1 | Switch on/off | ✅ | toolbar pill (shows the active mode), `sequence.easyMode`, Settings |
| 2 | A cut at the playhead leaves no frame between the parts; removing a part closes up | ✅ | falls out of 1; Shift held at the end of a drag keeps the gap for that action (`"magnet": false` for commands) |
| 3 | Split at the playhead on **Cmd/Ctrl+B** (Easy Mode only) | ✅ | `easy.split` → Add Edit: selected clips under the playhead, else the targeted tracks |
| 4 | Cut a range (In/Out) and close up | ✅ | Extract (`'`) closes the gap on every track; Lift (`;`) leaves a gap in Classic Mode, and in Easy Mode the Main Track closes it anyway (run the command with `"magnet": false` to keep it) |
| 5 | Trim by edge, neighbours follow | ✅ | ripple-trim already existed; Easy Mode closes the gap a regular trim would leave |
| 6 | Attached Clips follow their Anchor Clip | ✅ | derived at edit time, never stored (ADR easy-0001); filled dot = attached, hollow dot = free |
| 7 | Magnetic Mask: click a subject → tracked mask | ◐ | Easy ▸ Magnetic Mask then click in the Program monitor; outline by colour (no model), tracked by upstream's tracker, feather/expand/invert via the usual mask controls. The model-based segmenter is the documented next step: `docs/easy/magnetic-mask.md` |
| 8 | Snapping, distance in Settings | ✅ | Settings ▸ Timeline ▸ Snap distance (was fixed at 9 pt) |
| 9 | Undo/redo, one command one step | ✅ | upstream's snapshot history (ADR in DECISIONS.md); every Easy action is one step, tested |

## Phase 2: comfort

| # | Feature | Status | Where / how |
|---|---|---|---|
| 10 | Skimming | ✅ | the Program monitor follows the mouse over the Timeline (Easy Mode; setting *Skimming*) |
| 11 | J/K/L shuttle, frame stepping | ✅ already upstream | `playback.*`, `playhead.step*` |
| 12 | Automatic transitions | ✅ | setting *Add a cross dissolve at every new cut on the Main Track* (off by default); Easy ▸ Add Dissolve for a selection |
| 13 | Speed: slow motion, fast motion, ramps | ✅ already upstream | Speed/Duration, Rate Stretch, Time Remapping |
| 14 | Slow zoom for stills | ✅ | automatic for stills edited in (setting *slow zoom*), Easy ▸ Slow Zoom for any clip |
| 15 | Lower music under speech | ✅ already upstream | Easy ▸ Lower Music Under Speech |
| 16 | Match loudness | ✅ already upstream | Easy ▸ Match Loudness |
| 17 | Markers and chapters | ✅ already upstream | Easy ▸ Add Chapter; markers panel |
| 18 | One-click picture improvement | ✅ | Easy ▸ Auto Enhance: exposure, contrast, temperature and tint from the picture |
| 19 | Titles and lower thirds | ✅ already upstream | Easy ▸ Add Lower Third (a built-in template) |
| 20 | Reframing | ◐ | Easy ▸ Reframe Picture applies the Auto Reframe effect to the selection; no single command that re-sets a whole sequence's aspect |
| 21 | Remove silence | ✅ | Easy ▸ Remove Silence, by sound level (not by transcript) |

## Phase 3: Premiere compatibility

Free tracks are Classic Mode. Nested sequences and keyframes for position, scale and opacity
already exist upstream. Nothing to build.

## Keys

Easy-only keys (bound only while Easy Mode is on, and only where the chord is free):

| Key | Does |
|---|---|
| Cmd/Ctrl+B | Split at Playhead (replaces New Bin on that chord in Easy Mode) |
| Cmd+Shift+Alt+G | Close All Gaps |
| Cmd+Shift+Alt+Z | Slow Zoom |
| Cmd+Shift+Alt+E | Auto Enhance |
| Cmd+Shift+Alt+S | Remove Silence |
| Cmd+Shift+Alt+D | Lower Music Under Speech |
| Cmd+Shift+Alt+L | Match Loudness |
| Cmd+Shift+Alt+C | Add Chapter |
| Cmd+Shift+Alt+T | Add Lower Third |
| Cmd+Shift+Alt+X | Add Dissolve |

Cmd = Ctrl off macOS. The list is `menus::EASY_KEYS` in `crates/ui-egui/src/menus.rs`. Shift at the
end of a Timeline drag (Move, Trim) keeps the gap that drag would otherwise close.
