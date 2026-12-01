# Easy-0001: Attachment to the Main Track is derived, not stored

Status: accepted, 2026-12-01. Fork-specific decision (FilmCraft Easy); numbered `easy-` so it never collides with upstream ADRs.

## Context

In Easy Mode, clips on other tracks follow the Main Track clip they start over (see GLOSSARY.md: Anchor Clip, Attached Clip). The relation could be stored in the project, or computed at the moment an edit happens.

The fork's main goal is to keep taking updates from upstream `storytold/filmcraft` with as few conflicts as possible, and to keep project files readable by upstream FilmCraft.

## Decision

The attachment is derived at edit time and never stored. When an edit moves or removes Main Track material in Easy Mode, the clips that start over the affected Anchor Clips at that moment are moved with them, in the same undo step.

## Consequences

- No change to the project data model or file format; Classic Mode and upstream FilmCraft see ordinary tracks.
- No merge conflicts in `crates/project` from this feature.
- If a clip is moved (in either mode) so that it starts over a different Main Track clip, it is attached to that clip from then on. There is no way to pin a clip to an Anchor Clip it does not start over.

## Alternatives considered

- Store an "attached to clip X" field on each clip: exact, but changes the upstream data model, causes merge conflicts, and is dropped when upstream FilmCraft saves the project.
