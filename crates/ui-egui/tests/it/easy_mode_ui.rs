//! Easy Mode through the interface, driven headless through the control channel: the switch (the
//! Timeline's pill and Easy ▸ Easy Mode) also changes the layout, Cmd+B splits only in Easy Mode,
//! the Easy menu lists the tools, and the Program monitor follows the mouse over the Timeline.

use crate::support::{Drive, Launch, builder, demo_session, driver, save_snapshot, with_snapshots};
use filmcraft_ui_egui::dock::PanelKind;
use serde_json::{Value, json};

driver!(Driver);

impl Driver {
    fn launch() -> Self {
        // set `FILMCRAFT_UI_SNAPSHOT_DIR=<dir>` to also render offscreen and write `easy-*.png`
        Self::open(demo_session(), with_snapshots(builder()))
    }

    fn workspace(&mut self) -> String {
        self.app().ui.workspace.clone()
    }

    fn easy(&mut self) -> bool {
        self.app().session.state.easy_mode
    }

    fn menu(&mut self, id: &str, params: Value) -> Value {
        self.ok("ui.menu.invoke", json!({"id": id, "params": params}))
    }
}

#[test]
fn the_pill_switches_the_mode_and_the_layout_together() {
    let mut d = Driver::launch();
    assert!(!d.easy());
    assert_eq!(d.workspace(), "Editing");
    d.wait_for("timeline.toggle.easy");
    save_snapshot(&mut d, 3, "easy-0-classic.png");
    d.click("timeline.toggle.easy");
    d.frames(2);
    assert!(d.easy(), "the pill turns Easy Mode on");
    assert_eq!(d.workspace(), "Easy", "and opens the Easy layout");
    save_snapshot(&mut d, 3, "easy-1-easy-mode.png");
    d.click("timeline.toggle.easy");
    d.frames(2);
    assert!(!d.easy());
    assert_eq!(d.workspace(), "Editing", "off returns to the layout that was in use");
}

#[test]
fn the_menu_item_does_the_same_and_returns_to_the_previous_workspace() {
    let mut d = Driver::launch();
    d.ok("ui.set", json!({"workspace": "Assembly"}));
    assert_eq!(d.menu("sequence.easyMode", json!({"on": true}))["easyMode"], true);
    assert_eq!(d.workspace(), "Easy");
    assert!(d.app().ui.dock.contains(&PanelKind::Timeline) && d.app().ui.dock.contains(&PanelKind::Program));
    d.menu("sequence.easyMode", json!({}));
    assert!(!d.easy(), "without `on` it toggles");
    assert_eq!(d.workspace(), "Assembly", "back to where it was before, not to Editing");
}

fn ran(d: &mut Driver, id: &str) -> bool {
    d.app().session.journal.iter().any(|(j, _)| j == id)
}

#[test]
fn cmd_b_is_new_bin_in_classic_mode() {
    let mut d = Driver::launch();
    d.frames(2);
    d.ok("ui.key", json!({"key": "B", "command": true}));
    d.frames(3);
    assert!(ran(&mut d, "file.newBin"), "Classic Mode: the chord is New Bin, as upstream");
    assert!(!ran(&mut d, "easy.split"));
}

#[test]
fn cmd_b_splits_at_the_playhead_in_easy_mode() {
    let mut d = Driver::launch();
    d.frames(2);
    d.menu("sequence.easyMode", json!({"on": true}));
    d.frames(6);
    d.ok("ui.key", json!({"key": "B", "command": true}));
    d.frames(3);
    assert!(ran(&mut d, "easy.split"), "Easy Mode: the chord splits at the playhead");
    assert!(!ran(&mut d, "file.newBin"), "and no longer makes a bin");
}

#[test]
fn the_easy_menu_lists_the_tools_and_the_menu_bar_has_it() {
    let mut d = Driver::launch();
    let items = d.ok("ui.menu.list", json!({}));
    let easy: Vec<String> =
        items.as_array().unwrap().iter().filter(|i| i["path"] == json!(["Easy"])).map(|i| i["id"].as_str().unwrap_or_default().to_string()).collect();
    for id in [
        "sequence.easyMode",
        "easy.closeGaps",
        "easy.split",
        "easy.kenBurns",
        "easy.autoEnhance",
        "easy.removeSilence",
        "easy.cutout",
        "easy.duckMusic",
        "easy.matchLoudness",
        "easy.addChapter",
        "easy.lowerThird",
        "easy.reframe",
        "easy.dissolve",
    ] {
        assert!(easy.iter().any(|e| e == id), "{id} is in the Easy menu: {easy:?}");
    }
}

#[test]
fn magnetic_mask_from_the_menu_needs_a_selected_clip_and_then_waits_for_a_click() {
    let mut d = Driver::launch();
    d.exec("edit.deselectAll", json!({}));
    let v = d.call("ui.menu.invoke", json!({"id": "easy.cutout", "params": {}}));
    assert_eq!(v["ok"], json!(false), "no clip selected: {v}");
    assert!(!d.app().ui.cutout_armed);
    let clip = d.app().session.active_sequence().and_then(|q| q.video_tracks.first().and_then(|t| t.items.first().map(|i| i.id))).expect("the demo has a clip");
    d.exec("timeline.select", json!({"clips": [clip.0]}));
    d.menu("easy.cutout", json!({}));
    assert!(d.app().ui.cutout_armed, "armed: the next click on the Program picture outlines the subject");
    d.ok("ui.key", json!({"key": "Escape"}));
    d.frames(2);
    assert!(!d.app().ui.cutout_armed, "Esc disarms it");
}

#[test]
fn skimming_follows_the_mouse_over_the_timeline_in_easy_mode_only() {
    let mut d = Driver::launch();
    d.menu("sequence.easyMode", json!({"on": true}));
    d.frames(3);
    let tl = d.expect_rect("timeline.toggle.snap");
    // a point inside the track area: to the right of the toolbar, well below the ruler
    let (x, y) = ((tl[0] + 600.0) as f32, (tl[1] + 120.0) as f32);
    d.ok("ui.move", json!({"x": x, "y": y}));
    d.frames(3);
    assert!(d.app().tl.skim.is_some(), "Easy Mode: the monitor shows the frame under the mouse");
    d.ok("ui.move", json!({"x": 5.0, "y": 5.0}));
    d.frames(3);
    assert!(d.app().tl.skim.is_none(), "off the Timeline the monitor shows the playhead again");
    d.menu("sequence.easyMode", json!({"on": false}));
    d.frames(3);
    d.ok("ui.move", json!({"x": x, "y": y}));
    d.frames(3);
    assert!(d.app().tl.skim.is_none(), "Classic Mode: no skimming");
}

#[test]
fn a_cut_while_skimming_is_made_where_the_mouse_is_not_at_the_playhead() {
    let mut d = Driver::launch();
    d.menu("sequence.easyMode", json!({"on": true}));
    d.frames(6);
    let clips = |d: &mut Driver| d.app().session.active_sequence().map(|q| q.video_tracks[0].items.len()).unwrap_or(0);
    let before = clips(&mut d);
    let snap = d.expect_rect("timeline.toggle.snap");
    d.ok("ui.move", json!({"x": (snap[0] + 700.0) as f32, "y": (snap[1] + 120.0) as f32}));
    d.frames(3);
    let skim = d.app().tl.skim.expect("skimming over the Timeline");
    let playhead = d.app().session.playhead();
    assert_ne!(skim, playhead, "the mouse is not at the playhead");
    d.ok("ui.key", json!({"key": "B", "command": true}));
    d.frames(3);
    assert_eq!(clips(&mut d), before + 1, "the clip under the mouse was cut");
    let at: Vec<_> = d.app().session.active_sequence().unwrap().video_tracks[0].items.iter().map(|i| i.start).collect();
    assert!(at.contains(&skim), "the cut is at the frame the monitor showed: {at:?} vs {skim:?}");
}

#[test]
fn the_menus_carry_the_easy_keys_so_the_native_menu_bar_does_not_take_cmd_b() {
    let mut d = Driver::launch();
    let shortcut = |d: &mut Driver, id: &str| -> Option<String> {
        let items = d.ok("ui.menu.list", json!({}));
        let item = items.as_array().unwrap().iter().find(|i| i["id"] == id).cloned()?;
        item["shortcut"].as_str().map(str::to_string)
    };
    assert_eq!(shortcut(&mut d, "file.newBin").as_deref(), Some("Cmd+B"), "Classic Mode: New Bin has Cmd+B");
    assert_eq!(shortcut(&mut d, "easy.split"), None);
    d.menu("sequence.easyMode", json!({"on": true}));
    d.frames(3);
    assert_eq!(shortcut(&mut d, "file.newBin"), None, "Easy Mode: New Bin gives up Cmd+B in the menu too");
    assert_eq!(shortcut(&mut d, "easy.split").as_deref(), Some("Cmd+B"));
    assert!(shortcut(&mut d, "easy.autoEnhance").is_some(), "the other Easy keys show in the Easy menu");
    d.menu("sequence.easyMode", json!({"on": false}));
    d.frames(3);
    assert_eq!(shortcut(&mut d, "file.newBin").as_deref(), Some("Cmd+B"), "and Classic Mode gets it back");
}
