# Easy Mode keys

These keys are bound only while Easy Mode is on, and only where the chord is free (a key you or a
preset chose keeps its command). Cmd is Ctrl off macOS. The table is `menus::EASY_KEYS` in
`crates/ui-egui/src/menus.rs`; the commands are in the Easy menu.

| Key | Command id | Does |
|---|---|---|
| Cmd+B | `easy.split` | Split at Playhead. This is New Bin by default; in Easy Mode the chord is taken (New Bin stays in the menu). The Final Cut preset already has Add Edit there and keeps it |
| Cmd+Shift+Alt+G | `easy.closeGaps` | Close All Gaps on the Main Track |
| Cmd+Shift+Alt+Z | `easy.kenBurns` | Slow Zoom on the selected clips |
| Cmd+Shift+Alt+E | `easy.autoEnhance` | Auto Enhance |
| Cmd+Shift+Alt+S | `easy.removeSilence` | Remove Silence |
| Cmd+Shift+Alt+D | `easy.duckMusic` | Lower Music Under Speech |
| Cmd+Shift+Alt+L | `easy.matchLoudness` | Match Loudness |
| Cmd+Shift+Alt+C | `easy.addChapter` | Add Chapter at the playhead |
| Cmd+Shift+Alt+T | `easy.lowerThird` | Add Lower Third |
| Cmd+Shift+Alt+X | `easy.dissolve` | Add Dissolve at the edges of the selection |

Shift held when a Timeline drag ends (Move, Trim) keeps the gap that drag would otherwise close.
Every Easy command can also run without the GUI, as `easy.*` over the control channel, the CLI and
MCP; a command run with `"magnet": false` does not close gaps or move followers.
