use super::*;

/// A `w`×`h` picture: `bg` everywhere, `fg` inside the rectangle `[x0, x1) × [y0, y1)`.
fn picture(w: u32, h: u32, bg: [u8; 3], fg: [u8; 3], rect: (u32, u32, u32, u32)) -> VideoFrame {
    let mut d = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = if x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3 { fg } else { bg };
            d.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    VideoFrame::rgba8(w, h, d)
}

fn flat(c: [u8; 3]) -> VideoFrame {
    picture(64, 36, c, c, (0, 0, 0, 0))
}

#[test]
fn a_dark_picture_gets_brighter_and_a_bright_one_darker() {
    let dark = corrections(&frame_stats(&flat([40, 40, 40])).unwrap());
    let bright = corrections(&frame_stats(&flat([220, 220, 220])).unwrap());
    assert!(dark.exposure > 0.0, "{dark:?}");
    assert!(bright.exposure < 0.0, "{bright:?}");
}

#[test]
fn a_flat_picture_gets_more_contrast_and_a_full_range_one_none() {
    let flat_grey = corrections(&frame_stats(&flat([118, 118, 118])).unwrap());
    assert!(flat_grey.contrast > 0.0);
    // half black, half white: the whole range is used
    let full = picture(64, 36, [0, 0, 0], [255, 255, 255], (0, 0, 32, 36));
    assert!(corrections(&frame_stats(&full).unwrap()).contrast <= 0.0);
}

#[test]
fn a_warm_cast_is_cooled_and_a_neutral_picture_is_left_alone() {
    let warm = corrections(&frame_stats(&flat([160, 120, 80])).unwrap());
    assert!(warm.temperature < 0.0, "{warm:?}");
    let green = corrections(&frame_stats(&flat([100, 140, 100])).unwrap());
    assert!(green.tint > 0.0, "a green cast is pushed toward magenta: {green:?}");
    let neutral = corrections(&frame_stats(&flat([118, 118, 118])).unwrap());
    assert_eq!((neutral.temperature, neutral.tint, neutral.exposure), (0.0, 0.0, 0.0));
}

#[test]
fn corrections_stay_within_their_limits() {
    for c in [[0, 0, 0], [255, 255, 255], [255, 0, 0], [0, 0, 255]] {
        let k = corrections(&frame_stats(&flat(c)).unwrap());
        assert!(k.exposure.abs() <= 1.5 && k.contrast >= -30.0 && k.contrast <= 40.0 && k.temperature.abs() <= 40.0 && k.tint.abs() <= 40.0, "{c:?} {k:?}");
    }
}

#[test]
fn a_frame_in_a_format_that_is_not_read_has_no_statistics() {
    assert!(frame_stats(&VideoFrame::transparent_f32(4, 4)).is_none());
    assert!(frame_stats(&VideoFrame::rgba8(0, 0, vec![])).is_none());
}

fn tone(rate: u32, seconds: f64, amp: f32) -> Vec<f32> {
    (0..(rate as f64 * seconds) as usize).map(|i| amp * (i as f32 * 0.3).sin()).collect()
}

#[test]
fn silence_between_speech_is_found_and_speech_is_not() {
    let rate = 8000;
    let mut a = tone(rate, 1.0, 0.5);
    a.extend(vec![0.0; rate as usize]); // 1 s of silence
    a.extend(tone(rate, 1.0, 0.5));
    let r = silent_ranges(&[a], rate, -40.0, 0.4, 0.1);
    assert_eq!(r.len(), 1);
    let (s, e) = r[0];
    // the silence is 1.0 s..2.0 s; 0.1 s is kept at each end
    assert!((s as f64 / rate as f64 - 1.1).abs() < 0.03 && (e as f64 / rate as f64 - 1.9).abs() < 0.03, "{r:?}");
}

#[test]
fn a_short_pause_is_not_cut() {
    let rate = 8000;
    let mut a = tone(rate, 1.0, 0.5);
    a.extend(vec![0.0; (rate as f64 * 0.2) as usize]);
    a.extend(tone(rate, 1.0, 0.5));
    assert!(silent_ranges(&[a], rate, -40.0, 0.4, 0.05).is_empty());
}

#[test]
fn trailing_silence_counts_and_empty_input_is_fine() {
    let rate = 8000;
    let mut a = tone(rate, 1.0, 0.5);
    a.extend(vec![0.0; rate as usize]);
    assert_eq!(silent_ranges(&[a], rate, -40.0, 0.4, 0.0).len(), 1);
    assert!(silent_ranges(&[], rate, -40.0, 0.4, 0.0).is_empty());
    assert!(silent_ranges(&[vec![]], rate, -40.0, 0.4, 0.0).is_empty());
    assert!(silent_ranges(&[vec![0.0; 100]], 0, -40.0, 0.4, 0.0).is_empty());
}

#[test]
fn a_click_on_a_coloured_box_outlines_the_box() {
    // a red box on a blue background, in a 192 × 108 picture
    let f = picture(192, 108, [20, 30, 200], [220, 40, 40], (48, 27, 144, 81));
    let poly = ColorRegionSegmenter::default().segment(&f, (0.5, 0.5)).expect("the box stands out");
    assert!(poly.len() >= 4 && poly.len() <= 12, "a box needs few corners, not {}", poly.len());
    let (x0, x1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let (y0, y1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    // the outline hugs the box to within a grid cell (2 pixels here)
    assert!((x0 - 48.0).abs() <= 4.0 && (x1 - 144.0).abs() <= 4.0 && (y0 - 27.0).abs() <= 4.0 && (y1 - 81.0).abs() <= 4.0, "{x0} {x1} {y0} {y1}");
}

#[test]
fn a_click_on_the_background_outlines_the_background_not_the_box() {
    let f = picture(192, 108, [20, 30, 200], [220, 40, 40], (48, 27, 144, 81));
    let poly = ColorRegionSegmenter::default().segment(&f, (0.05, 0.05)).expect("the background is a region");
    let (x0, x1) = poly.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    assert!(x0 <= 2.0 && x1 >= 190.0, "the outer outline of the background spans the picture");
}

#[test]
fn a_click_where_nothing_stands_out_finds_nothing() {
    // the same colour everywhere: the region is the whole picture
    assert!(ColorRegionSegmenter::default().segment(&flat([100, 100, 100]), (0.5, 0.5)).is_none());
    // a click outside the picture, or on a picture too small to read
    assert!(ColorRegionSegmenter::default().segment(&flat([100, 100, 100]), (1.5, 0.5)).is_none());
    assert!(ColorRegionSegmenter::default().segment(&VideoFrame::rgba8(4, 4, vec![0; 64]), (0.5, 0.5)).is_none());
    assert!(ColorRegionSegmenter::default().segment(&VideoFrame::transparent_f32(64, 64), (0.5, 0.5)).is_none());
}

#[test]
fn a_speck_is_not_a_subject() {
    let f = picture(192, 108, [20, 30, 200], [220, 40, 40], (96, 54, 98, 56));
    assert!(ColorRegionSegmenter::default().segment(&f, (0.5, 0.5)).is_none());
}
