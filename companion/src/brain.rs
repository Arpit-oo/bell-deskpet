//! Which model thinks for Bell. Local Ollama by default: nothing leaves the laptop.
//! Optionally any OpenAI-compatible service (Gemini, Claude, OpenAI, OpenRouter, LM Studio...)
//! with your own key; if it fails, the local model answers instead.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

use crate::store::Prefs;

pub const OLLAMA: &str = "http://127.0.0.1:11434";
/// Best first; the first one pulled is used when no model is picked.
/// 3b before 1.5b (2026-12-26): right tool 5/5 vs 3/5 and still ~0.5 s. The 7b (4.2 GB)
/// + whisper + RVC overflows the 6 GB GPU and froze the laptop, so it's only a last resort.
const MODELS: [&str; 3] = ["qwen2.5:3b", "qwen2.5:1.5b", "qwen2.5:7b"];

#[derive(Clone, Default, PartialEq)]
struct Conf {
    cloud: bool,
    local_model: String,
    base: String,
    model: String,
}

static CONF: Mutex<Option<Conf>> = Mutex::new(None);

fn conf() -> Conf {
    CONF.lock().ok().and_then(|c| c.clone()).unwrap_or_default()
}

/// Called every main-loop tick; cheap when nothing changed.
pub fn configure(p: &Prefs) {
    let c = Conf {
        cloud: p.brain == "cloud",
        local_model: p.brain_model.trim().to_string(),
        base: p.cloud_base.trim().trim_end_matches('/').to_string(),
        model: p.cloud_model.trim().to_string(),
    };
    if let Ok(mut g) = CONF.lock() {
        if g.as_ref() != Some(&c) {
            *g = Some(c);
        }
    }
}

pub fn agent(secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(800)).timeout(Duration::from_secs(secs)).build()
}

// ---------------------------------------------------------------- local

pub fn pulled_models() -> Option<Vec<String>> {
    let v: Value = agent(2).get(&format!("{OLLAMA}/api/tags")).call().ok()?.into_json().ok()?;
    Some(v["models"].as_array()?.iter().filter_map(|m| m["name"].as_str().map(str::to_string)).collect())
}

fn choose(have: &[String], wanted: &str) -> Option<String> {
    let has = |m: &str| have.iter().find(|h| *h == m || h.strip_suffix(":latest") == Some(m)).cloned();
    Some(wanted).filter(|w| !w.is_empty()).and_then(has).or_else(|| MODELS.iter().find_map(|m| has(m)))
}

/// The model that would answer, given what's installed.
pub fn pick(have: &[String]) -> Option<String> {
    choose(have, &conf().local_model)
}

pub fn local_model() -> String {
    choose(&pulled_models().unwrap_or_default(), &conf().local_model).unwrap_or_else(|| MODELS[0].into())
}

/// The local brain is up and has a usable model.
/// Loads the local model in the background if Ollama has let it go (it does after an hour), so the
/// wait happens while you're still speaking. Same context size as a chat, or it would load twice.
pub fn warm() {
    static AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if is_cloud() {
        return;
    }
    if let Ok(mut t) = AT.lock() {
        if t.is_some_and(|t| t.elapsed() < Duration::from_secs(45 * 60)) {
            return;
        }
        *t = Some(std::time::Instant::now());
    }
    std::thread::spawn(|| {
        if local_ready() {
            let body = json!({ "model": local_model(), "prompt": "", "keep_alive": "60m", "options": { "num_ctx": 4096, "num_thread": 4 } });
            let ok = agent(300).post(&format!("{OLLAMA}/api/generate")).send_json(body).is_ok();
            crate::log(if ok { "local brain warmed up" } else { "local brain didn't load" });
        }
    });
}

pub fn local_ready() -> bool {
    pulled_models().is_some_and(|h| choose(&h, &conf().local_model).is_some())
}

fn local_chat(messages: &[Value], tools: Option<&Value>, format: Option<&Value>, max: u32) -> Result<Value, String> {
    let model = local_model();
    let mut body = json!({
        "model": model,
        "messages": messages,
        "stream": false,
        "keep_alive": "60m",
        // Cap the output: small models can loop forever (seen: 1.5b in the Hindi persona ran > 2 min).
        // Repeat penalty stops "Mitron, Mitron, Mitron..." loops.
        "options": { "temperature": 0.5, "num_ctx": 4096, "num_predict": max,
                     "repeat_penalty": 1.2, "repeat_last_n": 64, "num_thread": 4 },
    });
    // Thinking models would spend the whole budget on thoughts nobody hears.
    if ["qwen3", "deepseek-r1", "gpt-oss", "gemma4"].iter().any(|m| model.starts_with(m)) {
        body["think"] = json!(false);
    }
    if let Some(t) = tools {
        body["tools"] = t.clone();
    }
    if let Some(f) = format {
        body["format"] = f.clone();
    }
    let v: Value = agent(90)
        .post(&format!("{OLLAMA}/api/chat"))
        .send_json(body)
        .map_err(|e| format!("local brain unavailable: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;
    Ok(v["message"].clone())
}

// ---------------------------------------------------------------- cloud

/// Only https, or a server on this machine: the key must never travel in the clear.
pub fn base_ok(base: &str) -> bool {
    let host = |s: &str| s.split(['/', ':']).next().unwrap_or("").to_string();
    match (base.strip_prefix("https://"), base.strip_prefix("http://")) {
        (Some(r), _) => host(r).contains('.') && !r.contains('@'),
        (_, Some(r)) => matches!(host(r).as_str(), "localhost" | "127.0.0.1") && !r.contains('@'),
        _ => false,
    }
}

fn cloud_post(c: &Conf, body: Value) -> Result<Value, String> {
    if !base_ok(&c.base) || c.model.is_empty() {
        return Err("cloud brain isn't set up".into());
    }
    let mut req = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout(Duration::from_secs(25))
        .redirects(0) // never carry the key to another host
        .build()
        .post(&format!("{}/chat/completions", c.base));
    if let Some(k) = key::load(&c.base) {
        req = req.set("Authorization", &format!("Bearer {k}"));
    }
    match req.send_json(body) {
        Ok(r) if r.status() < 300 => r.into_json().map_err(|e| e.to_string()),
        Ok(r) | Err(ureq::Error::Status(_, r)) => {
            let code = r.status();
            Err(match code {
                401 | 403 => "the cloud key was refused".into(),
                404 => "the cloud service doesn't know that model".into(),
                429 => "the cloud brain is out of free requests for now".into(),
                _ => format!("the cloud brain answered {code}"),
            })
        }
        Err(_) => Err("couldn't reach the cloud brain".into()),
    }
}

fn cloud_chat(c: &Conf, messages: &[Value], tools: Option<&Value>, max: u32) -> Result<Value, String> {
    // Room for models that think before they answer; `tidy_reply` still keeps speech short.
    let mut body = json!({ "model": c.model, "messages": messages, "max_tokens": max.max(1024) });
    if let Some(t) = tools {
        body["tools"] = t.clone();
    }
    let v = cloud_post(c, body)?;
    let m = v["choices"][0]["message"].clone();
    if m.is_object() { Ok(m) } else { Err("the cloud brain sent an empty answer".into()) }
}

/// Models the service offers, for the picker in Settings.
pub fn cloud_models() -> Result<Vec<String>, String> {
    let c = conf();
    if !base_ok(&c.base) {
        return Err("pick a service first".into());
    }
    let k = key::load(&c.base).unwrap_or_default();
    let v: Value = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .redirects(0)
        .build()
        .get(&format!("{}/models", c.base))
        .set("Authorization", &format!("Bearer {k}"))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(401 | 403, _) => "the key was refused".to_string(),
            ureq::Error::Status(n, _) => format!("the service answered {n}"),
            _ => "couldn't reach the service".into(),
        })?
        .into_json()
        .map_err(|e| e.to_string())?;
    let mut l: Vec<String> =
        v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).map(|s| s.trim_start_matches("models/").to_string()).collect();
    l.sort();
    Ok(l)
}

/// True when words go to a cloud service right now.
pub fn is_cloud() -> bool {
    let c = conf();
    c.cloud && base_ok(&c.base) && !c.model.is_empty()
}

pub fn has_key() -> bool {
    key::load(&conf().base).is_some()
}

pub fn save_key(k: &str) -> Result<(), String> {
    let c = conf();
    if !base_ok(&c.base) {
        return Err("pick a service first".into());
    }
    key::save(&c.base, k.trim())
}

// ---------------------------------------------------------------- one door for both

pub struct Reply {
    /// Assistant message as the service sent it (push it back before tool results).
    pub message: Value,
    /// The cloud failed and the local model answered.
    pub fell_back: bool,
}

/// System / user / assistant text only: what any other service understands.
fn plain(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .filter_map(|m| match m["role"].as_str()? {
            "tool" => Some(json!({ "role": "user", "content": format!("(result: {})", m["content"].as_str().unwrap_or("")) })),
            r => Some(json!({ "role": r, "content": m["content"].as_str().filter(|c| !c.is_empty())? })),
        })
        .collect()
}

pub fn chat(messages: &[Value], tools: Option<&Value>, max: u32) -> Result<Reply, String> {
    if is_cloud() {
        match cloud_chat(&conf(), messages, tools, max) {
            Ok(message) => return Ok(Reply { message, fell_back: false }),
            Err(e) => crate::log(&format!("brain: {e}; using the local one")),
        }
        return local_chat(&plain(messages), tools, None, max).map(|message| Reply { message, fell_back: true });
    }
    local_chat(messages, tools, None, max).map(|message| Reply { message, fell_back: false })
}

/// Structured output (pasted lists): always local.
/// Words from the laptop's own model, whatever the cloud switch says. For private text.
pub fn text_local(messages: &[Value], max: u32) -> Result<String, String> {
    Ok(local_chat(messages, None, None, max)?["content"].as_str().unwrap_or("").trim().to_string())
}

pub fn json_local(messages: &[Value], schema: &Value) -> Result<Value, String> {
    local_chat(messages, None, Some(schema), 1500)
}

/// (tool name, arguments, call id), from either API's shape.
pub fn calls(message: &Value) -> Vec<(String, Value, String)> {
    message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let f = &c["function"];
            let args = match f["arguments"].as_str() {
                Some(s) => serde_json::from_str(s).unwrap_or(Value::Null),
                None => f["arguments"].clone(),
            };
            (f["name"].as_str().unwrap_or("").to_string(), args, c["id"].as_str().unwrap_or("").to_string())
        })
        .collect()
}

pub fn tool_result(name: &str, id: &str, result: &Value) -> Value {
    let mut m = json!({ "role": "tool", "content": result.to_string(), "tool_name": name });
    if !id.is_empty() {
        m["tool_call_id"] = json!(id);
        m.as_object_mut().unwrap().remove("tool_name"); // strict services reject unknown fields
    }
    m
}

/// The key, encrypted for this Windows user (DPAPI), tied to the service it was typed for.
mod key {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    fn path() -> std::path::PathBuf {
        crate::store::path().with_file_name("cloud.key")
    }

    fn crypt(data: &[u8], lock: bool) -> Option<Vec<u8>> {
        let n = std::ptr::null();
        let nm = std::ptr::null_mut();
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: nm as *mut u8 };
        unsafe {
            let ok = if lock {
                CryptProtectData(&input, n, std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            };
            if ok == 0 || out.pbData.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData as _);
            Some(v)
        }
    }

    pub fn seal(base: &str, key: &str) -> Option<Vec<u8>> {
        crypt(format!("{base}\n{key}").as_bytes(), true)
    }

    pub fn unseal(base: &str, blob: &[u8]) -> Option<String> {
        let s = String::from_utf8(crypt(blob, false)?).ok()?;
        let (b, k) = s.split_once('\n')?;
        (b == base && !k.is_empty()).then(|| k.to_string())
    }

    pub fn load(base: &str) -> Option<String> {
        unseal(base, &std::fs::read(path()).ok()?)
    }

    pub fn save(base: &str, key: &str) -> Result<(), String> {
        if key.is_empty() {
            return match std::fs::remove_file(path()) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        let blob = seal(base, key).ok_or("Windows couldn't encrypt the key")?;
        std::fs::write(path(), blob).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_a_model() {
        let have: Vec<String> = ["qwen2.5:1.5b", "qwen2.5:3b", "mistral:latest"].map(String::from).to_vec();
        assert_eq!(choose(&have, "").as_deref(), Some("qwen2.5:3b"));
        assert_eq!(choose(&have, "mistral").as_deref(), Some("mistral:latest"));
        assert_eq!(choose(&have, "gone:1b").as_deref(), Some("qwen2.5:3b"));
        assert_eq!(choose(&[], ""), None);
    }

    #[test]
    fn key_only_goes_to_safe_addresses() {
        assert!(base_ok("https://generativelanguage.googleapis.com/v1beta/openai") && base_ok("http://localhost:1234/v1"));
        for b in ["http://example.com/v1", "http://localhost.evil.com/v1", "http://localhost@evil.com", "ftp://x.y", "", "https://a@b.com"] {
            assert!(!base_ok(b), "{b}");
        }
    }

    #[test]
    fn key_is_encrypted_and_tied_to_its_service() {
        let blob = key::seal("https://a.com/v1", "sk-secret").unwrap();
        assert!(!blob.windows(9).any(|w| w == b"sk-secret"));
        assert_eq!(key::unseal("https://a.com/v1", &blob).as_deref(), Some("sk-secret"));
        assert_eq!(key::unseal("https://b.com/v1", &blob), None);
    }

    #[test]
    fn reads_both_tool_call_shapes() {
        let ollama = json!({ "tool_calls": [{ "function": { "name": "volume", "arguments": { "percent": 20 } } }] });
        let openai = json!({ "tool_calls": [{ "id": "c1", "function": { "name": "volume", "arguments": "{\"percent\":20}" } }] });
        assert_eq!(calls(&ollama), vec![("volume".into(), json!({ "percent": 20 }), "".into())]);
        assert_eq!(calls(&openai), vec![("volume".into(), json!({ "percent": 20 }), "c1".into())]);
        let r = tool_result("volume", "c1", &json!({ "ok": true }));
        assert!(r["tool_call_id"] == "c1" && r.get("tool_name").is_none());
        let p = plain(&[openai, json!({ "role": "user", "content": "hi" }), r]);
        assert_eq!(p.len(), 2);
    }
}
