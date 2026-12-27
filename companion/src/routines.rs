//! "When I say work mode, open VS Code and set the volume to 30": your own phrases, kept in
//! `data.json`. Saying the phrase runs the steps through the same parser as if you'd said them.

use std::sync::Mutex;

use crate::store::Routine;

/// Copy of the store's list: wake.rs and the privacy check need it without the big lock.
static LIST: Mutex<Vec<Routine>> = Mutex::new(Vec::new());

pub fn sync(l: &[Routine]) {
    if let Ok(mut g) = LIST.lock() {
        if g.as_slice() != l {
            *g = l.to_vec();
        }
    }
}

/// Letters only: whisper can't decide between "good night" and "goodnight".
pub fn squash(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn lookup(l: &[Routine], text: &str) -> Option<Routine> {
    let said = squash(crate::commands::strip_fillers(&crate::commands::normalize(text)));
    if said.is_empty() {
        return None;
    }
    l.iter().find(|r| {
        let n = squash(&r.name);
        ["", "start", "run", "activate", "startmy", "runmy"].iter().any(|p| said.strip_prefix(p).is_some_and(|s| s == n || s.strip_suffix("routine") == Some(&n)))
    }).cloned()
}

/// The routine this message asks for.
pub fn matching(text: &str) -> Option<Routine> {
    LIST.lock().ok().and_then(|g| lookup(&g, text))
}

/// Phrases that must keep their meaning.
pub fn reserved(name: &str) -> bool {
    ["yes", "no", "yeah", "nope", "stop", "stopit", "cancel", "nevermind", "thatsall", "goodbye", "letstalk", "quiet", "bequiet", "shutup", "mute", "unmute", "heybell", "bell"]
        .contains(&squash(name).as_str())
        || squash(name).len() < 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_however_its_said() {
        let l = [Routine { id: 1, name: "good night".into(), steps: "mute the laptop".into() }];
        for s in ["Good night.", "goodnight", "Bell, good night please", "start good night", "run my good night routine"] {
            assert_eq!(lookup(&l, s).is_some(), s != "Bell, good night please", "{s}");
        }
        assert!(lookup(&l, "good night moon is a book").is_none());
        assert!(reserved("yes") && reserved("That's all") && !reserved("work mode"));
    }
}
