//! Units, coins and dice: exact answers worked out here, never by the model.

/// (names, kind, how many base units one is)
const UNITS: &[(&[&str], char, f64)] = &[
    (&["millimetres", "millimeters", "millimetre", "millimeter", "mm"], 'l', 0.001),
    (&["centimetres", "centimeters", "centimetre", "centimeter", "cm", "cms"], 'l', 0.01),
    (&["metres", "meters", "metre", "meter", "m"], 'l', 1.0),
    (&["kilometres", "kilometers", "kilometre", "kilometer", "km", "kms"], 'l', 1000.0),
    (&["inches", "inch"], 'l', 0.0254),
    (&["feet", "foot", "ft"], 'l', 0.3048),
    (&["yards", "yard"], 'l', 0.9144),
    (&["miles", "mile"], 'l', 1609.344),
    (&["grams", "gram", "g"], 'w', 0.001),
    (&["kilograms", "kilogram", "kilos", "kilo", "kg", "kgs"], 'w', 1.0),
    (&["pounds", "pound", "lbs", "lb"], 'w', 0.453_592_37),
    (&["ounces", "ounce", "oz"], 'w', 0.028_349_523_125),
    (&["tonnes", "tonne", "tons", "ton"], 'w', 1000.0),
    (&["millilitres", "milliliters", "ml"], 'v', 0.001),
    (&["litres", "liters", "litre", "liter", "l"], 'v', 1.0),
    (&["cups", "cup"], 'v', 0.236_588_236_5),
    (&["gallons", "gallon"], 'v', 3.785_411_784),
    (&["seconds", "second"], 't', 1.0),
    (&["minutes", "minute"], 't', 60.0),
    (&["hours", "hour"], 't', 3600.0),
    (&["days", "day"], 't', 86_400.0),
    (&["weeks", "week"], 't', 604_800.0),
    (&["megabytes", "megabyte", "mb"], 'd', 1.0),
    (&["gigabytes", "gigabyte", "gb"], 'd', 1000.0),
    (&["terabytes", "terabyte", "tb"], 'd', 1_000_000.0),
];

const MONEY: &[(&[&str], &str, &str)] = &[
    (&["rupees", "rupee", "inr", "rs"], "INR", "rupees"),
    (&["dollars", "dollar", "us dollars", "usd", "bucks"], "USD", "dollars"),
    (&["euros", "euro", "eur"], "EUR", "euros"),
    (&["british pounds", "gbp", "pounds sterling", "pounds", "pound"], "GBP", "pounds"),
    (&["yen", "jpy"], "JPY", "yen"),
    (&["dirhams", "dirham", "aed"], "AED", "dirhams"),
    (&["canadian dollars", "cad"], "CAD", "Canadian dollars"),
    (&["australian dollars", "aud"], "AUD", "Australian dollars"),
    (&["singapore dollars", "sgd"], "SGD", "Singapore dollars"),
    (&["yuan", "cny"], "CNY", "yuan"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Conv {
    Done(String),
    /// amount, from, to (codes)
    Money(f64, &'static str, &'static str),
}

pub fn money_name(code: &str) -> &'static str {
    MONEY.iter().find(|m| m.1 == code).map_or("", |m| m.2)
}

fn temp(s: &str) -> Option<char> {
    match s.trim_start_matches("degrees ").trim_start_matches("degree ") {
        "celsius" | "c" | "°c" | "centigrade" => Some('c'),
        "fahrenheit" | "f" | "°f" => Some('f'),
        _ => None,
    }
}

pub fn show(x: f64) -> String {
    let r = if x.abs() >= 1.0 || x == 0.0 { (x * 100.0).round() / 100.0 } else { (x * 10_000.0).round() / 10_000.0 };
    format!("{r}")
}

fn convert(n: f64, a: &str, b: &str) -> Option<Conv> {
    if let (Some(x), Some(y)) = (temp(a), temp(b)) {
        let r = match (x, y) {
            ('c', 'f') => n * 9.0 / 5.0 + 32.0,
            ('f', 'c') => (n - 32.0) * 5.0 / 9.0,
            _ => n,
        };
        let name = |t| if t == 'c' { "Celsius" } else { "Fahrenheit" };
        return Some(Conv::Done(format!("{} {} is {} {}", show(n), name(x), show(r), name(y))));
    }
    let unit = |s: &str| UNITS.iter().find(|u| u.0.contains(&s));
    if let (Some(x), Some(y)) = (unit(a), unit(b)) {
        if x.1 != y.1 {
            return None;
        }
        let r = n * x.2 / y.2;
        let name = |u: &(&'static [&'static str], char, f64), one: bool| if one { u.0.iter().rev().find(|w| w.len() > 3 && !w.ends_with('s') || **w == "foot" || **w == "cup" || **w == "ton" || **w == "day").copied().unwrap_or(u.0[0]) } else { u.0[0] };
        return Some(Conv::Done(format!("{} {} is {} {}", show(n), name(x, n == 1.0), show(r), y.0[0])));
    }
    let cash = |s: &str| MONEY.iter().find(|m| m.0.contains(&s)).map(|m| m.1);
    match (cash(a), cash(b)) {
        (Some(x), Some(y)) if x != y => Some(Conv::Money(n, x, y)),
        _ => None,
    }
}

/// "10 miles in km", "convert 70 kg to pounds", "how many feet are in 2 metres", "100 dollars in rupees"
pub fn parse(c: &str, num: impl Fn(&str) -> Option<f64>) -> Option<Conv> {
    // whisper: "$100", "₹500", "20°C"
    let c = c.replace('°', " degrees ").replace("degrees  ", "degrees ");
    let c = ["convert ", "what is ", "what's ", "whats ", "how much is ", "change "].iter().fold(c.as_str(), |c, p| c.strip_prefix(p).unwrap_or(c)).trim();
    // "100 dollars" -> (100, "dollars")
    let amount = |s: &str| -> Option<(f64, String)> {
        let s = s.trim();
        for (sign, name) in [('$', "dollars"), ('₹', "rupees"), ('€', "euros"), ('£', "pounds")] {
            if let Some(r) = s.strip_prefix(sign) {
                return Some((num(r)?, name.into()));
            }
        }
        if let Some(u) = s.strip_prefix("a ").or(s.strip_prefix("an ")) {
            return Some((1.0, u.to_string()));
        }
        // "10km" is one word
        let glued = s.find(|x: char| x.is_alphabetic()).filter(|i| *i > 0 && s[..*i].ends_with(|x: char| x.is_ascii_digit()));
        if let Some(i) = glued {
            return Some((num(&s[..i])?, s[i..].to_string()));
        }
        let w: Vec<&str> = s.split_whitespace().collect();
        (1..w.len()).rev().find_map(|i| Some((num(&w[..i].join(" "))?, w[i..].join(" "))))
    };
    if let Some(r) = c.strip_prefix("how many ") {
        for sep in [" are in ", " is in ", " are there in ", " in ", " is ", " are "] {
            if let Some((to, from)) = r.split_once(sep) {
                let (n, a) = amount(from)?;
                return convert(n, &a, to.trim());
            }
        }
        return None;
    }
    for sep in [" to ", " in ", " into "] {
        if let Some((from, to)) = c.rsplit_once(sep) {
            let (n, a) = amount(from)?;
            return convert(n, &a, to.trim());
        }
    }
    None
}

/// A fresh random number below `n` (the hasher is seeded by the system each time).
pub fn below(n: u64) -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() % n.max(1)
}
