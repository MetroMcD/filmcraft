# Decisions (FilmCraft Easy)

Decisions taken while building Easy Mode, in the order they came up. Each: what, why, what else
was possible. Decisions the user took in the planning conversation are marked **(user)**.

## Scope and process

1. **Fork stays close to upstream (user).** The fork keeps `storytold/filmcraft` as `upstream`,
   `main` is a plain copy of it and the work is on `feature/usability-magnetic`. So changes are new
   files wherever possible and small, commented hooks in upstream files (ARCHITECTURE_NOTES.md).
   Alternative: restructure freely; costs every future upstream merge.
2. **Easy Mode is a switch, not a replacement (user).** Classic Mode is upstream, untouched. The
   switch is a user setting (`timeline.easyMode`, on by default), so a project file is identical in
   both modes and opens in upstream FilmCraft. Alternative: a per-project flag; it would have
   changed the project format.
3. **Names (user).** *Main Track, Anchor Clip, Attached Clip, Free Clip, Easy Mode*; no Apple or
   Adobe names (AGENTS.md rule 22). Defined in GLOSSARY.md.
4. **Commit trailer (user).** Only `Co-Authored-By: Claude Opus 5.5`. The brief also asked for a
   `Claude-Session` URL belonging to another session; a foreign URL in every commit would mislead.
5. **No push without the owner (AGENTS.md rule 4).** The branch is pushed to the fork at the end;
   nothing is sent to upstream and no pull request is opened.

## Behaviour

6. **Main Track = video track 1; audio on its own tracks is always free (user).** Only video and
   title clips attach; a clip's own linked audio follows it through its link id. Alternative:
   attach audio too; music would then jump when a clip before it is deleted.
7. **Attachment is derived at edit time, not stored (user, ADR easy-0001).** An Attached Clip is one
   that starts over an Anchor Clip before the edit. Consequence: nothing in the project format
   changes. A clip moved so that it starts over another clip is attached to that one from then on.
8. **Turning Easy Mode on moves nothing (user).** Existing gaps stay until Easy ▸ Close All Gaps
   (one undo step) or the next edit; a switch must not move material unseen.
9. **A clip the edit already moved is left where the edit put it.** Upstream's sync lock already
   moves linked tracks; applying the anchor's move on top would move them twice. Tested.
10. **A follower that cannot follow stays.** If moving all followers of one track would overlap a
    neighbour or leave the sequence start, none of that track's followers move and the status line
    says how many stayed. Alternative: push neighbours; surprising.
11. **Deleting an Anchor Clip leaves its Attached Clips where they are** (they become Free Clips).
    Alternative: delete them too, as other editors do; but that destroys material on a single key
    press and Easy Mode should be forgiving. Undo restores everything either way.
12. **Undo is upstream's snapshot history (user).** The brief asked for "a command with an undo
    method"; upstream stores whole-project snapshots (200 deep), one per action. Replacing that is
    a rewrite of upstream's core and would conflict with every merge. Easy actions hook into it:
    the normalisation runs inside the command's own edit; the automatic slow zoom and transitions
    run as nested commands whose history entries are dropped, so the command stays one step.
13. **Shift at the end of a drag keeps the gap.** Option is Premiere's copy modifier and Cmd is
    insert; Shift is not used at the end of a Move or Trim. For commands the parameter is
    `"magnet": false`.
14. **Cmd+B is Split at Playhead only in Easy Mode (user).** The stock New Bin binding gives way
    on that chord; if the user or the Final Cut preset already bound it, it keeps their command.
    The other Easy keys (`menus::EASY_KEYS`) are bound only while free.
15. **One switch for behaviour and layout (user).** The pill also switches to the Easy workspace
    (media, preview, clip settings, timeline) and back to the previous one. Hiding panels without
    a workspace would have touched many upstream files.
16. **Skimming is on in Easy Mode, off in Classic Mode (user).** Setting *Skimming*.
17. **Automatic transitions are off by default (user).** A cut inside one continuous piece of media
    (a split) never gets one.

## One-click tools

18. **Slow zoom** keyframes Motion ▸ Scale from 100 % to 115 % (settable, direction settable)
    over the clip; automatic for still images edited in, as part of that edit's undo step.
19. **Auto Enhance** measures one frame in the middle of the clip (8-bit RGB or planar YUV) and
    sets Lumetri exposure, contrast, temperature and tint. Each value is damped and a small one is
    dropped, because an over-strong auto correction looks worse than none. 16-bit and float
    pictures are refused with a message, not guessed.
20. **Remove Silence works on sound level, not a transcript** (upstream's *Remove Pauses* needs a
    transcript). 10 ms windows, −40 dB, at least 0.4 s, 0.1 s kept at each end; all settable. It
    reads the sound at 16 kHz and refuses clips longer than 30 minutes or at another speed.
21. **Magnetic Mask uses a colour region grower, not a model (user).** Behind the `Segmenter`
    trait (`Session::segmenter`); the built-in one needs no download. A neural model is the next
    step (`docs/easy/magnetic-mask.md`) because it needs a model file of several hundred MB and a
    licence check. The outline becomes an ordinary mask on the clip's Opacity effect, tracked with
    upstream's tracker, so feather, grow/shrink and invert are upstream's controls.
22. **Mask coordinates assume the clip fills the frame as fitted.** The mask is placed in the
    sequence frame with the picture fitted and centred; a clip whose Motion position or scale was
    changed first gets an outline that is off by that change. Known limit.
23. **Snap distance is a setting.** Default is the old fixed 9 pt.
24. **New labels come with German translations** (user); English stays the key.
25. **Status line, not a toast animation,** reports what Easy Mode did ("closed 1 gap, 2 clips
    followed"); the Timeline shows a filled dot on attached and a hollow dot on free clips.
