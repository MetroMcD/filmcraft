use super::*;
use filmcraft_project::{ItemId, Label, Project, SequenceSettings, TrackItem};
use filmcraft_time::FrameRate;

const R: FrameRate = FrameRate::FPS_24;

fn f(n: i64) -> Tick {
    R.tick_of(n)
}

fn clip(id: u64, start: i64, dur: i64) -> TrackItem {
    TrackItem {
        custom_label_color: None,
        id: ClipId(id),
        item: ItemId(1),
        name: format!("c{id}"),
        label: Label::Iris,
        start: f(start),
        duration: f(dur),
        source_in: Tick::ZERO,
        speed: 1.0,
        reverse: false,
        enabled: true,
        link: None,
        group: None,
        effects: vec![],
        markers: vec![],
        gain_db: 0.0,
        frame_hold: None,
        scale_to_frame: false,
        essential: None,
        multicam: None,
        time_interpolation: Default::default(),
        maintain_pitch: false,
        hold_filters: false,
        field_options: None,
        source_channels: Vec::new(),
        audio_stream: 0,
        graphic: None,
    }
}

/// A sequence with two video tracks and two audio tracks, all empty.
fn seq() -> Sequence {
    let mut p = Project::new("t");
    let s = p.new_sequence("s", SequenceSettings { frame_rate: R, ..Default::default() }, 2, 2, None);
    p.sequence(s).cloned().unwrap_or_else(|| unreachable!("the sequence was just created"))
}

fn starts(seq: &Sequence, track: usize, audio: bool) -> Vec<i64> {
    let t = if audio { &seq.audio_tracks[track] } else { &seq.video_tracks[track] };
    t.items.iter().map(|i| R.frame_at(i.start)).collect()
}

/// V1: A 0..10, B 10..20, C 20..30. V2: an overlay over B (offset 2) and one over C.
fn story() -> Sequence {
    let mut s = seq();
    s.video_tracks[0].items = vec![clip(1, 0, 10), clip(2, 10, 10), clip(3, 20, 10)];
    s.video_tracks[1].items = vec![clip(11, 12, 4), clip(12, 21, 3)];
    s
}

/// Delete a Main Track clip the way a plain (non-ripple) delete would: leave a gap.
fn delete(s: &mut Sequence, id: u64) {
    s.video_tracks[0].items.retain(|i| i.id != ClipId(id));
}

#[test]
fn a_gap_on_the_main_track_closes() {
    let before = story();
    let mut after = before.clone();
    delete(&mut after, 1);
    let r = normalize(&before, &mut after);
    assert_eq!(starts(&after, 0, false), vec![0, 10]);
    assert_eq!(r.closed_gaps, 1);
}

#[test]
fn attached_clips_follow_their_anchor_with_the_same_offset() {
    let before = story();
    let mut after = before.clone();
    delete(&mut after, 1);
    let r = normalize(&before, &mut after);
    // B moved 10 frames to the left, and the overlay that started 2 frames into B moved with it
    assert_eq!(starts(&after, 1, false), vec![2, 11]);
    assert_eq!(r.followed, 2);
    assert!(after.check().is_ok());
}

#[test]
fn unlinked_audio_stays_where_it_is() {
    let mut before = story();
    before.audio_tracks[0].items = vec![clip(21, 12, 30)];
    let mut after = before.clone();
    delete(&mut after, 1);
    normalize(&before, &mut after);
    assert_eq!(starts(&after, 0, true), vec![12], "music on its own track is a Free Clip");
}

#[test]
fn the_linked_audio_of_an_anchor_follows_it() {
    let mut before = story();
    before.video_tracks[0].items[1].link = Some(7);
    let mut a = clip(22, 10, 10);
    a.link = Some(7);
    before.audio_tracks[0].items = vec![a];
    let mut after = before.clone();
    delete(&mut after, 1);
    normalize(&before, &mut after);
    assert_eq!(starts(&after, 0, true), vec![0]);
}

#[test]
fn a_clip_the_edit_already_moved_is_not_moved_twice() {
    let before = story();
    let mut after = before.clone();
    delete(&mut after, 1);
    // the edit (a ripple on sync-locked tracks) already moved the first overlay by the same amount
    after.video_tracks[1].items[0].start = f(2);
    normalize(&before, &mut after);
    assert_eq!(starts(&after, 1, false)[0], 2);
}

#[test]
fn a_follower_that_would_overlap_a_neighbour_stays() {
    let mut before = story();
    // a clip already sits where the overlay over B would land (frames 2..6)
    before.video_tracks[1].items = vec![clip(10, 0, 8), clip(11, 12, 4)];
    let mut after = before.clone();
    delete(&mut after, 1);
    // clip 10 starts over A, which is gone; only clip 11 follows B and would overlap clip 10
    let r = normalize(&before, &mut after);
    assert_eq!(starts(&after, 1, false), vec![0, 12]);
    assert_eq!(r.stayed, 1);
    assert!(after.check().is_ok());
}

#[test]
fn a_locked_main_track_is_left_alone() {
    let before = story();
    let mut after = before.clone();
    after.video_tracks[0].locked = true;
    delete(&mut after, 1);
    let r = normalize(&before, &mut after);
    assert_eq!(starts(&after, 0, false), vec![10, 20]);
    assert!(!r.changed());
}

#[test]
fn nothing_to_do_changes_nothing() {
    let before = story();
    let mut after = before.clone();
    let r = normalize(&before, &mut after);
    assert!(!r.changed());
    assert_eq!(after, before);
}

#[test]
fn an_empty_sequence_is_fine() {
    let before = seq();
    let mut after = before.clone();
    assert!(!normalize(&before, &mut after).changed());
    assert!(close_all_main_gaps(&mut after).is_none());
}

#[test]
fn close_all_main_gaps_moves_followers_in_one_go() {
    let mut s = story();
    s.video_tracks[0].items = vec![clip(1, 5, 10), clip(2, 20, 10)];
    s.video_tracks[1].items = vec![clip(11, 22, 4)];
    let r = close_all_main_gaps(&mut s);
    assert!(r.is_some());
    assert_eq!(starts(&s, 0, false), vec![0, 10]);
    assert_eq!(starts(&s, 1, false), vec![12]);
    // a second call has nothing left to do
    assert!(close_all_main_gaps(&mut s).is_none());
}

#[test]
fn main_track_gaps_lists_the_holes() {
    let mut s = seq();
    s.video_tracks[0].items = vec![clip(1, 5, 10), clip(2, 20, 10)];
    let gaps: Vec<(i64, i64)> = main_track_gaps(&s).into_iter().map(|(a, b)| (R.frame_at(a), R.frame_at(b))).collect();
    assert_eq!(gaps, vec![(0, 5), (15, 20)]);
}

#[test]
fn a_very_long_timeline_is_normalised_in_one_pass() {
    // 20 000 clips with a gap before every one, 20 000 overlays over them: one edit closes all
    // gaps and moves every follower (with a quadratic algorithm this takes minutes)
    let mut before = seq();
    let n: i64 = 20_000;
    before.video_tracks[0].items = (0..n).map(|k| clip(1 + k as u64, k * 12 + 2, 10)).collect();
    before.video_tracks[1].items = (0..n).map(|k| clip(100_000 + k as u64, k * 12 + 3, 2)).collect();
    let mut after = before.clone();
    let t0 = std::time::Instant::now();
    let r = normalize(&before, &mut after);
    let took = t0.elapsed();
    assert_eq!(r.closed_gaps as i64, n);
    assert_eq!(r.followed as i64, n);
    assert_eq!(R.frame_at(after.video_tracks[0].items[(n - 1) as usize].start), (n - 1) * 10);
    assert_eq!(R.frame_at(after.video_tracks[1].items[(n - 1) as usize].start), (n - 1) * 10 + 1);
    assert!(after.check().is_ok());
    eprintln!("normalised {n} clips and {n} followers in {took:?}");
}
