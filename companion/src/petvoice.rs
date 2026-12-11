//! Cat and Dog talk like real pets: "meow", "purr", "woof"... in a line play real
//! recordings (assets/pets, see CREDITS.md) instead of a person reading the word,
//! and the words in between are spoken a little higher, like a small critter.

#[derive(Debug, PartialEq)]
pub enum Chunk {
    Say(String),
    Sound(&'static [u8]),
}

macro_rules! clip {
    ($n:literal) => {
        include_bytes!(concat!("../assets/pets/", $n, ".wav")).as_slice()
    };
}

const MEOWS: [&[u8]; 3] = [clip!("meow1"), clip!("meow2"), clip!("meow3")];
const MRRP: &[u8] = clip!("mrrp");
const MRROW: &[u8] = clip!("mrrow");
const PURR: &[u8] = clip!("purr");
const HISS: &[u8] = clip!("hiss");
const WOOFS: [&[u8]; 2] = [clip!("woof1"), clip!("woof2")];
const WOOF_WOOF: &[u8] = clip!("woofwoof");
const ARF: &[u8] = clip!("arf");

/// True for the personas that talk like a pet.
pub fn is_pet(persona: &str) -> bool {
    matches!(persona, "cat" | "dog")
}

/// Pitch lift for the spoken words (playback-rate factor).
pub fn pitch(persona: &str) -> f32 {
    match persona {
        "cat" => 1.12,
        "dog" => 1.06,
        _ => 1.0,
    }
}

/// The real call used when Claude needs you.
pub fn call(persona: &str) -> Option<&'static [u8]> {
    match persona {
        "cat" => Some(MEOWS[0]),
        "dog" => Some(WOOF_WOOF),
        _ => None,
    }
}

fn pick<'a>(xs: &[&'a [u8]], seed: usize) -> &'a [u8] {
    xs[seed % xs.len()]
}

/// The recording for one word, or None if it's a normal word.
fn sound_for(persona: &str, word: &str, seed: usize) -> Option<&'static [u8]> {
    let w = word.to_lowercase();
    let squash = |s: &str| {
        let mut o = String::new();
        for c in s.chars() {
            if !o.ends_with(c) {
                o.push(c);
            }
        }
        o
    }; // "meowww" -> "meow", "purrr" -> "pur"
    let w = squash(&w);
    match persona {
        "cat" => match w.as_str() {
            "meow" | "mew" | "miaow" | "meo" => Some(pick(&MEOWS, seed)),
            "mrp" | "mrow" | "mrph" | "prp" => Some(if w == "mrow" { MRROW } else { MRRP }),
            "pur" => Some(PURR),
            "his" if word.to_lowercase().starts_with("hiss") => Some(HISS), // not "his"
            _ => None,
        },
        "dog" => match w.as_str() {
            "wof" | "bark" | "ruf" => Some(pick(&WOOFS, seed)),
            "arf" | "yip" | "bork" => Some(ARF),
            _ => None,
        },
        _ => None,
    }
}

/// Splits one sentence into spoken text and pet sounds. Two barks in a row become
/// one "woof woof" recording. A line with no pet word at all starts with a small one.
pub fn split(persona: &str, text: &str, seed: usize) -> Vec<Chunk> {
    let mut out: Vec<Chunk> = Vec::new();
    let mut words = String::new();
    let mut any = false;
    for (i, raw) in text.split_whitespace().enumerate() {
        let core = raw.trim_matches(|c: char| !c.is_alphanumeric());
        match sound_for(persona, core, seed + i) {
            Some(s) => {
                any = true;
                if !words.trim().is_empty() {
                    out.push(Chunk::Say(words.trim().to_string()));
                }
                words.clear();
                let twice = matches!(out.last(), Some(Chunk::Sound(p)) if WOOFS.contains(p) || *p == ARF) && persona == "dog";
                if twice {
                    *out.last_mut().unwrap() = Chunk::Sound(WOOF_WOOF);
                } else if !matches!(out.last(), Some(Chunk::Sound(p)) if *p == s) {
                    out.push(Chunk::Sound(s));
                }
            }
            None => {
                // Punctuation left behind by a removed word (", " after "Meow,") is dropped.
                if !(words.is_empty() && core.is_empty()) {
                    words.push_str(raw);
                    words.push(' ');
                }
            }
        }
    }
    if !words.trim().is_empty() {
        let t = words.trim().trim_start_matches([',', '.', '!', '?', ' ']).to_string();
        if !t.is_empty() {
            out.push(Chunk::Say(t));
        }
    }
    if !any && seed == 0 && is_pet(persona) {
        let lead = if persona == "cat" { MRRP } else { ARF };
        out.insert(0, Chunk::Sound(lead));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_pet_words_for_recordings() {
        let c = split("cat", "Meow. Good morning, Arpit.", 0);
        assert!(matches!(c[0], Chunk::Sound(_)));
        assert_eq!(c[1], Chunk::Say("Good morning, Arpit.".into()));

        let d = split("dog", "Woof woof! Claude needs you!", 0);
        assert_eq!(d[0], Chunk::Sound(WOOF_WOOF));
        assert_eq!(d[1], Chunk::Say("Claude needs you!".into()));

        let p = split("cat", "Coding? Fine. Purr.", 1);
        assert_eq!(p, vec![Chunk::Say("Coding? Fine.".into()), Chunk::Sound(PURR)]);
    }

    #[test]
    fn plain_line_gets_a_small_sound_first() {
        let c = split("cat", "Slow blink. I believe in you.", 0);
        assert_eq!(c[0], Chunk::Sound(MRRP));
        // Later sentences of the same line don't get one.
        assert_eq!(split("cat", "Stretch first.", 1), vec![Chunk::Say("Stretch first.".into())]);
    }

    #[test]
    fn other_personas_untouched() {
        assert!(!is_pet("prime"));
        assert_eq!(split("prime", "Meow", 3), vec![Chunk::Say("Meow".into())]);
    }
}
