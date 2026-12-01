//! Easy Mode: the Main Track keeps no gaps, and clips that follow its clips move with them.
//!
//! The Main Track is video track 1. After an edit, [`normalize`] closes every gap on it, then moves
//! the clips that *follow* each Anchor Clip by as much as that clip moved:
//!
//! - **Attached clips**: clips on the other video tracks that start over the Anchor Clip (before the
//!   edit), keeping their offset from its start;
//! - **linked clips**: clips on any track that share the Anchor Clip's link (its own audio).
//!
//! Clips on audio tracks that are not linked are never followers. A clip the edit itself moved is
//! left where the edit put it, so a drag of an Attached Clip, or a ripple that already shifted its
//! sync-locked tracks, is not applied twice. A clip that cannot follow without overlapping a
//! neighbour stays where it is ([`Report::stayed`]).
//!
//! The attachment is derived from the sequence as it was before the edit and never stored (see
//! `docs/adr/easy-0001-derived-attachment.md`), so the project format is the upstream one.

use std::collections::HashMap;

use filmcraft_project::{ClipId, Sequence, Track, TrackId};
use filmcraft_time::Tick;

/// What [`normalize`] did, for the status line and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Gaps closed on the Main Track.
    pub closed_gaps: usize,
    /// Followers that moved with their Anchor Clip.
    pub followed: usize,
    /// Followers that stayed because moving would overlap a neighbour or leave the sequence.
    pub stayed: usize,
}

impl Report {
    /// Whether the normalisation changed anything.
    pub fn changed(&self) -> bool {
        self.closed_gaps > 0 || self.followed > 0
    }
}

/// The Main Track's id (video track 1), if the sequence has a video track.
pub fn main_track_id(seq: &Sequence) -> Option<TrackId> {
    seq.video_tracks.first().map(|t| t.id)
}

/// Where the gaps on the Main Track are, as (start, end) pairs. Empty when it has none.
pub fn main_track_gaps(seq: &Sequence) -> Vec<(Tick, Tick)> {
    let Some(main) = seq.video_tracks.first() else { return Vec::new() };
    let mut items: Vec<_> = main.items.iter().map(|i| (i.start, i.end())).collect();
    items.sort();
    let mut cursor = Tick::ZERO;
    let mut gaps = Vec::new();
    for (start, end) in items {
        if start > cursor {
            gaps.push((cursor, start));
        }
        cursor = cursor.max(end);
    }
    gaps
}

/// Where every clip of a sequence was: all [`normalize`] needs of the sequence before an edit. It
/// is much cheaper to take than a copy of the sequence (no effects, no keyframes), so Easy Mode can
/// do it before every edit, also those of a long drag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Positions {
    tracks: Vec<(TrackId, Vec<Spot>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    id: ClipId,
    start: Tick,
    end: Tick,
    link: Option<u64>,
}

impl Positions {
    /// The position of every clip of every track of `seq`, video tracks first (so the first track
    /// is the Main Track, the first video track).
    pub fn of(seq: &Sequence) -> Self {
        let tracks =
            seq.all_tracks().map(|t| (t.id, t.items.iter().map(|i| Spot { id: i.id, start: i.start, end: i.end(), link: i.link }).collect())).collect();
        Self { tracks }
    }

    fn track(&self, id: TrackId) -> Option<&[Spot]> {
        self.tracks.iter().find(|(t, _)| *t == id).map(|(_, v)| v.as_slice())
    }
}

/// Close the gaps of the Main Track of `after` and move the followers of every Anchor Clip with
/// it. `before` is the sequence before the edit that produced `after`; it decides who follows whom.
/// Nothing happens when the Main Track is locked or is not the same track in both sequences.
pub fn normalize(before: &Sequence, after: &mut Sequence) -> Report {
    normalize_from(&Positions::of(before), after)
}

/// [`normalize`] with the positions taken before the edit ([`Positions::of`]).
pub fn normalize_from(before: &Positions, after: &mut Sequence) -> Report {
    let mut report = Report::default();
    let Some(main_id) = main_track_id(after) else { return report };
    if before.tracks.first().map(|(t, _)| *t) != Some(main_id) || after.video_tracks.first().is_none_or(|t| t.locked) {
        return report;
    }
    report.closed_gaps = close_main_gaps(after);
    let plans = plan_followers(before, after, main_id);
    for (track_id, moves) in plans {
        apply_moves(after, track_id, &moves, &mut report);
    }
    report
}

/// Close every gap on the Main Track (items shift left, with their transitions), in one pass.
/// Returns how many gaps it closed.
fn close_main_gaps(seq: &mut Sequence) -> usize {
    let Some(main) = seq.video_tracks.first_mut() else { return 0 };
    main.sort();
    let mut closed = 0;
    // the end of the previous item as it was before anything moved, and how far the items from
    // here on have moved left: each gap in the original positions adds its length
    let mut prev_end = Tick::ZERO;
    let mut shift = Tick::ZERO;
    let mut moved: HashMap<ClipId, Tick> = HashMap::new();
    for it in &mut main.items {
        let (start, end) = (it.start, it.end());
        if start > prev_end {
            shift += start - prev_end;
            closed += 1;
        }
        if shift > Tick::ZERO {
            moved.insert(it.id, -shift);
            it.start = start - shift;
        }
        prev_end = end;
    }
    shift_transitions(main, &moved);
    closed
}

/// Move the transitions anchored on clips that moved by as much as those clips (a transition
/// between two clips sits on the second one's start; a fade out on the first one's end).
fn shift_transitions(track: &mut Track, moved: &HashMap<ClipId, Tick>) {
    if moved.is_empty() {
        return;
    }
    for tr in &mut track.transitions {
        let by = tr.to.and_then(|c| moved.get(&c)).or_else(|| if tr.to.is_none() { tr.from.and_then(|c| moved.get(&c)) } else { None });
        if let Some(d) = by {
            tr.start += *d;
        }
    }
}

/// The clips to move on each track: (clip, new start), computed from `before` and the anchors'
/// movement between `before` and `after`.
fn plan_followers(before: &Positions, after: &Sequence, main_id: TrackId) -> Vec<(TrackId, Vec<(ClipId, Tick)>)> {
    let Some(old_main) = before.track(main_id) else { return Vec::new() };
    let Some(new_main) = after.track(main_id) else { return Vec::new() };
    // how far each Anchor Clip moved
    let new_start: HashMap<ClipId, Tick> = new_main.items.iter().map(|i| (i.id, i.start)).collect();
    let delta: HashMap<ClipId, Tick> = old_main.iter().filter_map(|a| new_start.get(&a.id).filter(|n| **n != a.start).map(|n| (a.id, *n - a.start))).collect();
    if delta.is_empty() {
        return Vec::new();
    }
    let by_link: HashMap<u64, ClipId> = old_main.iter().filter_map(|a| a.link.map(|l| (l, a.id))).collect();
    let old_pos: HashMap<ClipId, (TrackId, Tick)> = before.tracks.iter().flat_map(|(t, v)| v.iter().map(move |i| (i.id, (*t, i.start)))).collect();
    let mut plans = Vec::new();
    for track in after.all_tracks() {
        if track.id == main_id || track.locked {
            continue;
        }
        let is_video = after.video_tracks.iter().any(|t| t.id == track.id);
        let mut moves = Vec::new();
        for c in &track.items {
            let Some(&(old_track, old_start)) = old_pos.get(&c.id) else { continue };
            // moved by the edit itself, or moved across tracks: leave it where the edit put it
            if old_track != track.id || old_start != c.start {
                continue;
            }
            // the Anchor Clip it was over before the edit: the one it is linked to, else (a picture
            // or title clip) the Main Track clip under its start. The Main Track is sorted.
            let over = || {
                let i = old_main.partition_point(|a| a.start <= old_start);
                i.checked_sub(1).and_then(|i| old_main.get(i)).filter(|a| a.end > old_start).map(|a| a.id)
            };
            let anchor = c.link.and_then(|l| by_link.get(&l).copied()).filter(|a| *a != c.id).or_else(|| if is_video { over() } else { None });
            let Some(d) = anchor.and_then(|a| delta.get(&a)).copied() else { continue };
            moves.push((c.id, c.start + d));
        }
        if !moves.is_empty() {
            plans.push((track.id, moves));
        }
    }
    plans
}

/// Move the clips of one track; undo the whole track's move when it would overlap or leave the
/// sequence.
fn apply_moves(seq: &mut Sequence, track_id: TrackId, moves: &[(ClipId, Tick)], report: &mut Report) {
    let Some(track) = seq.all_tracks_mut().find(|t| t.id == track_id) else { return };
    if moves.iter().any(|(_, s)| *s < Tick::ZERO) {
        report.stayed += moves.len();
        return;
    }
    let backup = (track.items.clone(), track.transitions.clone());
    let to: HashMap<ClipId, Tick> = moves.iter().copied().collect();
    let mut moved: HashMap<ClipId, Tick> = HashMap::new();
    for it in &mut track.items {
        if let Some(new_start) = to.get(&it.id) {
            moved.insert(it.id, *new_start - it.start);
            it.start = *new_start;
        }
    }
    shift_transitions(track, &moved);
    track.sort();
    if track.items.windows(2).any(|w| w[0].end() > w[1].start) {
        (track.items, track.transitions) = backup;
        report.stayed += moves.len();
    } else {
        report.followed += moves.len();
    }
}

/// Close the gaps of the Main Track in one step, with the followers moving along (the Easy menu's
/// Close All Gaps; also what Easy Mode leaves undone for gaps that were there when it was turned
/// on). Returns what changed, or `None` when there was nothing to do.
pub fn close_all_main_gaps(seq: &mut Sequence) -> Option<Report> {
    let before = seq.clone();
    let report = normalize(&before, seq);
    report.changed().then_some(report)
}

#[cfg(test)]
#[path = "easy_tests.rs"]
mod easy_tests;
