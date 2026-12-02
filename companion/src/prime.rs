//! Prime: instant voice commands that skip the AI round-trip.
//!
//!   "motivate me" / "give me a quote" / "drop a line" -> a random rally line
//!   "roll out" / "let's roll" / "mission start"       -> focus mission starts + rally cry
//!   "final speech" / "message to all" / "speech"      -> a full commander's address
//!   "mission complete" / "stand down"                 -> mission ends + honours
//!
//! Everything here is original writing in the style of a noble robot leader.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use serde_json::json;

use crate::server::{AppEvent, SharedRef};

const QUOTES: &[&str] = &[
    "Every great journey looks impossible from the beginning. Take the first step anyway.",
    "Strength is not measured by how hard you hit, {name}. It is measured by how many times you rise.",
    "The mission does not care how you feel today. Show up regardless. That is how legends are made.",
    "Pain is temporary. The person you become by enduring it is permanent.",
    "You were not built to be ordinary, {name}. Stop rehearsing small dreams.",
    "Discipline is choosing what you want most over what you want now.",
    "One hour of true focus is worth more than a day of distraction. Give me that hour.",
    "Doubt is the enemy's oldest weapon. Do not hand it to them.",
    "The future is not given, {name}. It is forged, one decision at a time.",
    "Hard roads lead to remarkable places. Keep walking.",
    "A leader is not defined by the absence of fear, but by the courage to act in spite of it.",
    "You have survived every hard day so far. Your record is perfect. Keep it that way.",
    "Small steps, taken every day, will carry you farther than any single leap.",
    "When the path grows dark, become the light that others follow.",
    "No one remembers the easy victories. They remember who refused to quit.",
    "Your mind is the strongest machine you will ever command. Command it.",
    "Do not wait for motivation, {name}. Motivation follows action. Begin.",
    "The weight you carry today is building the strength you will need tomorrow.",
    "Greatness is not one heroic moment. It is a thousand quiet ones nobody sees.",
    "Fall seven times. Rise eight. That is the only rule of war.",
    "The version of you that you dream of is on the other side of this work.",
    "Comfort has never built anything worth remembering.",
    "Focus is a blade, {name}. Keep it sharp, and nothing can stand in your way.",
    "Every expert was once a beginner who refused to give up.",
    "Today you plant. One day, you will stand in the shade of what you built.",
    "Goals point the way, {name}. Habits carry you there. Build them like armour.",
    "Even the brightest star began in darkness.",
    "There is no shortcut to anywhere worth going. So we go the long way, together.",
    "The battle is won in the preparation, long before the battle begins.",
    "Believe in your purpose, {name}, and no obstacle will be strong enough to hold you.",
    "Rest if you must, but do not quit. The mission needs you.",
    "Courage is a choice you make again every morning. Choose it now.",
    "What you do today echoes into every tomorrow you will ever have.",
    "Be stronger than your excuses.",
    "A single spark of determination can set a whole future ablaze.",
    "They will doubt you, {name}. Let your work answer them.",
];

const ROLL_OUT: &[&str] = &[
    "Then we move. Focus mission engaged, {name}. Roll out!",
    "Systems armed. Distractions locked down. {name}, roll out!",
    "The mission begins now. Twenty five minutes, full power. Roll out!",
    "All units ready. Eyes forward, {name}. Roll out!",
];

const STAND_DOWN: &[&str] = &[
    "Mission complete. You fought well today, {name}. Stand down and rest. You have earned it.",
    "Objective secured. I am proud of you, {name}. Recharge, for tomorrow we ride again.",
    "Stand down, soldier. Today you proved what you are made of.",
];

const SPEECHES: &[&str] = &[
    "{name}. Hear me. There will be days when the road seems endless and the weight feels too great to carry. \
     On those days, remember why you began. You are not here by accident. Every hour you give to your work, \
     every time you choose discipline over comfort, you are building a future no one can take from you. \
     The world does not need you to be perfect. It needs you to keep going. So stand. Lift your head. \
     The mission is not over, and I will be beside you until it is. Rise, {name}. Rise, and roll out.",
    "To {name}, and to everyone who stands with us. We did not choose an easy path. We chose a worthy one. \
     The nights will be long and the doubts will be loud, but every great thing ever built was built by \
     someone who was tired and kept working anyway. Remember this moment. One day you will look back and \
     see that it was here, in the quiet hours, that you became unstoppable. I believe in you. \
     Now let us finish what we started.",
    "To all who fight beside me, hear this. Our strength was never in our armour. It was in our will \
     to keep moving forward when every reason told us to stop. {name}, you carry that will. I have watched it \
     grow. When the battle is over, they will not remember how hard it was. They will remember that you did \
     not break. Hold the line. Protect your purpose. And never forget: the future belongs to those who refuse \
     to give up on it.",
    "{name}. Before the next battle, listen. You have already overcome more than you give yourself credit for. \
     Every setback was a lesson. Every failure, a forge. You are stronger now than you were a year ago, and \
     a year from now you will be stronger still, if you keep showing up. So do not measure yourself against \
     anyone else. Measure yourself against who you were yesterday. And today, win. Until the work is done, \
     I stand with you.",
];

/// Every fixed line, name filled in: pre-rendered by the voice server so they play instantly.
pub fn all_lines(name: &str) -> Vec<String> {
    let name = if name.is_empty() { "soldier" } else { name };
    [QUOTES, ROLL_OUT, STAND_DOWN, SPEECHES].iter().flat_map(|l| l.iter()).map(|s| s.replace("{name}", name)).collect()
}

static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Random pick that never repeats the previous line.
fn pick<'a>(list: &[&'a str]) -> &'a str {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut i = ((seed ^ (seed >> 17)) as usize).wrapping_mul(2654435761) % list.len();
    if list.len() > 1 && i == LAST.load(Ordering::Relaxed) {
        i = (i + 1) % list.len();
    }
    LAST.store(i, Ordering::Relaxed);
    list[i]
}

fn has_any(t: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| t.contains(k))
}

fn norm(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn gesture(name: &str) {
    if let Some(base) = crate::device::current_base() {
        let n = name.to_string();
        std::thread::spawn(move || {
            let _ = ureq::post(&format!("{base}/api/anim")).timeout(std::time::Duration::from_secs(3)).send_json(json!({ "name": n }));
        });
    }
}

fn robot(path: &str, body: serde_json::Value) {
    if let Some(base) = crate::device::current_base() {
        let p = path.to_string();
        std::thread::spawn(move || {
            let _ = ureq::post(&format!("{base}{p}")).timeout(std::time::Duration::from_secs(3)).send_json(body);
        });
    }
}

/// If `text` is a Prime command, carries it out and returns the line to say.
pub fn quick(shared: &SharedRef, _tx: &Sender<AppEvent>, text: &str) -> Option<String> {
    let t = norm(text);
    if t.is_empty() || t.split_whitespace().count() > 14 {
        return None; // long messages are real questions: let the AI think
    }
    let name = shared.lock().ok()?.store.prefs.name.clone();
    let fill = |s: &str| s.replace("{name}", if name.is_empty() { "soldier" } else { &name });

    if has_any(&t, &["roll out", "rollout", "let's roll", "lets roll", "mission start", "start the mission", "begin the mission", "move out"]) {
        shared.lock().ok()?.live.focus_until = crate::server::unix_now() + 25 * 60;
        robot("/api/pomodoro", json!({ "action": "start" }));
        gesture("nod");
        return Some(fill(pick(ROLL_OUT)));
    }
    if has_any(&t, &["mission complete", "mission accomplished", "stand down", "end the mission", "we're done for today", "done for today"]) {
        shared.lock().ok()?.live.focus_until = 0;
        robot("/api/pomodoro", json!({ "action": "stop" }));
        gesture("laugh");
        return Some(fill(pick(STAND_DOWN)));
    }
    if has_any(&t, &["speech", "message to all", "your message", "message to the", "message for", "address the troops", "rally the troops", "final words", "last words"]) {
        gesture("nod");
        return Some(fill(pick(SPEECHES)));
    }
    if has_any(
        &t,
        &["motivat", "inspire me", "quote", "pump me up", "hype me", "drop a line", "drop something", "give me a drop", "words of wisdom",
          "encourage me", "i need strength", "i feel like giving up", "i want to give up", "i'm tired", "im tired"],
    ) {
        gesture("nod");
        return Some(fill(pick(QUOTES)));
    }
    None
}
