//! Time said the way people say it, plus a line that fits the hour:
//! "It's quarter to 4 in the morning. Most people are asleep. You're awake."

/// "quarter to 4 in the morning", "half past 2 in the afternoon", "midnight", "3:47 at night".
pub fn spoken(h: u32, m: u32) -> String {
    let h12 = |h: u32| if h % 12 == 0 { 12 } else { h % 12 };
    match (h, m) {
        (0, 0) => return "midnight".into(),
        (12, 0) => return "noon".into(),
        _ => {}
    }
    // Past :30 we talk about the next hour ("quarter to 4"), and its part of day.
    let next = (h + 1) % 24;
    let to = |n: &str| match next {
        0 => format!("{n} to midnight"),
        12 => format!("{n} to noon"),
        _ => format!("{n} to {} {}", h12(next), part(next)),
    };
    let past = |c: String| format!("{c} {}", part(h));
    match m {
        0 => past(format!("{} o'clock", h12(h))),
        15 => past(format!("quarter past {}", h12(h))),
        30 => past(format!("half past {}", h12(h))),
        45 => to("quarter"),
        m if m % 5 == 0 && m < 30 => past(format!("{m} past {}", h12(h))),
        m if m % 5 == 0 => to(&(60 - m).to_string()),
        m => past(format!("{}:{m:02}", h12(h))),
    }
}

fn part(h: u32) -> &'static str {
    match h {
        0..=11 => "in the morning",
        12..=16 => "in the afternoon",
        17..=20 => "in the evening",
        _ => "at night",
    }
}

/// "18:00" -> "6 PM" (reminder confirmations).
pub fn hm_12(t: &str) -> String {
    let (h, m) = parse_hm(t);
    let (h12, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
    if m == 0 { format!("{h12} {ap}") } else { format!("{h12}:{m:02} {ap}") }
}

/// "18:00" -> "शाम 6 बजे"
pub fn hm_hi(t: &str) -> String {
    let (h, m) = parse_hm(t);
    hi(h, m)
}

fn hi(h: u32, m: u32) -> String {
    let part = match h {
        4..=11 => "सुबह",
        12..=15 => "दोपहर",
        16..=19 => "शाम",
        _ => "रात",
    };
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    if m == 0 { format!("{part} {h12} बजे") } else { format!("{part} {h12} बजकर {m} मिनट") }
}

fn parse_hm(t: &str) -> (u32, u32) {
    t.split_once(':').map(|(h, m)| (h.parse().unwrap_or(0), m.parse().unwrap_or(0))).unwrap_or((0, 0))
}

/// What the hour means for you. `pick` varies the line (any number).
fn flavor(h: u32, pick: usize, hindi: bool) -> &'static str {
    let pool: &[&str] = match (h, hindi) {
        (0..=4, false) => &[
            "Most people are asleep. You're awake. Make it count.",
            "The whole city's asleep and you're still going. Respect.",
            "Quiet hours. Nobody's watching. Perfect time to build.",
        ],
        (5..=7, false) => &[
            "Early start. Most people are still in bed and you're already up.",
            "The day hasn't started for anyone else yet. You're ahead.",
        ],
        (8..=11, false) => &["Morning hours are your sharpest. Spend them on the hard thing.", "Prime focus time. Pick the big task."],
        (12..=13, false) => &["Lunch time. Eat something real, then back at it.", "Midday. Refuel, then finish strong."],
        (14..=16, false) => &["Afternoon slump hits about now. Push through it.", "Afternoon. One more solid block before evening."],
        (17..=20, false) => &["Evening. Wrap up what you started.", "Day's winding down. Close one more loop."],
        (_, false) => &["Getting late. Finish one thing, then rest.", "Late evening. Last push, then sleep."],
        (0..=4, true) => &["ज़्यादातर लोग सो रहे हैं, और आप जाग रहे हैं।", "पूरा शहर सो रहा है, आप अभी भी डटे हैं।"],
        (5..=7, true) => &["सुबह जल्दी! लोग अभी सो रहे हैं, आप आगे हैं।"],
        (8..=11, true) => &["सुबह का समय सबसे तेज़ होता है। बड़ा काम अभी कीजिए।"],
        (12..=16, true) => &["दोपहर हो गई। थोड़ा खाइए, फिर काम पर।"],
        (17..=20, true) => &["शाम हो गई। जो शुरू किया, उसे पूरा कीजिए।"],
        (_, true) => &["देर हो रही है। एक काम पूरा कीजिए, फिर आराम।"],
    };
    pool[pick % pool.len()]
}

/// "It's quarter to 4 in the morning. Most people are asleep. You're awake. Make it count."
pub fn line(h: u32, m: u32, pick: usize, hindi: bool) -> String {
    if hindi {
        format!("अभी {} हुए हैं। {}", hi(h, m), flavor(h, pick, true))
    } else {
        format!("It's {}. {}", spoken(h, m), flavor(h, pick, false))
    }
}

/// Just the time, for a greeting prefix: "It's quarter to 4 in the morning."
pub fn now_prefix(h: u32, m: u32, hindi: bool) -> String {
    if hindi { format!("अभी {} हुए हैं।", hi(h, m)) } else { format!("It's {}.", spoken(h, m)) }
}

/// Late at night (1-4 AM), said once a night.
pub fn late_night(h: u32, m: u32, name: &str, hindi: bool) -> String {
    if hindi {
        format!("अभी {} हुए हैं, {name}। सब सो रहे हैं। नींद भी ज़रूरी है।", hi(h, m))
    } else {
        format!("It's {}, {name}. Most people are asleep and you're still up. Respect, but sleep is a feature too.", spoken(h, m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_time_like_people() {
        assert_eq!(spoken(3, 45), "quarter to 4 in the morning");
        assert_eq!(spoken(14, 30), "half past 2 in the afternoon");
        assert_eq!(spoken(0, 0), "midnight");
        assert_eq!(spoken(12, 0), "noon");
        assert_eq!(spoken(23, 50), "10 to midnight");
        assert_eq!(spoken(9, 15), "quarter past 9 in the morning");
        assert_eq!(spoken(16, 45), "quarter to 5 in the evening");
        assert_eq!(spoken(3, 47), "3:47 in the morning");
        assert_eq!(spoken(19, 0), "7 o'clock in the evening");
    }

    #[test]
    fn night_line_mentions_sleepers() {
        assert!(line(3, 45, 0, false).starts_with("It's quarter to 4 in the morning. Most people are asleep"));
    }

    #[test]
    fn clock_strings() {
        assert_eq!(hm_12("18:00"), "6 PM");
        assert_eq!(hm_12("00:05"), "12:05 AM");
        assert_eq!(hm_hi("18:00"), "शाम 6 बजे");
        assert_eq!(hm_hi("07:30"), "सुबह 7 बजकर 30 मिनट");
        assert_eq!(hm_hi("22:00"), "रात 10 बजे");
    }
}
