//! Easy Mode commands (FilmCraft Easy): the switch, Close All Gaps and Split at Playhead.
//!
//! The behaviour itself, a gapless Main Track whose Attached Clips follow it, is
//! [`filmcraft_edit::easy`]; [`Session::edit_sequence_as`] runs it after every edit of a sequence
//! while `state.easy_mode` is on (unless the command carried `"magnet": false`).
//!
//! | Id | Menu | Default key |
//! |---|---|---|
//! | `sequence.easyMode` | Sequence ▸ Easy Mode | |
//! | `easy.closeGaps` | Sequence ▸ Close All Gaps | |
//! | `easy.split` | Sequence ▸ Split at Playhead | Cmd+B in Easy Mode |

use filmcraft_edit as edit;
use serde_json::{Value, json};

use crate::commands::{CommandSpec, NamedKeys, always, bool_p, has_seq};
use crate::{EngineError, Result, Session};

fn spec(id: &'static str, label: &'static str, shortcut: Option<&'static str>, params: &'static str, enabled: fn(&Session) -> std::result::Result<(), String>, run: fn(&mut Session, &Value) -> Result<Value>) -> CommandSpec {
    CommandSpec { id, label, menu: &["Sequence"], shortcut, params, enabled, run, journal: true, named: NamedKeys::NONE }
}

/// Insert this module's commands into the registry, after Snap in the Sequence menu.
pub(crate) fn splice(v: &mut Vec<CommandSpec>) {
    let at = v.iter().position(|c| c.id == "sequence.linkedSelection").map(|i| i + 1).unwrap_or(v.len());
    let specs = commands();
    for (k, c) in specs.into_iter().enumerate() {
        v.insert(at + k, c);
    }
}

fn has_main_gaps(s: &Session) -> std::result::Result<(), String> {
    has_seq(s)?;
    let q = s.active_sequence().ok_or("no sequence is open")?;
    if edit::easy::main_track_gaps(q).is_empty() { Err("the Main Track has no gaps".into()) } else { Ok(()) }
}

fn commands() -> Vec<CommandSpec> {
    vec![
        spec("sequence.easyMode", "Easy Mode", None, r#"{"on":bool?}"#, always, |s, p| {
            // the preference is the source of truth: it persists, and `set_prefs` mirrors it into
            // the session state
            let on = bool_p(p, "on").unwrap_or(!s.prefs.timeline.easy_mode);
            let mut next = s.prefs.clone();
            next.timeline.easy_mode = on;
            s.set_prefs(next).map_err(|e| EngineError::Other(format!("saving preferences: {e}")))?;
            // a session without a preferences file still follows the switch
            s.state.easy_mode = on;
            Ok(json!({"easyMode": s.state.easy_mode}))
        }),
        spec("easy.closeGaps", "Close All Gaps", None, "{}", has_main_gaps, |s, _| {
            let r = s.edit_sequence("Close All Gaps", |q, _, _| edit::easy::close_all_main_gaps(q).ok_or(EngineError::Other("the Main Track has no gaps".into())))?;
            // Easy Mode's own pass after the edit found nothing left to do and reset the report
            s.state.easy_report = r;
            Ok(json!({"closedGaps": r.closed_gaps, "followed": r.followed, "stayed": r.stayed}))
        }),
        spec("easy.split", "Split at Playhead", None, r#"{"time":ticks?}"#, has_seq, |s, p| s.execute("sequence.addEdit", p.clone())),
    ]
}
