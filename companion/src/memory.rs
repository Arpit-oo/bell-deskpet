//! Things you asked Bell to remember ("remember that I park on level 3"), kept in `data.json`.

use crate::store::Fact;

const MAX: usize = 300;

/// Never stored, even when asked: they'd sit in a plain file and end up in prompts.
pub fn is_secret(text: &str) -> bool {
    let t = text.to_lowercase();
    let word = |w: &str| t.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    ["password", "passcode", "passphrase", "card number", "security code", "api key", "secret key", "one time code", "aadhaar"].iter().any(|w| t.contains(w))
        || ["pin", "otp", "cvv", "upi"].iter().any(|w| word(w))
        || t.chars().filter(|c| c.is_ascii_digit()).count() >= 12
}

const SKIP: &[&str] = &[
    "the", "and", "that", "this", "what", "whats", "when", "whens", "where", "wheres", "who", "whos", "which", "did", "does", "was", "are", "is",
    "my", "you", "your", "about", "tell", "told", "remember", "have", "has", "for", "with", "his", "her", "its", "a", "an", "i", "on", "in", "at", "to", "of", "do", "me", "am",
];

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .replace('\'', "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !SKIP.contains(w))
        .map(str::to_string)
        .collect()
}

/// park ~ parked ~ parking, bike ~ bikes; never cat ~ car
fn same(a: &str, b: &str) -> bool {
    let n = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let (a, b) = (a.chars().count(), b.chars().count());
    n == a && n == b || n >= 4 && a.max(b) - n <= 3 && a.min(b) - n <= 1
}

fn overlap(q: &[String], f: &str) -> usize {
    let f = words(f);
    q.iter().filter(|w| f.iter().any(|x| same(w, x))).count()
}

/// The fact that answers `question`: has to cover all its content words.
pub fn find<'a>(facts: &'a [Fact], question: &str) -> Option<&'a Fact> {
    let q = words(question);
    if q.is_empty() {
        return None;
    }
    // Newest first: "I parked on level 3" yesterday loses to level 5 today.
    facts.iter().rev().find(|f| overlap(&q, &f.text) == q.len())
}

/// Does `text` share a content word with the question?
pub fn related(question: &str, text: &str) -> bool {
    overlap(&words(question), text) > 0
}

/// Facts worth showing the model for this message. Only related ones: given everything, it worked
/// a sister's love of mangoes into exam advice.
pub fn relevant(facts: &[Fact], text: &str, n: usize) -> Vec<String> {
    let q = words(text);
    let mut v: Vec<(usize, usize, &Fact)> = facts.iter().enumerate().map(|(i, f)| (overlap(&q, &f.text), i, f)).filter(|(o, _, _)| *o > 0).collect();
    v.sort_by_key(|(o, i, _)| std::cmp::Reverse((*o, *i)));
    v.into_iter().take(n).map(|(_, _, f)| f.text.clone()).collect()
}

pub fn add(store: &mut crate::store::Store, text: &str) {
    let key = |s: &str| words(s).join(" ");
    let k = key(text);
    store.memories.retain(|f| key(&f.text) != k);
    let id = store.new_id();
    store.memories.push(Fact { id, text: text.to_string(), at: crate::server::unix_now() });
    let extra = store.memories.len().saturating_sub(MAX);
    store.memories.drain(..extra);
}

/// "I park my bike" -> "you park your bike"
pub fn as_you(text: &str) -> String {
    let w: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            let core = w.trim_matches(|c: char| !c.is_alphanumeric());
            let r = match core.to_lowercase().as_str() {
                "i" => "you",
                "i'm" => "you're",
                "i've" => "you've",
                "i'll" => "you'll",
                "am" => "are",
                "my" => "your",
                "mine" => "yours",
                "me" => "you",
                "myself" => "yourself",
                _ => return w.to_string(),
            };
            w.replacen(core, r, 1)
        })
        .collect();
    w.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(l: &[&str]) -> Vec<Fact> {
        l.iter().enumerate().map(|(i, t)| Fact { id: i as u64, text: t.to_string(), at: 0 }).collect()
    }

    #[test]
    fn finds_what_you_said() {
        let f = facts(&["I parked on level 3", "my sister's birthday is March 4", "I parked on level 5", "my cat is called Momo"]);
        assert_eq!(find(&f, "where did i park").unwrap().text, "I parked on level 5");
        assert_eq!(find(&f, "when is my sister's birthday").unwrap().text, "my sister's birthday is March 4");
        assert!(find(&f, "when is my exam").is_none());
        assert!(find(&f, "where is my car").is_none());
        assert_eq!(relevant(&f, "birthday gift ideas", 1), ["my sister's birthday is March 4"]);
        assert!(relevant(&f, "i am scared about my exam", 5).is_empty());
    }

    #[test]
    fn speaks_about_you() {
        assert_eq!(as_you("I'm allergic to nuts, and my bike is red"), "you're allergic to nuts, and your bike is red");
    }

    #[test]
    fn refuses_secrets() {
        assert!(is_secret("my wifi password is hunter2") && is_secret("my PIN is 1234") && is_secret("4111 1111 1111 1111"));
        assert!(!is_secret("I pinned the poster") && !is_secret("my flight is at 6:45 on gate 22"));
    }
}
