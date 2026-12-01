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

use filmcraft_project::{ClipId, Sequence, TrackId};
use filmcraft_time::Tick;

use crate::shift_track_from;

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

/// Close the gaps of the Main Track of `after` and move the followers of every Anchor Clip with
/// it. `before` is the sequence before the edit that produced `after`; it decides who follows whom.
/// Nothing happens when the Main Track is locked or is not the same track in both sequences.
pub fn normalize(before: &Sequence, after: &mut Sequence) -> Report {
    let mut report = Report::default();
    let Some(main_id) = main_track_id(after) else { return report };
    if main_track_id(before) != Some(main_id) || after.video_tracks.first().is_none_or(|t| t.locked) {
        return report;
    }
    report.closed_gaps = close_main_gaps(after);
    let plans = plan_followers(before, after, main_id);
    for (track_id, moves) in plans {
        apply_moves(after, track_id, &moves, &mut report);
    }
    report
}

/// Close every gap on the Main Track (items shift left, with their transitions). Returns how many.
fn close_main_gaps(seq: &mut Sequence) -> usize {
    let Some(main) = seq.video_tracks.first_mut() else { return 0 };
    main.sort();
    let mut closed = 0;
    let mut cursor = Tick::ZERO;
    for i in 0..main.items.len() {
        let Some(start) = main.items.get(i).map(|it| it.start) else { break };
        if start > cursor {
            shift_track_from(main, start, cursor - start);
            closed += 1;
        }
        cursor = main.items.get(i).map(|it| it.end()).unwrap_or(cursor);
    }
    closed
}

/// The clips to move on each track: (clip, new start), computed from `before` and the anchors'
/// movement between `before` and `after`.
fn plan_followers(before: &Sequence, after: &Sequence, main_id: TrackId) -> Vec<(TrackId, Vec<(ClipId, Tick)>)> {
    let Some(old_main) = before.track(main_id) else { return Vec::new() };
    let Some(new_main) = after.track(main_id) else { return Vec::new() };
    // how far each Anchor Clip moved
    let mut delta: HashMap<ClipId, Tick> = HashMap::new();
    for a in &old_main.items {
        if let Some(n) = new_main.item(a.id)
            && n.start != a.start
        {
            delta.insert(a.id, n.start - a.start);
        }
    }
    if delta.is_empty() {
        return Vec::new();
    }
    let by_link: HashMap<u64, ClipId> = old_main.items.iter().filter_map(|a| a.link.map(|l| (l, a.id))).collect();
    let old_pos: HashMap<ClipId, (TrackId, Tick)> = before.all_tracks().flat_map(|t| t.items.iter().map(move |i| (i.id, (t.id, i.start)))).collect();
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
            let anchor = c
                .link
                .and_then(|l| by_link.get(&l).copied())
                .filter(|a| *a != c.id)
                .or_else(|| is_video.then(|| old_main.items.iter().find(|a| a.start <= old_start && old_start < a.end()).map(|a| a.id)).flatten());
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
    for (id, new_start) in moves {
        let Some(it) = track.item_mut(*id) else { continue };
        let d = *new_start - it.start;
        it.start = *new_start;
        for tr in &mut track.transitions {
            if tr.to == Some(*id) || (tr.to.is_none() && tr.from == Some(*id)) {
                tr.start += d;
            }
        }
    }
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
