//! Weather, news and look-ups. No keys or accounts: Open-Meteo, Google News RSS, DuckDuckGo,
//! Wikipedia. Only the search words or the city leave the laptop, and only when you ask.
//! Turned off with `prefs.web`.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

const AGENT: &str = "Bell/0.5";

fn get(url: &str) -> Result<ureq::Response, String> {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .user_agent(AGENT)
        .build()
        .get(url)
        .call()
        .map_err(|e| {
            crate::log(&format!("web: {e}"));
            "I can't reach the internet right now.".into()
        })
}

fn get_json(url: &str) -> Result<Value, String> {
    get(url)?.into_json().map_err(|_| "I got a strange answer back.".into())
}

fn get_text(url: &str) -> Result<String, String> {
    get(url)?.into_string().map_err(|_| "I got a strange answer back.".into())
}

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Drops tags, decodes entities, squeezes spaces.
fn clean(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    let mut s = String::new();
    let mut rest = out.as_str();
    while let Some(i) = rest.find('&') {
        s.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|(_, c)| *c == ';').map(|(e, _)| e);
        let decoded = end.and_then(|e| {
            let ch = match &rest[1..e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    let v = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(v)?
                }
            };
            Some((ch, e + 1))
        });
        let (ch, skip) = decoded.unwrap_or(('&', 1));
        s.push(ch);
        rest = &rest[skip..];
    }
    s.push_str(rest);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- weather

#[derive(Clone, Debug)]
struct Place {
    asked: String,
    name: String,
    lat: f64,
    lon: f64,
}

static PLACE: Mutex<Option<Place>> = Mutex::new(None);

fn locate(city: &str) -> Result<Place, String> {
    if let Some(p) = PLACE.lock().ok().and_then(|p| p.clone()).filter(|p| p.asked == city) {
        return Ok(p);
    }
    let v = get_json(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&name={}", encode(city)))?;
    let r = &v["results"][0];
    let (Some(lat), Some(lon)) = (r["latitude"].as_f64(), r["longitude"].as_f64()) else {
        return Err(format!("I don't know a place called {city}."));
    };
    let p = Place { asked: city.to_string(), name: r["name"].as_str().unwrap_or(city).to_string(), lat, lon };
    if let Ok(mut g) = PLACE.lock() {
        *g = Some(p.clone());
    }
    Ok(p)
}

/// WMO weather code in words.
fn sky(code: i64) -> &'static str {
    match code {
        0 => "clear",
        1 | 2 => "partly cloudy",
        3 => "cloudy",
        45 | 48 => "foggy",
        51..=57 => "drizzling",
        61 | 63 | 66 | 80 | 81 => "rainy",
        65 | 67 | 82 => "pouring",
        71..=77 | 85 | 86 => "snowy",
        95..=99 => "stormy",
        _ => "changeable",
    }
}

fn weather_text(place: &str, v: &Value, tomorrow: bool) -> Option<String> {
    let i = usize::from(tomorrow);
    let d = &v["daily"];
    let hi = d["temperature_2m_max"][i].as_f64()?.round();
    let lo = d["temperature_2m_min"][i].as_f64()?.round();
    let rain = d["precipitation_probability_max"][i].as_f64().unwrap_or(0.0).round();
    let wet = if rain >= 60.0 {
        format!("{rain} percent chance of rain, take an umbrella")
    } else if rain >= 25.0 {
        format!("{rain} percent chance of rain")
    } else {
        "rain is unlikely".into()
    };
    if tomorrow {
        let code = d["weather_code"][i].as_i64()?;
        return Some(format!("Tomorrow in {place} looks {}, {lo} to {hi} degrees, and {wet}.", sky(code)));
    }
    let c = &v["current"];
    let t = c["temperature_2m"].as_f64()?.round();
    let feels = c["apparent_temperature"].as_f64().unwrap_or(t).round();
    let feels = if (feels - t).abs() >= 3.0 { format!(", feels like {feels}") } else { String::new() };
    Some(format!("It's {t} degrees and {} in {place}{feels}. High of {hi} today, and {wet}.", sky(c["weather_code"].as_i64()?)))
}

pub fn weather(city: &str, tomorrow: bool) -> Result<String, String> {
    let p = locate(city)?;
    let v = get_json(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,weather_code\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=2",
        p.lat, p.lon
    ))?;
    weather_text(&p.name, &v, tomorrow).ok_or("The forecast came back empty.".into())
}

// ---------------------------------------------------------------- news

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<(&'a str, &'a str)> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some((&s[i..j], &s[j + b.len()..]))
}

fn headlines(rss: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = rss;
    while let Some((item, after)) = between(rest, "<item>", "</item>") {
        rest = after;
        let Some((t, _)) = between(item, "<title>", "</title>") else { continue };
        let t = clean(t.trim_start_matches("<![CDATA[").trim_end_matches("]]>"));
        // "Headline - The Hindu" -> "Headline"
        let t = t.rsplit_once(" - ").map(|(h, _)| h.to_string()).unwrap_or(t);
        if !t.is_empty() {
            out.push(t);
        }
        if out.len() >= n {
            break;
        }
    }
    out
}

pub fn news(topic: Option<&str>) -> Result<String, String> {
    let url = match topic {
        Some(t) => format!("https://news.google.com/rss/search?q={}&hl=en-IN&gl=IN&ceid=IN:en", encode(&format!("{t} when:7d"))),
        None => "https://news.google.com/rss?hl=en-IN&gl=IN&ceid=IN:en".into(),
    };
    let h = headlines(&get_text(&url)?, 3);
    if h.is_empty() {
        return Err("I found no headlines.".into());
    }
    let intro = topic.map(|t| format!("On {t}")).unwrap_or("Top stories".into());
    Ok(format!("{intro}. {}.", h.join(". ")))
}

pub fn top_headline() -> Option<String> {
    headlines(&get_text("https://news.google.com/rss?hl=en-IN&gl=IN&ceid=IN:en").ok()?, 1).pop()
}

/// "What time is it in Tokyo"
pub fn time_in(city: &str) -> Result<String, String> {
    let p = locate(city)?;
    let v = get_json(&format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&timezone=auto&forecast_days=1&current=is_day", p.lat, p.lon))?;
    let off = v["utc_offset_seconds"].as_i64().ok_or("I couldn't get the time there.")?;
    let there = crate::server::unix_now() as i64 + off;
    let (days, secs) = (there.div_euclid(86_400), there.rem_euclid(86_400));
    let t = crate::clock::hm_12(&format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60));
    let (y, m, d) = crate::store::civil_from_days(days);
    let today = crate::win::local_now().date();
    let date = format!("{y:04}-{m:02}-{d:02}");
    Ok(format!("It's {t}{} in {}.", if date == today { "" } else if date > today { " tomorrow" } else { " yesterday" }, p.name))
}

/// Daily reference rates (frankfurter.dev, no key).
pub fn money(n: f64, from: &str, to: &str) -> Result<String, String> {
    let v = get_json(&format!("https://api.frankfurter.dev/v2/rates?base={from}&quotes={to}"))?;
    let rate = v[0]["rate"].as_f64().ok_or("I couldn't get that exchange rate.")?;
    let name = crate::convert::money_name;
    Ok(format!("{} {} is about {} {}.", crate::convert::show(n), name(from), crate::convert::show(n * rate), name(to)))
}

// ---------------------------------------------------------------- look-ups

fn ddg_snippets(html: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("class=\"result__snippet\"") {
        rest = &rest[i..];
        let Some((body, after)) = between(rest, ">", "</a>") else { break };
        let t = clean(body);
        if t.len() > 20 {
            out.push(t);
        }
        rest = after;
        if out.len() >= n {
            break;
        }
    }
    out
}

fn wikipedia(q: &str) -> Result<Vec<String>, String> {
    let v = get_json(&format!(
        "https://en.wikipedia.org/w/api.php?action=query&format=json&generator=search&gsrlimit=2&prop=extracts&exintro=1&explaintext=1&exsentences=3&gsrsearch={}",
        encode(q)
    ))?;
    let mut pages: Vec<&Value> = v["query"]["pages"].as_object().map(|o| o.values().collect()).unwrap_or_default();
    pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(99));
    Ok(pages.iter().filter_map(|p| p["extract"].as_str()).map(clean).filter(|t| t.len() > 20).collect())
}

/// Short text snippets about `q`, best first.
pub fn search(q: &str) -> Result<Vec<String>, String> {
    // Both at once: Wikipedia states facts plainly, web results are fresher.
    let q2 = q.to_string();
    let wiki = std::thread::spawn(move || wikipedia(&q2));
    let mut out = get_text(&format!("https://html.duckduckgo.com/html/?q={}", encode(q))).map(|h| ddg_snippets(&h, 4)).unwrap_or_default();
    match wiki.join().unwrap_or_else(|_| Err("Wikipedia lookup failed".into())) {
        Ok(w) => out.extend(w),
        Err(e) if out.is_empty() => return Err(e),
        Err(_) => {}
    }
    if out.is_empty() {
        return Err(format!("I found nothing about {q}."));
    }
    for s in &mut out {
        if s.len() > 400 {
            *s = s.chars().take(400).collect();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cleans_html() {
        assert_eq!(clean("A <b>fast</b> &amp; safe&#x27;s  R&D &#8377;5"), "A fast & safe's R&D ₹5");
        assert_eq!(clean("tail &"), "tail &");
        assert_eq!(encode("rust & go"), "rust%20%26%20go");
    }

    #[test]
    fn reads_headlines_and_snippets() {
        let rss = "<channel><title>Top</title><item><title>Big - bad day - The Hindu</title></item><item><title>Two &amp; two - BBC</title></item></channel>";
        assert_eq!(headlines(rss, 3), ["Big - bad day", "Two & two"]);
        let html = r#"<a class="result__snippet" href="x">A <b>language</b> for reliable software.</a><a class="result__snippet" href="y">short</a>"#;
        assert_eq!(ddg_snippets(html, 4), ["A language for reliable software."]);
    }

    #[test]
    fn weather_sounds_spoken() {
        let v = json!({ "current": { "temperature_2m": 20.8, "apparent_temperature": 26.0, "weather_code": 3 },
            "daily": { "weather_code": [3, 61], "temperature_2m_max": [29.4, 25.0], "temperature_2m_min": [18.8, 17.0], "precipitation_probability_max": [0, 80] } });
        assert_eq!(weather_text("Pune", &v, false).unwrap(), "It's 21 degrees and cloudy in Pune, feels like 26. High of 29 today, and rain is unlikely.");
        assert_eq!(weather_text("Pune", &v, true).unwrap(), "Tomorrow in Pune looks rainy, 17 to 25 degrees, and 80 percent chance of rain, take an umbrella.");
    }

    /// Real services: `cargo test live_web -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_web() {
        println!("{}", weather("Pune", false).unwrap());
        println!("{}", news(None).unwrap());
        println!("{}", news(Some("cricket")).unwrap());
        println!("{:#?}", search("who is alan turing").unwrap());
        println!("{:#?}", wikipedia("alan turing").unwrap());
    }
}
