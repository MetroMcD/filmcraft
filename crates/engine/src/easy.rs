//! Easy Mode commands (FilmCraft Easy): the switch, Close All Gaps, Split at Playhead and the
//! one-click tools Ken Burns, Auto Enhance, Remove Silence and Magnetic Mask.
//!
//! The editing behaviour itself, a gapless Main Track whose Attached Clips follow it, is
//! [`filmcraft_edit::easy`]; [`Session::edit_sequence_as`] runs it after every edit of a sequence
//! while `state.easy_mode` is on (unless the command carried `"magnet": false`). The picture and
//! sound analysis behind the one-click tools is in [`crate::easy_analysis`].
//!
//! | Id | Menu | Default key |
//! |---|---|---|
//! Every command is in the Easy menu. Their keys are not default shortcuts: they are bound only
//! while Easy Mode is on (`menus::EASY_KEYS` in the UI), so Classic Mode keeps upstream's keys.
//!
//! | Id | Does |
//! |---|---|
//! | `sequence.easyMode` | switch Easy Mode on or off |
//! | `easy.closeGaps` | close every gap on the Main Track |
//! | `easy.split` | split at the playhead |
//! | `easy.kenBurns` | slow zoom on the selected clips |
//! | `easy.autoEnhance` | brightness, contrast and colour balance from the picture |
//! | `easy.removeSilence` | cut the pauses out of speech |
//! | `easy.cutout` | outline the subject under a click as a tracked mask |
//! | `easy.duckMusic`, `easy.matchLoudness`, `easy.addChapter`, `easy.lowerThird`, `easy.reframe`, `easy.dissolve` | existing tools under plain names |

use std::sync::Arc;

use filmcraft_edit as edit;
use filmcraft_frame::VideoFrame;
use filmcraft_media::FrameRequest;
use filmcraft_project::ClipId;
use filmcraft_time::{Tick, TimeRange};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, NamedKeys, always, bad, bool_p, clips_p, has_seq};
use crate::easy_analysis::{corrections, frame_stats, silent_ranges};
use crate::{EngineError, Result, Session};

type Enabled = fn(&Session) -> std::result::Result<(), String>;
type Run = fn(&mut Session, &Value) -> Result<Value>;

fn spec(
    id: &'static str,
    label: &'static str,
    menu: &'static [&'static str],
    shortcut: Option<&'static str>,
    params: &'static str,
    enabled: Enabled,
    run: Run,
) -> CommandSpec {
    CommandSpec { id, label, menu, shortcut, params, enabled, run, journal: true, named: NamedKeys::NONE }
}

/// Insert this module's commands into the registry, after Linked Selection (the Easy menu's
/// own order is the order here).
pub(crate) fn splice(v: &mut Vec<CommandSpec>) {
    let at = v.iter().position(|c| c.id == "sequence.linkedSelection").map(|i| i + 1).unwrap_or(v.len());
    for (k, c) in commands().into_iter().enumerate() {
        v.insert(at + k, c);
    }
}

fn other(msg: impl Into<String>) -> EngineError {
    EngineError::Other(msg.into())
}

fn has_main_gaps(s: &Session) -> std::result::Result<(), String> {
    has_seq(s)?;
    let q = s.active_sequence().ok_or("no sequence is open")?;
    if edit::easy::main_track_gaps(q).is_empty() { Err("the Main Track has no gaps".into()) } else { Ok(()) }
}

fn has_selection(s: &Session) -> std::result::Result<(), String> {
    has_seq(s)?;
    if s.state.selection.is_empty() { Err("select a clip first".into()) } else { Ok(()) }
}

fn commands() -> Vec<CommandSpec> {
    vec![
        spec("sequence.easyMode", "Easy Mode", &["Easy"], None, r#"{"on":bool?}"#, always, |s, p| {
            // the preference is the source of truth: it persists, and `set_prefs` mirrors it into
            // the session state
            let on = bool_p(p, "on").unwrap_or(!s.prefs.timeline.easy_mode);
            let mut next = s.prefs.clone();
            next.timeline.easy_mode = on;
            s.set_prefs(next).map_err(|e| other(format!("saving preferences: {e}")))?;
            // a session without a preferences file still follows the switch
            s.state.easy_mode = on;
            Ok(json!({"easyMode": s.state.easy_mode}))
        }),
        spec("easy.closeGaps", "Close All Gaps", &["Easy"], None, "{}", has_main_gaps, |s, _| {
            let r = s.edit_sequence("Close All Gaps", |q, _, _| edit::easy::close_all_main_gaps(q).ok_or(other("the Main Track has no gaps")))?;
            // Easy Mode's own pass after the edit found nothing left to do and reset the report
            s.state.easy_report = r;
            Ok(json!({"closedGaps": r.closed_gaps, "followed": r.followed, "stayed": r.stayed}))
        }),
        spec("easy.split", "Split at Playhead", &["Easy"], None, r#"{"time":ticks?}"#, has_seq, |s, p| s.execute("sequence.addEdit", p.clone())),
        spec("easy.kenBurns", "Slow Zoom", &["Easy"], None, r#"{"clips":[id]?,"zoom":percent?=115,"direction":"in"|"out"?}"#, has_selection, |s, p| {
            let clips = clips_p(s, p);
            let zoom = p.get("zoom").and_then(Value::as_f64).unwrap_or(115.0);
            if !(100.0..=400.0).contains(&zoom) {
                return Err(bad("easy.kenBurns", "`zoom` is a percentage from 100 to 400"));
            }
            let out = p.get("direction").and_then(Value::as_str) == Some("out");
            let n = s.edit_group("Slow Zoom", |s| ken_burns(s, &clips, zoom, out))?;
            if n == 0 {
                return Err(bad("easy.kenBurns", "the clips are too short for a zoom"));
            }
            Ok(json!({"clips": n}))
        }),
        spec("easy.autoEnhance", "Auto Enhance", &["Easy"], None, r#"{"clips":[id]?}"#, has_selection, |s, p| {
            let clips = clips_p(s, p);
            let n = s.edit_group("Auto Enhance", |s| auto_enhance(s, &clips))?;
            Ok(json!({"clips": n}))
        }),
        spec(
            "easy.removeSilence",
            "Remove Silence",
            &["Easy"],
            None,
            r#"{"clips":[id]?,"thresholdDb":-40?,"minSeconds":0.4?,"keepSeconds":0.1?}"#,
            has_selection,
            |s, p| {
                let clips = clips_p(s, p);
                let db = p.get("thresholdDb").and_then(Value::as_f64).unwrap_or(-40.0);
                let min = p.get("minSeconds").and_then(Value::as_f64).unwrap_or(0.4);
                let keep = p.get("keepSeconds").and_then(Value::as_f64).unwrap_or(0.1);
                if !(-100.0..=0.0).contains(&db) || !(0.05..=60.0).contains(&min) || !(0.0..=5.0).contains(&keep) {
                    return Err(bad("easy.removeSilence", "`thresholdDb` is -100..0, `minSeconds` 0.05..60, `keepSeconds` 0..5"));
                }
                let removed = remove_silence(s, &clips, db, min, keep)?;
                Ok(json!({"removed": removed}))
            },
        ),
        spec(
            "easy.cutout",
            "Magnetic Mask",
            &["Easy"],
            None,
            r#"{"clip":id?,"x":0..1,"y":0..1,"in":"picture"|"sequence"?="picture" (what x and y are fractions of: the clip's own picture, or the sequence frame it sits in),"time":ticks?,"feather":px?=6,"track":bool?=true}"#,
            has_selection,
            |s, p| {
                let x =
                    p.get("x").and_then(Value::as_f64).ok_or_else(|| bad("easy.cutout", "need `x`, where in the picture to click (0 = left, 1 = right)"))?;
                let y =
                    p.get("y").and_then(Value::as_f64).ok_or_else(|| bad("easy.cutout", "need `y`, where in the picture to click (0 = top, 1 = bottom)"))?;
                let clip = crate::commands::clip_p(p, "clip")
                    .or_else(|| s.state.selection.first().copied())
                    .ok_or_else(|| bad("easy.cutout", "select a clip first"))?;
                let feather = p.get("feather").and_then(Value::as_f64).unwrap_or(6.0).clamp(0.0, 200.0);
                let time = p.get("time").and_then(Value::as_i64).map(Tick);
                let track = bool_p(p, "track").unwrap_or(true);
                let in_sequence = p.get("in").and_then(Value::as_str) == Some("sequence");
                let r = s.edit_group("Magnetic Mask", |s| cutout(s, clip, (x, y), in_sequence, time, feather, track))?;
                Ok(r)
            },
        ),
        // the tools that were already there, under plain names
        spec("easy.duckMusic", "Lower Music Under Speech", &["Easy"], None, r#"{"clips":[id]?}"#, has_seq, |s, p| {
            s.execute("essentialSound.generateDucking", p.clone())
        }),
        spec("easy.matchLoudness", "Match Loudness", &["Easy"], None, r#"{"clips":[id]?,"target":lufs?}"#, has_seq, |s, p| {
            s.execute("essentialSound.autoMatch", p.clone())
        }),
        spec("easy.addChapter", "Add Chapter", &["Easy"], None, r#"{"time":ticks?,"name":str?}"#, has_seq, |s, p| s.execute("markers.addChapter", p.clone())),
        spec("easy.lowerThird", "Add Lower Third", &["Easy"], None, r#"{"template":str?="lower-third-slab"}"#, has_seq, |s, p| {
            let mut q = p.clone();
            if q.get("template").is_none() {
                q["template"] = json!("lower-third-slab");
            }
            s.execute("graphics.template.apply", q)
        }),
        spec("easy.reframe", "Reframe Picture", &["Easy"], None, r#"{"clips":[id]?}"#, has_selection, |s, p| {
            s.execute("effects.apply", json!({"clips": clips_p(s, p).iter().map(|c| c.0).collect::<Vec<_>>(), "effect": "auto_reframe"}))
        }),
        spec("easy.dissolve", "Add Dissolve", &["Easy"], None, r#"{"clips":[id]?}"#, has_seq, |s, p| {
            s.execute("sequence.applyDefaultTransitionsToSelection", p.clone())
        }),
    ]
}

// ---------------------------------------------------------------------------------------------
// Slow zoom (Ken Burns)
// ---------------------------------------------------------------------------------------------

/// Keyframe Motion ▸ Scale from 100 % to `zoom` % over each clip (`out`: the other way). Returns
/// how many clips got it. The caller makes it one undo step.
fn ken_burns(s: &mut Session, clips: &[ClipId], zoom: f64, out: bool) -> Result<usize> {
    let frame = s.sequence_rate().frame_duration();
    let (from, to) = if out { (zoom, 100.0) } else { (100.0, zoom) };
    let mut done = 0;
    for c in clips {
        let Some((start, end)) = s.active_sequence().and_then(|q| q.find_item(*c)).map(|(_, i)| (i.start, i.end())) else { continue };
        if end - start < frame + frame {
            continue;
        }
        for (value, at) in [(from, start), (to, end - frame)] {
            s.execute("effects.setParam", json!({"clip": c.0, "effect": "motion", "param": "scale", "value": value, "time": at.0, "keyframe": true}))?;
        }
        done += 1;
    }
    Ok(done)
}

/// After a command made new clips: a still image among them gets a slow zoom, folded into the
/// command's own undo step. Does nothing unless Easy Mode and its "slow zoom for stills" setting
/// are on, and never fails the command that made the clips.
pub(crate) fn auto_ken_burns(s: &mut Session, first_new_id: u64) {
    if !(s.state.easy_mode && s.prefs.timeline.easy_ken_burns) {
        return;
    }
    let is_still = |s: &Session, item| s.project.item(item).and_then(|i| i.as_media()).is_some_and(|m| m.info.kind == filmcraft_media::MediaKind::Still);
    let new: Vec<ClipId> = s
        .active_sequence()
        .map(|q| {
            q.video_tracks
                .iter()
                .flat_map(|t| t.items.iter())
                .filter(|i| i.id.0 >= first_new_id && is_still(s, i.item))
                .filter(|i| !i.effects.iter().any(|e| e.effect == "motion" && e.param("scale").is_some_and(|p| !p.keyframes.is_empty())))
                .map(|i| i.id)
                .collect()
        })
        .unwrap_or_default();
    if new.is_empty() {
        return;
    }
    let steps = s.history.undo.len();
    // as a command run by a command: not the outermost one, so no toast, no report reset, no recursion
    s.exec_depth += 1;
    let r = ken_burns(s, &new, 115.0, false);
    s.exec_depth -= 1;
    // the zoom belongs to the step the command already made
    s.history.undo.truncate(steps);
    s.history.merge_key = None;
    if let Err(e) = r {
        s.log.push(crate::panels::Level::Warning, "easy.kenBurns", format!("slow zoom for a still image: {e}"));
    }
}

// ---------------------------------------------------------------------------------------------
// Automatic transitions
// ---------------------------------------------------------------------------------------------

/// The cuts of the Main Track: pairs of clips that meet.
pub(crate) fn main_cuts(s: &Session) -> std::collections::HashSet<(ClipId, ClipId)> {
    let Some(main) = s.active_sequence().and_then(|q| q.video_tracks.first()) else { return Default::default() };
    main.items.windows(2).filter(|w| w[0].end() == w[1].start).map(|w| (w[0].id, w[1].id)).collect()
}

/// Whether Easy Mode adds a transition at every new cut of the Main Track (the setting is on).
pub(crate) fn wants_auto_transitions(s: &Session) -> bool {
    s.state.easy_mode && s.prefs.timeline.easy_auto_transitions
}

/// After a command: put the default video transition at the cuts of the Main Track that did not
/// exist before it, folded into the command's own undo step. A cut inside one continuous piece of
/// media (a split) is not a new shot and gets none.
pub(crate) fn auto_transitions(s: &mut Session, before: &std::collections::HashSet<(ClipId, ClipId)>) {
    let Some(main) = s.active_sequence().and_then(|q| q.video_tracks.first()) else { return };
    let mut at: Vec<ClipId> = Vec::new();
    for w in main.items.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let continuous = a.item == b.item && a.source_in + a.duration == b.source_in;
        let has = main.transitions.iter().any(|t| t.to == Some(b.id) || t.from == Some(a.id));
        if a.end() == b.start && !before.contains(&(a.id, b.id)) && !continuous && !has {
            at.push(b.id);
        }
    }
    if at.is_empty() {
        return;
    }
    let steps = s.history.undo.len();
    s.exec_depth += 1;
    let mut failed = None;
    for c in at {
        if let Err(e) = s.execute("sequence.applyVideoTransition", json!({"clip": c.0, "edge": "in"})) {
            failed = Some(e);
            break;
        }
    }
    s.exec_depth -= 1;
    s.history.undo.truncate(steps);
    s.history.merge_key = None;
    if let Some(e) = failed {
        s.log.push(crate::panels::Level::Warning, "sequence.applyVideoTransition", format!("automatic transition: {e}"));
    }
}

// ---------------------------------------------------------------------------------------------
// Auto Enhance
// ---------------------------------------------------------------------------------------------

/// A picture of `clip` (at sequence time `at`, default its middle) and the size of its source.
fn clip_picture(s: &Session, clip: ClipId, at: Option<Tick>) -> Result<(Arc<VideoFrame>, (u32, u32))> {
    let q = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let (_, it) = q.find_item(clip).ok_or(edit::EditError::NoItem(clip))?;
    let last = (it.end() - Tick(1)).max(it.start);
    let t = at.unwrap_or(Tick(it.start.0 + it.duration.0 / 2)).clamp(it.start, last);
    let src = s.media.source_for(&s.project, it.item, &*s.services).ok_or_else(|| other(format!("the media of clip {} is not available", clip.0)))?;
    let frame =
        src.video_frame(FrameRequest { time: it.source_time_at(t), scale: 0.5 }).map_err(|e| other(format!("reading the picture of clip {}: {e}", clip.0)))?;
    let size = s.project.source_size(it.item).unwrap_or((frame.width, frame.height));
    Ok((frame, size))
}

fn auto_enhance(s: &mut Session, clips: &[ClipId]) -> Result<usize> {
    let mut done = 0;
    for c in clips {
        let is_video = s.active_sequence().and_then(|q| q.find_item(*c)).is_some_and(|(t, _)| q_is_video(s, t));
        if !is_video {
            continue;
        }
        let (frame, _) = clip_picture(s, *c, None)?;
        let stats = frame_stats(&frame).ok_or_else(|| other("Auto Enhance does not read this clip's pixel format yet"))?;
        let k = corrections(&stats);
        let has = s.active_sequence().and_then(|q| q.find_item(*c)).is_some_and(|(_, i)| i.effects.iter().any(|e| e.effect == "lumetri"));
        if !has {
            s.execute("effects.apply", json!({"clips": [c.0], "effect": "lumetri"}))?;
        }
        for (param, value) in [("exposure", k.exposure), ("contrast", k.contrast), ("temperature", k.temperature), ("tint", k.tint)] {
            s.execute("effects.setParam", json!({"clip": c.0, "effect": "lumetri", "param": param, "value": value}))?;
        }
        done += 1;
    }
    if done == 0 {
        return Err(bad("easy.autoEnhance", "select video clips"));
    }
    Ok(done)
}

fn q_is_video(s: &Session, track: filmcraft_project::TrackId) -> bool {
    s.active_sequence().is_some_and(|q| q.video_tracks.iter().any(|t| t.id == track))
}

// ---------------------------------------------------------------------------------------------
// Remove Silence
// ---------------------------------------------------------------------------------------------

/// Longest stretch of one clip's sound that is read for the silence search, in seconds.
const MAX_SILENCE_SECONDS: f64 = 1800.0;
/// Sample rate the sound is read at for the search.
const SILENCE_RATE: u32 = 16_000;

fn remove_silence(s: &mut Session, clips: &[ClipId], db: f64, min: f64, keep: f64) -> Result<usize> {
    let rate = s.sequence_rate();
    let mut total = 0;
    let mut targets_done: Vec<ClipId> = Vec::new();
    for c in clips {
        // the sound to listen to: the clip itself if it is audio, else its linked audio clip
        let Some(audio) = audio_clip_for(s, *c) else { continue };
        if targets_done.contains(&audio.id) {
            continue;
        }
        targets_done.push(audio.id);
        if audio.speed != 1.0 || audio.reverse || audio.frame_hold.is_some() {
            return Err(bad("easy.removeSilence", "the clip plays at another speed: reset its speed first"));
        }
        if audio.duration.seconds() > MAX_SILENCE_SECONDS {
            return Err(bad("easy.removeSilence", "the clip is longer than 30 minutes: cut it into shorter ones first"));
        }
        let src = s.media.source_for(&s.project, audio.item, &*s.services).ok_or_else(|| other("the media of this clip is not available"))?;
        let first = (audio.source_in.seconds() * SILENCE_RATE as f64).round() as i64;
        let frames = (audio.duration.seconds() * SILENCE_RATE as f64).round() as usize;
        let mut mono: Vec<f32> = Vec::with_capacity(frames);
        let chunk = SILENCE_RATE as usize * 30;
        while mono.len() < frames {
            let want = chunk.min(frames - mono.len());
            let buf =
                src.audio_stream(audio.audio_stream, first + mono.len() as i64, want, SILENCE_RATE).map_err(|e| other(format!("reading the sound: {e}")))?;
            let got = buf.frames();
            if got == 0 {
                break;
            }
            let n = buf.channels.len().max(1) as f32;
            mono.extend((0..got).map(|i| buf.channels.iter().map(|c| c[i]).sum::<f32>() / n));
        }
        let found = silent_ranges(&[mono], SILENCE_RATE, db, min, keep);
        // sample ranges → whole-frame ranges on the timeline, last first so earlier ones stay valid
        let mut ranges: Vec<TimeRange> = Vec::new();
        for (a, b) in found {
            let t0 = audio.start + Tick::from_seconds_f64(a as f64 / SILENCE_RATE as f64);
            let t1 = audio.start + Tick::from_seconds_f64(b as f64 / SILENCE_RATE as f64);
            let f0 = rate.frame_at(t0) + i64::from(rate.tick_of(rate.frame_at(t0)) < t0);
            let f1 = rate.frame_at(t1);
            if f1 > f0 {
                ranges.push(TimeRange::from_bounds(rate.tick_of(f0), rate.tick_of(f1)));
            }
        }
        if ranges.is_empty() {
            continue;
        }
        ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
        let tracks = tracks_of_clip_and_partners(s, &audio);
        let n = ranges.len();
        s.edit_sequence("Remove Silence", move |q, ctx, _| {
            for r in &ranges {
                edit::extract(q, &tracks, *r, ctx);
            }
            Ok(())
        })?;
        total += n;
    }
    if targets_done.is_empty() {
        return Err(bad("easy.removeSilence", "select clips with sound"));
    }
    Ok(total)
}

/// The audio clip whose sound `clip` stands for: itself if it is on an audio track, otherwise the
/// first audio clip linked to it.
fn audio_clip_for(s: &Session, clip: ClipId) -> Option<filmcraft_project::TrackItem> {
    let q = s.active_sequence()?;
    let (track, it) = q.find_item(clip)?;
    if q.audio_tracks.iter().any(|t| t.id == track) {
        return Some(it.clone());
    }
    let link = it.link?;
    q.audio_tracks.iter().flat_map(|t| t.items.iter()).find(|a| a.link == Some(link)).cloned()
}

/// The audio clip's own track and the tracks of the clips linked to it, so the cut keeps picture
/// and sound together.
fn tracks_of_clip_and_partners(s: &Session, audio: &filmcraft_project::TrackItem) -> Vec<filmcraft_project::TrackId> {
    let Some(q) = s.active_sequence() else { return Vec::new() };
    let mut out = Vec::new();
    for t in q.all_tracks() {
        if t.items.iter().any(|i| i.id == audio.id || (audio.link.is_some() && i.link == audio.link)) {
            out.push(t.id);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Magnetic Mask
// ---------------------------------------------------------------------------------------------

/// Click on a subject: outline it, add the outline as an opacity mask of the clip and, unless
/// `track` is off, follow it through the clip. The caller makes it one undo step.
fn cutout(s: &mut Session, clip: ClipId, at: (f64, f64), in_sequence: bool, time: Option<Tick>, feather: f64, track: bool) -> Result<Value> {
    let (frame, source) = clip_picture(s, clip, time)?;
    let (fw, fh) = s.active_sequence().map(|q| (q.settings.width as f64, q.settings.height as f64)).ok_or(EngineError::NoSequence)?;
    let (sw, sh) = (source.0.max(1) as f64, source.1.max(1) as f64);
    // the picture sits fitted and centred in the sequence frame (a clip with its Motion left alone)
    let fit = (fw / sw).min(fh / sh);
    let (ox, oy) = ((fw - sw * fit) / 2.0, (fh - sh * fit) / 2.0);
    // a click in the sequence frame, as a fraction of the clip's own picture
    let at = if in_sequence { ((at.0 * fw - ox) / (sw * fit), (at.1 * fh - oy) / (sh * fit)) } else { at };
    if !(0.0..=1.0).contains(&at.0) || !(0.0..=1.0).contains(&at.1) {
        return Err(other("that spot is outside the clip's picture"));
    }
    let segmenter = s.segmenter.clone();
    let outline = segmenter
        .segment(&frame, at)
        .ok_or_else(|| other("nothing stands out at that spot: click on the subject, or on something that differs in colour from what is around it"))?;
    // the outline is in pixels of the frame that was read; masks of the Opacity effect are in the
    // sequence frame, where the picture sits as worked out above
    let to_seq = |p: &[f64; 2]| json!([ox + p[0] / frame.width.max(1) as f64 * sw * fit, oy + p[1] / frame.height.max(1) as f64 * sh * fit]);
    let path: Vec<Value> = outline.iter().map(to_seq).collect();
    let added = s.execute("masks.add", json!({"clip": clip.0, "effect": "opacity", "shape": "bezier", "path": path}))?;
    let mask = added.get("mask").and_then(Value::as_u64).ok_or_else(|| other("the mask was not created"))?;
    s.execute("masks.set", json!({"clip": clip.0, "effect": "opacity", "mask": mask, "feather": feather}))?;
    if track {
        // runs in the background; the keyframes arrive as the job finishes
        s.execute("masks.track", json!({"clip": clip.0, "effect": "opacity", "mask": mask, "wait": false}))?;
    }
    Ok(json!({"clip": clip.0, "mask": mask, "vertices": outline.len(), "tracking": track}))
}
