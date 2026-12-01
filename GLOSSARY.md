# FilmCraft Easy

Vocabulary for the simplified way of operating FilmCraft that this fork adds on top of upstream `storytold/filmcraft`. Upstream terms (sequence, track, clip, ripple, lift, extract, link, group, sync lock) keep their upstream meaning.

## Language

### Operating modes

**Easy Mode**:
The operating mode in which editing follows the simplified rules of this fork: one main track without gaps, other material attached to it, and sensible defaults instead of choices. Switched on and off with a single button.
_Avoid_: Simple mode, magnetic mode, beginner mode

**Classic Mode**:
The operating mode when Easy Mode is off: upstream FilmCraft behaviour, unchanged.
_Avoid_: Premiere mode, pro mode, expert mode

### Timeline structure in Easy Mode

**Main Track**:
Video track 1 of a sequence. In Easy Mode it holds the story of the edit and never has gaps between its clips.
_Avoid_: Primary storyline, spine, magnetic track, V1 (in user-facing text)

**Anchor Clip**:
A clip on the Main Track that other clips are attached to.
_Avoid_: Parent clip, host clip

**Attached Clip**:
A video or title clip on another video track that starts over an Anchor Clip and moves with it, keeping its offset from the Anchor Clip's start. Audio clips are never Attached Clips.
_Avoid_: Connected clip, child clip, linked clip (link already means video and audio of the same source)

**Free Clip**:
A clip on another track that is not attached to any Anchor Clip and stays where it is when the Main Track changes. Every clip on an audio track other than the linked audio of a Main Track clip is a Free Clip.
_Avoid_: Orphan, unattached clip, loose clip
