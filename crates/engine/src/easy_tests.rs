//! Easy Mode: after an edit the Main Track has no gaps and the clips that follow its clips have
//! moved with them, in the same undo step; Classic Mode is the upstream behaviour.

use filmcraft_project::ClipId;
use serde_json::json;

use crate::Session;

struct Fx {
    s: Session,
    /// The pictures on V1 and their sounds on A1, in order.
    pictures: Vec<ClipId>,
    sounds: Vec<ClipId>,
}

fn frame(s: &Session, c: ClipId) -> i64 {
    let rate = s.sequence_rate();
    s.active_sequence().and_then(|q| q.find_item(c)).map(|(_, i)| rate.frame_at(i.start)).unwrap_or(-1)
}

/// Three 48-frame clips back to back on V1/A1 (frames 0, 48, 96), Easy Mode as asked.
fn fx(easy: bool) -> Fx {
    let mut s = Session::default();
    s.execute("file.openDemoProject", json!({})).unwrap();
    s.execute("file.newSequence", json!({"name": "Easy", "video": 2, "audio": 2})).unwrap();
    s.execute("sequence.easyMode", json!({"on": easy})).unwrap();
    let rate = s.sequence_rate();
    let item = s.project.items.values().find(|i| i.has_video() && i.has_audio() && i.as_media().is_some()).map(|i| i.id).unwrap();
    for f in [0, 48, 96] {
        s.execute("timeline.place", json!({"item": item.0, "frame": f, "sourceIn": rate.tick_of(48).0, "duration": rate.tick_of(48).0})).unwrap();
    }
    s.execute("edit.deselectAll", json!({})).unwrap();
    let q = s.active_sequence().unwrap();
    let pictures = q.video_tracks[0].items.iter().map(|i| i.id).collect();
    let sounds = q.audio_tracks[0].items.iter().map(|i| i.id).collect();
    Fx { s, pictures, sounds }
}

/// A clip on V2 starting `offset` frames into the third picture.
fn overlay(f: &mut Fx, offset: i64) -> ClipId {
    let rate = f.s.sequence_rate();
    let item = f.s.project.items.values().find(|i| i.has_video() && i.as_media().is_some()).map(|i| i.id).unwrap();
    f.s.execute("timeline.place", json!({"item": item.0, "frame": 96 + offset, "track": "V2", "audio": false, "sourceIn": 0, "duration": rate.tick_of(12).0}))
        .unwrap();
    f.s.active_sequence().unwrap().video_tracks[1].items[0].id
}

#[test]
fn easy_mode_closes_the_gap_a_delete_would_leave() {
    let mut f = fx(true);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert_eq!(frame(&f.s, f.pictures[2]), 48, "the next picture moved up");
    assert_eq!(frame(&f.s, f.sounds[2]), 48, "and its linked sound with it");
    f.s.active_sequence().unwrap().check().unwrap();
}

#[test]
fn classic_mode_leaves_the_gap() {
    let mut f = fx(false);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert_eq!(frame(&f.s, f.pictures[2]), 96, "upstream behaviour: Delete leaves a gap");
}

#[test]
fn an_attached_clip_follows_its_anchor_and_keeps_its_offset() {
    let mut f = fx(true);
    let o = overlay(&mut f, 4);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert_eq!(frame(&f.s, f.pictures[2]), 48);
    assert_eq!(frame(&f.s, o), 52, "4 frames into its anchor, as before");
    assert!(f.s.state.easy_report.followed >= 1);
}

#[test]
fn the_whole_thing_is_one_undo_step() {
    let mut f = fx(true);
    let o = overlay(&mut f, 4);
    let before = f.s.project.clone();
    let steps = f.s.history.undo.len();
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert_eq!(f.s.history.undo.len(), steps + 1, "deleting, closing the gap and moving followers is one step");
    f.s.undo();
    assert_eq!(*f.s.project, *before);
    assert_eq!(frame(&f.s, o), 100);
}

#[test]
fn unlinked_audio_on_its_own_track_stays_put() {
    let mut f = fx(true);
    let rate = f.s.sequence_rate();
    let item = f.s.project.items.values().find(|i| i.has_audio() && i.as_media().is_some()).map(|i| i.id).unwrap();
    f.s.execute("source.clear", json!({})).ok();
    f.s.execute("timeline.place", json!({"item": item.0, "frame": 100, "video": false, "track": "A2", "duration": rate.tick_of(12).0})).ok();
    let music: Vec<ClipId> = f.s.active_sequence().unwrap().audio_tracks.iter().skip(1).flat_map(|t| t.items.iter().map(|i| i.id)).collect();
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert!(!music.is_empty(), "the music clip was placed");
    for m in music {
        assert_eq!(frame(&f.s, m), 100, "a Free Clip does not follow the Main Track");
    }
}

#[test]
fn magnet_false_keeps_this_one_gap() {
    let mut f = fx(true);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({"magnet": false})).unwrap();
    assert_eq!(frame(&f.s, f.pictures[2]), 96, "the modifier key suppresses the automatic closing for this action");
    assert!(!f.s.state.easy_suppressed, "and only for this action");
    // the next edit closes it
    f.s.execute("timeline.select", json!({"clips": [f.pictures[0].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    assert_eq!(frame(&f.s, f.pictures[2]), 0);
}

#[test]
fn turning_easy_mode_on_does_not_move_anything_by_itself() {
    let mut f = fx(false);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    let before = f.s.project.clone();
    f.s.execute("sequence.easyMode", json!({"on": true})).unwrap();
    assert_eq!(*f.s.project, *before, "the switch is not an edit");
    assert!(f.s.state.easy_mode && f.s.prefs.timeline.easy_mode);
    assert!(f.s.is_enabled("easy.closeGaps"), "the gap is still there, and Close All Gaps offers to close it");
}

#[test]
fn close_all_gaps_is_one_undo_step() {
    let mut f = fx(false);
    f.s.execute("timeline.select", json!({"clips": [f.pictures[1].0]})).unwrap();
    f.s.execute("edit.clear", json!({})).unwrap();
    f.s.execute("sequence.easyMode", json!({"on": true})).unwrap();
    let before = f.s.project.clone();
    let steps = f.s.history.undo.len();
    let r = f.s.execute("easy.closeGaps", json!({})).unwrap();
    assert_eq!(r["closedGaps"], 1);
    assert_eq!(f.s.history.undo.len(), steps + 1);
    assert_eq!(frame(&f.s, f.pictures[2]), 48);
    assert!(!f.s.is_enabled("easy.closeGaps"), "nothing left to close");
    f.s.undo();
    assert_eq!(*f.s.project, *before);
}

#[test]
fn easy_split_cuts_at_the_playhead_without_a_gap() {
    let mut f = fx(true);
    let rate = f.s.sequence_rate();
    f.s.execute("easy.split", json!({"time": rate.tick_of(24).0})).unwrap();
    let q = f.s.active_sequence().unwrap();
    let v1 = &q.video_tracks[0].items;
    assert_eq!(v1.len(), 4);
    assert_eq!(v1[0].end(), v1[1].start, "no frame between the two parts");
    q.check().unwrap();
}

#[test]
fn the_easy_mode_switch_persists_in_the_preferences() {
    let mut s = Session::default();
    s.execute("sequence.easyMode", json!({"on": false})).unwrap();
    assert!(!s.prefs.timeline.easy_mode && !s.state.easy_mode);
    s.execute("sequence.easyMode", json!({})).unwrap();
    assert!(s.prefs.timeline.easy_mode && s.state.easy_mode, "without `on` it toggles");
}

// ---------------------------------------------------------------------------------------------
// The one-click tools, on a source that returns the pictures and sound the tests choose
// ---------------------------------------------------------------------------------------------

mod tools {
    use std::sync::Arc;

    use filmcraft_frame::{AudioBuffer, VideoFrame};
    use filmcraft_media::generators::GeneratorSource;
    use filmcraft_media::{DemoScene, FrameRequest, Generator, MediaInfo, MediaSource};
    use filmcraft_project::ClipId;
    use serde_json::json;

    use crate::Session;

    /// A media source with a fixed picture and sound (16 kHz, as the silence search asks).
    struct Fake {
        inner: GeneratorSource,
        picture: Arc<VideoFrame>,
        audio: Vec<f32>,
    }

    impl MediaSource for Fake {
        fn info(&self) -> &MediaInfo {
            self.inner.info()
        }
        fn video_frame(&self, _: FrameRequest) -> filmcraft_media::Result<Arc<VideoFrame>> {
            Ok(self.picture.clone())
        }
        fn audio(&self, start: i64, frames: usize, rate: u32) -> filmcraft_media::Result<AudioBuffer> {
            let from = usize::try_from(start).unwrap_or(0).min(self.audio.len());
            let to = (from + frames).min(self.audio.len());
            Ok(AudioBuffer { sample_rate: rate, channels: vec![self.audio[from..to].to_vec()] })
        }
    }

    fn picture(w: u32, h: u32, bg: [u8; 3], fg: [u8; 3], rect: (u32, u32, u32, u32)) -> Arc<VideoFrame> {
        let mut d = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let c = if x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3 { fg } else { bg };
                d.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Arc::new(VideoFrame::rgba8(w, h, d))
    }

    /// One 72-frame (3 s) clip on V1 (and its sound on A1) whose media is [`Fake`].
    fn session(picture: Arc<VideoFrame>, audio: Vec<f32>) -> (Session, ClipId, ClipId) {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        s.execute("file.newSequence", json!({"name": "Tools", "video": 2, "audio": 1})).unwrap();
        s.execute("sequence.easyMode", json!({"on": true})).unwrap();
        let rate = s.sequence_rate();
        let item = s.project.items.values().find(|i| i.has_video() && i.has_audio() && i.as_media().is_some()).map(|i| i.id).unwrap();
        let inner = GeneratorSource::new(Generator::Demo(DemoScene::Aurora), 192, 108, rate, rate.tick_of(240));
        s.media.insert(item, Arc::new(Fake { inner, picture, audio }));
        s.execute("timeline.place", json!({"item": item.0, "frame": 0, "sourceIn": 0, "duration": rate.tick_of(72).0})).unwrap();
        s.execute("edit.deselectAll", json!({})).unwrap();
        let q = s.active_sequence().unwrap();
        let (v, a) = (q.video_tracks[0].items[0].id, q.audio_tracks[0].items[0].id);
        (s, v, a)
    }

    fn tone(seconds: f64, amp: f32) -> Vec<f32> {
        (0..(16_000.0 * seconds) as usize).map(|i| amp * (i as f32 * 0.3).sin()).collect()
    }

    fn speech_with_a_pause() -> Vec<f32> {
        let mut a = tone(1.0, 0.5);
        a.extend(vec![0.0; 16_000]);
        a.extend(tone(1.0, 0.5));
        a
    }

    fn effect_param(s: &Session, clip: ClipId, effect: &str, param: &str) -> Option<f64> {
        let (_, it) = s.active_sequence()?.find_item(clip)?;
        match it.effects.iter().find(|e| e.effect == effect)?.param(param)?.value {
            filmcraft_project::ParamValue::Float(v) => Some(v),
            _ => None,
        }
    }

    #[test]
    fn auto_enhance_brightens_a_dark_clip_in_one_undo_step() {
        let (mut s, v, _) = session(picture(64, 36, [40, 40, 40], [40, 40, 40], (0, 0, 0, 0)), tone(3.0, 0.3));
        let before = s.project.clone();
        let steps = s.history.undo.len();
        s.execute("easy.autoEnhance", json!({"clips": [v.0]})).unwrap();
        assert!(effect_param(&s, v, "lumetri", "exposure").unwrap() > 0.0, "a dark clip gets a positive exposure");
        assert_eq!(s.history.undo.len(), steps + 1, "applying the effect and setting four values is one step");
        s.undo();
        assert_eq!(*s.project, *before);
    }

    #[test]
    fn auto_enhance_refuses_audio_and_nothing_selected() {
        let (mut s, _, a) = session(picture(64, 36, [40, 40, 40], [40, 40, 40], (0, 0, 0, 0)), tone(3.0, 0.3));
        assert!(s.execute("easy.autoEnhance", json!({"clips": [a.0]})).is_err(), "sound has no picture to enhance");
        assert!(!s.is_enabled("easy.autoEnhance"), "nothing is selected");
    }

    #[test]
    fn slow_zoom_keyframes_the_scale_from_100_up() {
        let (mut s, v, _) = session(picture(64, 36, [90, 90, 90], [90, 90, 90], (0, 0, 0, 0)), vec![]);
        let steps = s.history.undo.len();
        s.execute("easy.kenBurns", json!({"clips": [v.0], "zoom": 120})).unwrap();
        let (_, it) = s.active_sequence().unwrap().find_item(v).unwrap();
        let keys = &it.effects.iter().find(|e| e.effect == "motion").unwrap().param("scale").unwrap().keyframes;
        assert_eq!(keys.len(), 2);
        assert_eq!(s.history.undo.len(), steps + 1);
        s.undo();
        let (_, it) = s.active_sequence().unwrap().find_item(v).unwrap();
        assert!(it.effects.iter().find(|e| e.effect == "motion").unwrap().param("scale").unwrap().keyframes.is_empty());
        assert!(s.execute("easy.kenBurns", json!({"clips": [v.0], "zoom": 900})).is_err(), "out of range");
    }

    #[test]
    fn a_still_edited_in_gets_a_slow_zoom_as_part_of_the_same_step() {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        s.execute("file.newSequence", json!({"name": "Stills", "video": 1, "audio": 1})).unwrap();
        s.execute("sequence.easyMode", json!({"on": true})).unwrap();
        let rate = s.sequence_rate();
        let item = s.project.items.values().find(|i| i.has_video() && i.as_media().is_some()).map(|i| i.id).unwrap();
        // the same media, declared a still image
        std::sync::Arc::make_mut(&mut s.project).items.get_mut(&item).and_then(|i| i.as_media_mut()).unwrap().info.kind = filmcraft_media::MediaKind::Still;
        let steps = s.history.undo.len();
        s.execute("timeline.place", json!({"item": item.0, "frame": 0, "duration": rate.tick_of(48).0, "audio": false})).unwrap();
        let clip = s.active_sequence().unwrap().video_tracks[0].items[0].id;
        let (_, it) = s.active_sequence().unwrap().find_item(clip).unwrap();
        assert_eq!(it.effects.iter().find(|e| e.effect == "motion").unwrap().param("scale").unwrap().keyframes.len(), 2);
        assert_eq!(s.history.undo.len(), steps + 1, "placing and zooming is one undo step");
        s.undo();
        assert!(s.active_sequence().unwrap().video_tracks[0].items.is_empty());
        // Classic Mode and the setting both leave stills alone
        s.execute("sequence.easyMode", json!({"on": false})).unwrap();
        s.execute("timeline.place", json!({"item": item.0, "frame": 0, "duration": rate.tick_of(48).0, "audio": false})).unwrap();
        let clip = s.active_sequence().unwrap().video_tracks[0].items[0].id;
        let (_, it) = s.active_sequence().unwrap().find_item(clip).unwrap();
        assert!(it.effects.iter().find(|e| e.effect == "motion").unwrap().param("scale").unwrap().keyframes.is_empty());
    }

    #[test]
    fn remove_silence_cuts_the_pause_and_closes_up() {
        let (mut s, v, _) = session(picture(64, 36, [90, 90, 90], [90, 90, 90], (0, 0, 0, 0)), speech_with_a_pause());
        let rate = s.sequence_rate();
        let steps = s.history.undo.len();
        let before = s.project.clone();
        let r = s.execute("easy.removeSilence", json!({"clips": [v.0], "keepSeconds": 0.1})).unwrap();
        assert_eq!(r["removed"], 1);
        let q = s.active_sequence().unwrap();
        let total: i64 = q.video_tracks[0].items.iter().map(|i| rate.frame_at(i.duration)).sum();
        // 3 s minus about 0.8 s (the 1 s pause less 0.1 s kept on each side)
        assert!((total - (72 - 19)).abs() <= 3, "{total} frames left");
        assert_eq!(q.video_tracks[0].items.len(), 2, "two clips remain, back to back");
        assert_eq!(q.video_tracks[0].items[0].end(), q.video_tracks[0].items[1].start);
        assert_eq!(q.audio_tracks[0].items.iter().map(|i| rate.frame_at(i.duration)).sum::<i64>(), total, "the sound was cut with the picture");
        q.check().unwrap();
        assert_eq!(s.history.undo.len(), steps + 1, "every cut is part of one step");
        s.undo();
        assert_eq!(*s.project, *before);
    }

    #[test]
    fn remove_silence_in_sound_without_pauses_does_nothing() {
        let (mut s, v, _) = session(picture(64, 36, [90, 90, 90], [90, 90, 90], (0, 0, 0, 0)), tone(3.0, 0.5));
        let steps = s.history.undo.len();
        let r = s.execute("easy.removeSilence", json!({"clips": [v.0]})).unwrap();
        assert_eq!(r["removed"], 0);
        assert_eq!(s.history.undo.len(), steps);
    }

    #[test]
    fn a_click_on_a_subject_adds_one_mask_and_one_undo_step() {
        let pic = picture(192, 108, [20, 30, 200], [220, 40, 40], (48, 27, 144, 81));
        let (mut s, v, _) = session(pic, vec![]);
        let steps = s.history.undo.len();
        let before = s.project.clone();
        let r = s.execute("easy.cutout", json!({"clip": v.0, "x": 0.5, "y": 0.5, "track": false})).unwrap();
        assert!(r["vertices"].as_u64().unwrap() >= 4);
        let (_, it) = s.active_sequence().unwrap().find_item(v).unwrap();
        assert_eq!(it.effects.iter().find(|e| e.effect == "opacity").unwrap().masks.len(), 1);
        assert_eq!(s.history.undo.len(), steps + 1, "outline, mask and feather are one step");
        s.undo();
        assert_eq!(*s.project, *before);
    }

    #[test]
    fn hostile_arguments_are_refused_and_change_nothing() {
        let (mut s, v, a) = session(picture(64, 36, [100, 100, 100], [200, 50, 50], (16, 9, 48, 27)), speech_with_a_pause());
        let before = s.project.clone();
        let steps = s.history.undo.len();
        let bad = [
            ("easy.cutout", json!({"clip": v.0, "x": 5.0, "y": 0.5})),
            ("easy.cutout", json!({"clip": v.0, "x": -1.0, "y": 0.5})),
            ("easy.cutout", json!({"clip": v.0, "x": "left", "y": 0.5})),
            ("easy.cutout", json!({"clip": 999_999, "x": 0.5, "y": 0.5})),
            ("easy.removeSilence", json!({"clips": [v.0], "thresholdDb": 12.0})),
            ("easy.removeSilence", json!({"clips": [v.0], "minSeconds": 0.0})),
            ("easy.removeSilence", json!({"clips": [v.0], "keepSeconds": -3.0})),
            ("easy.removeSilence", json!({"clips": [999_999]})),
            ("easy.kenBurns", json!({"clips": [v.0], "zoom": 99.0})),
            ("easy.kenBurns", json!({"clips": [999_999]})),
            ("easy.autoEnhance", json!({"clips": [a.0]})),
            ("easy.autoEnhance", json!({"clips": [999_999]})),
        ];
        for (id, params) in bad {
            assert!(s.execute(id, params.clone()).is_err(), "{id} {params}");
        }
        assert_eq!(*s.project, *before, "a refused command changes nothing");
        assert_eq!(s.history.undo.len(), steps, "and leaves no undo step");
    }

    #[test]
    fn a_click_where_nothing_stands_out_changes_nothing() {
        let (mut s, v, _) = session(picture(64, 36, [100, 100, 100], [100, 100, 100], (0, 0, 0, 0)), vec![]);
        let before = s.project.clone();
        let steps = s.history.undo.len();
        assert!(s.execute("easy.cutout", json!({"clip": v.0, "x": 0.5, "y": 0.5})).is_err());
        assert_eq!(*s.project, *before);
        assert_eq!(s.history.undo.len(), steps);
        assert!(s.execute("easy.cutout", json!({"clip": v.0, "x": 0.5})).is_err(), "needs both coordinates");
    }
}

#[test]
fn auto_transitions_put_a_dissolve_on_a_new_cut_between_shots_and_not_on_a_split() {
    let mut s = Session::default();
    s.execute("file.openDemoProject", json!({})).unwrap();
    s.execute("file.newSequence", json!({"name": "Cuts", "video": 1, "audio": 1})).unwrap();
    s.execute("sequence.easyMode", json!({"on": true})).unwrap();
    s.execute("prefs.set", json!({"key": "timeline.easyAutoTransitions", "value": true})).unwrap();
    let rate = s.sequence_rate();
    let items: Vec<_> = s.project.items.values().filter(|i| i.has_video() && i.as_media().is_some()).map(|i| i.id).take(2).collect();
    let place = |s: &mut Session, item: filmcraft_project::ItemId, f: i64| {
        s.execute("timeline.place", json!({"item": item.0, "frame": f, "sourceIn": rate.tick_of(24).0, "duration": rate.tick_of(48).0, "audio": false}))
            .unwrap();
    };
    place(&mut s, items[0], 0);
    assert!(s.active_sequence().unwrap().video_tracks[0].transitions.is_empty(), "no cut yet");
    let steps = s.history.undo.len();
    place(&mut s, items[1], 48);
    assert_eq!(s.active_sequence().unwrap().video_tracks[0].transitions.len(), 1, "a new shot next to another gets a dissolve");
    assert_eq!(s.history.undo.len(), steps + 1, "placing and the dissolve are one undo step");
    // a split is not a new shot
    s.execute("easy.split", json!({"time": rate.tick_of(24).0})).unwrap();
    assert_eq!(s.active_sequence().unwrap().video_tracks[0].transitions.len(), 1);
    s.undo();
    s.undo();
    assert!(s.active_sequence().unwrap().video_tracks[0].transitions.is_empty());
    // off by default for the next session: the setting
    s.execute("prefs.set", json!({"key": "timeline.easyAutoTransitions", "value": false})).unwrap();
    place(&mut s, items[1], 48);
    assert!(s.active_sequence().unwrap().video_tracks[0].transitions.is_empty());
}
