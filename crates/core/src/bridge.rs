//! AgenticOS bridge.
//!
//! When an AgenticOS instance is listening on 127.0.0.1, the widget reads
//! `GET /api/limits` and `GET /api/limits-status` and treats that as the live
//! source. A manual refresh `POST`s `/api/limits-refresh` with the instance
//! token from `GET /api/instance`, then reads the same payload back.
//!
//! The token stays in memory, is never serialized, and is only sent to that
//! one refresh endpoint. Nothing here opens a CLI credential file. Only
//! `http://127.0.0.1:{port}` is contacted.

use std::fmt;
use std::time::Duration;

#[cfg(test)]
use std::io::{Read, Write};
#[cfg(test)]
use std::net::{TcpListener, TcpStream};

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use crate::model::{Issue, MoneyReading, ProviderConfig, ProviderSnapshot, WindowReading};

const USER_AGENT: &str = "ai-limits-desktop-counter";

#[derive(Clone)]
pub struct Instance {
    pub port: u16,
    pub instance: String,
    pub label: String,
    token: Option<String>,
}

impl Instance {
    pub fn has_token(&self) -> bool {
        self.token.as_ref().is_some_and(|t| !t.is_empty())
    }

    fn token(&self) -> Option<&str> {
        self.token.as_deref().filter(|t| !t.is_empty())
    }
}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Instance")
            .field("port", &self.port)
            .field("instance", &self.instance)
            .field("label", &self.label)
            .field("token", &self.token.as_ref().map(|_| "redacted"))
            .finish()
    }
}

pub fn choose_instance<'a>(found: &'a [Instance], prefer: &str) -> Option<&'a Instance> {
    if found.is_empty() {
        return None;
    }
    if prefer != "any" {
        if let Some(hit) = found.iter().find(|item| item.instance == prefer) {
            return Some(hit);
        }
    }
    found.first()
}

#[derive(Debug)]
pub struct BridgeError {
    pub message: String,
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(timeout)
        .redirects(0)
        .build()
}

fn url(port: u16, path: &str) -> String {
    format!("http://127.0.0.1:{port}{path}")
}

fn get_json(port: u16, path: &str, timeout: Duration) -> Result<Value, BridgeError> {
    let response = agent(timeout)
        .get(&url(port, path))
        .set("user-agent", USER_AGENT)
        .set("accept", "application/json")
        .call()
        .map_err(|err| BridgeError {
            message: format!("GET {path} failed: {err}"),
        })?;
    let status = response.status();
    let text = response.into_string().map_err(|err| BridgeError {
        message: format!("GET {path} body: {err}"),
    })?;
    if text.len() > 1_000_000 {
        return Err(BridgeError {
            message: format!("GET {path} response is too large"),
        });
    }
    if !(200..300).contains(&status) {
        return Err(BridgeError {
            message: format!("GET {path} returned {status}"),
        });
    }
    serde_json::from_str(&text).map_err(|_| BridgeError {
        message: format!("GET {path} was not JSON"),
    })
}

pub fn probe_port(port: u16) -> Option<Instance> {
    let value = get_json(port, "/api/instance", Duration::from_millis(800)).ok()?;
    let instance = value.get("instance")?.as_str()?.to_string();
    if instance.is_empty() {
        return None;
    }
    let label = value
        .get("label")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&instance)
        .to_string();
    let token = value
        .get("token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    Some(Instance {
        port,
        instance,
        label,
        token,
    })
}

/// Probes all ports at the same time, so a closed port (which can take its full timeout on
/// Windows) does not add up. Results keep the order of `ports`.
pub fn probe(ports: &[u16]) -> Vec<Instance> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = ports
            .iter()
            .map(|port| scope.spawn(move || probe_port(*port)))
            .collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect()
    })
}

pub fn read_limits(instance: &Instance) -> Result<(Value, Value), BridgeError> {
    let limits = get_json(instance.port, "/api/limits", Duration::from_secs(4))?;
    let status = get_json(instance.port, "/api/limits-status", Duration::from_secs(4)).unwrap_or_else(|_| json!({}));
    if !limits.is_object() {
        return Err(BridgeError {
            message: "AgenticOS /api/limits was not an object".into(),
        });
    }
    Ok((limits, status))
}

pub fn refresh_provider(instance: &Instance, provider_id: &str) -> Result<(), BridgeError> {
    let Some(token) = instance.token() else {
        return Err(BridgeError {
            message: "AgenticOS did not share a refresh token".into(),
        });
    };
    let response = agent(Duration::from_secs(55))
        .post(&url(instance.port, "/api/limits-refresh"))
        .set("user-agent", USER_AGENT)
        .set("content-type", "application/json")
        .set("x-aos-token", token)
        .send_json(json!({ "harness": provider_id }))
        .map_err(|err| BridgeError {
            message: format!("refresh {provider_id} failed: {err}"),
        })?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(BridgeError {
            message: format!("refresh {provider_id} returned {status}"),
        });
    }
    Ok(())
}

pub fn map_limits(
    limits: &Value,
    status: &Value,
    providers: &[ProviderConfig],
    order: &[String],
    now: DateTime<Utc>,
) -> Vec<ProviderSnapshot> {
    let mut out = Vec::new();
    for id in order {
        let Some(provider) = providers.iter().find(|item| &item.id == id) else {
            continue;
        };
        out.push(map_one(provider, limits.get(&provider.id), status.get(&provider.id), now));
    }
    out
}

fn map_one(provider: &ProviderConfig, entry: Option<&Value>, status: Option<&Value>, now: DateTime<Utc>) -> ProviderSnapshot {
    let entry = entry.filter(|v| v.is_object());
    let plan = entry
        .and_then(|v| v.get("plan"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let updated_at = entry
        .and_then(|v| v.get("updatedAt"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let mut windows = Vec::new();
    let mut money = Vec::new();
    if let Some(listed) = entry.and_then(|v| v.get("money")).and_then(|v| v.as_array()) {
        for (index, item) in listed.iter().enumerate() {
            if let Some(row) = money_row(item, &format!("money-{index}")) {
                money.push(row);
            }
        }
    }
    if let Some(raw) = entry.and_then(|v| v.get("windows")).and_then(|v| v.as_object()) {
        let mut keys: Vec<&String> = raw.keys().collect();
        keys.sort_by_key(|key| window_rank(key));
        for key in keys {
            let Some(value) = raw.get(key) else { continue };
            if is_spend(key, value) {
                if let Some(row) = money_row(value, key) {
                    money.push(row);
                    continue;
                }
            }
            if let Some(window) = window_row(key, value, now) {
                windows.push(window);
            }
        }
    }
    let issue = issue_from(status);
    let installed = !matches!(
        status.and_then(|v| v.get("reason")).and_then(|v| v.as_str()),
        Some("not-installed" | "no-terminal")
    );
    let status_at = status.and_then(|v| v.get("at")).and_then(|v| v.as_str());
    let stale = issue.is_some() && !windows.is_empty() && !status_is_older(status_at, updated_at.as_deref());
    let issue = if status_is_older(status_at, updated_at.as_deref()) && !windows.is_empty() {
        None
    } else {
        issue
    };
    ProviderSnapshot {
        id: provider.id.clone(),
        name: provider.name.clone(),
        tile: provider.tile.clone(),
        color: provider.color.clone(),
        plan,
        updated_at,
        windows: if installed { windows } else { Vec::new() },
        money: if installed { money } else { Vec::new() },
        issue: if installed { issue } else { issue },
        stale: installed && stale,
        installed,
    }
}

fn window_rank(key: &str) -> (u8, String) {
    let rank = match key {
        "five_hour" | "5h" => 0,
        "seven_day" | "weekly" => 1,
        _ => 2,
    };
    (rank, key.to_string())
}

fn is_spend(key: &str, value: &Value) -> bool {
    let span = value.get("span").and_then(|v| v.as_str()).unwrap_or(key);
    span == "spend_limit" || key == "spend_limit"
}

fn window_row(key: &str, value: &Value, now: DateTime<Utc>) -> Option<WindowReading> {
    let used = used_fraction(value)?;
    let resets_at = resets_at(value);
    if let Some(at) = resets_at.as_deref() {
        if let Some(when) = parse_time(at) {
            if when <= now {
                return None;
            }
        }
    }
    Some(WindowReading {
        id: key.to_string(),
        label: window_label(key, value),
        used,
        resets_at,
    })
}

fn window_label(key: &str, value: &Value) -> String {
    let span = value.get("span").and_then(|v| v.as_str()).unwrap_or(key);
    let base = match span {
        "five_hour" | "5h" => "5 h window",
        "seven_day" | "weekly" => "Week",
        "spend_limit" => "Spend limit",
        other => other,
    };
    match value.get("group").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        Some(group) => format!("{group} · {base}"),
        None => base.to_string(),
    }
}

fn used_fraction(value: &Value) -> Option<f64> {
    let number = if let Some(used) = value.get("used").and_then(|v| v.as_f64()) {
        if used > 1.0 && used <= 100.0 {
            used / 100.0
        } else {
            used
        }
    } else if let Some(percent) = value
        .get("usedPercent")
        .or_else(|| value.get("used_percent"))
        .and_then(|v| v.as_f64())
    {
        percent / 100.0
    } else if let Some(remaining) = value.get("remaining_fraction").and_then(|v| v.as_f64()) {
        1.0 - remaining
    } else {
        return None;
    };
    Some(number.clamp(0.0, 1.0))
}

fn resets_at(value: &Value) -> Option<String> {
    value
        .get("resetsAt")
        .or_else(|| value.get("resets_at"))
        .and_then(|v| match v {
            Value::String(text) if !text.is_empty() => Some(text.clone()),
            Value::Number(number) => number.as_i64().map(|epoch| {
                let millis = if epoch > 1_000_000_000_000 { epoch } else { epoch * 1000 };
                DateTime::<Utc>::from_timestamp_millis(millis)
                    .map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                    .unwrap_or_default()
            }),
            _ => None,
        })
        .filter(|text| !text.is_empty())
}

fn money_row(value: &Value, id: &str) -> Option<MoneyReading> {
    let currency = value.get("currency").and_then(|v| v.as_str()).filter(|s| !s.is_empty())?;
    let spent = value.get("spent").and_then(|v| v.as_f64());
    let limit = value.get("limit").and_then(|v| v.as_f64());
    let balance = value.get("balance").and_then(|v| v.as_f64());
    if spent.is_none() && limit.is_none() && balance.is_none() {
        return None;
    }
    if spent.is_some() && limit.is_none() && balance.is_none() {
        return None;
    }
    let label = value
        .get("label")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(if balance.is_some() && limit.is_none() { "Credits" } else { "Extra usage" })
        .to_string();
    Some(MoneyReading {
        id: value.get("id").and_then(|v| v.as_str()).unwrap_or(id).to_string(),
        label,
        currency: currency.to_string(),
        spent,
        limit,
        balance,
        resets_at: resets_at(value),
    })
}

fn issue_from(status: Option<&Value>) -> Option<Issue> {
    let status = status?;
    if status.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    // A missing status object is not an error. An object without `ok: true` is.
    if !status.is_object() {
        return None;
    }
    let reason = status.get("reason").and_then(|v| v.as_str()).unwrap_or("failed");
    let detail = status
        .get("detail")
        .and_then(|v| v.as_str())
        .map(first_line)
        .filter(|s| !s.is_empty());
    let code = match reason {
        "not-installed" | "no-terminal" => "not-installed",
        "no-subscription" => "no-subscription",
        "timeout" => "timeout",
        "no-login" => "not-logged-in",
        _ => "message",
    };
    let detail = if code == "message" {
        detail.or_else(|| Some(reason.to_string()))
    } else {
        None
    };
    Some(Issue {
        code: code.to_string(),
        detail,
    })
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().chars().take(120).collect()
}

fn parse_time(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

fn status_is_older(status_at: Option<&str>, updated_at: Option<&str>) -> bool {
    match (status_at.and_then(parse_time), updated_at.and_then(parse_time)) {
        (Some(status), Some(updated)) => status < updated,
        _ => false,
    }
}

/// Tiny one-shot HTTP server for tests. Speaks just enough HTTP for the client.
#[cfg(test)]
pub struct TestServer {
    port: u16,
    shutdown: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(test)]
impl TestServer {
    pub fn spawn(handler: impl Fn(&str, &str, &str) -> (u16, String) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let port = listener.local_addr().expect("port").port();
        let shutdown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = shutdown.clone();
        listener.set_nonblocking(true).ok();
        std::thread::spawn(move || {
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        if let Some(raw) = read_http(&mut stream) {
                            let (status, body) = handler(&raw.method, &raw.path, &raw.raw);
                            let header = format!(
                                "HTTP/1.1 {status} OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(header.as_bytes());
                            let _ = stream.write_all(body.as_bytes());
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self { port, shutdown }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

#[cfg(test)]
impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
struct RawRequest {
    method: String,
    path: String,
    raw: String,
}

#[cfg(test)]
fn read_http(stream: &mut TcpStream) -> Option<RawRequest> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    let header_end = buf.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
                    let header = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let length = header
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            if name.eq_ignore_ascii_case("content-length") {
                                value.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + length {
                        match stream.read(&mut tmp) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                        }
                    }
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if buf.is_empty() {
        return None;
    }
    let raw = String::from_utf8_lossy(&buf).to_string();
    let first = raw.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    Some(RawRequest { method, path, raw })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn provider(id: &str) -> ProviderConfig {
        ProviderConfig {
            id: id.to_string(),
            name: id.to_string(),
            tile: "XX".into(),
            color: "1, 2, 3".into(),
            reader: "builtin:claude-code".into(),
            command: None,
            timeout_seconds: 30,
            start_counter_args: None,
            links: serde_json::Map::new(),
            map: None,
            setup: None,
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).unwrap()
    }

    #[test]
    fn maps_windows_money_and_drops_model_ids() {
        let limits = json!({
            "claude-code": {
                "updatedAt": "2026-01-01T10:00:00Z",
                "plan": "Max",
                "model": "drop-me",
                "windows": {
                    "seven_day": { "used": 0.41, "resetsAt": "2026-01-04T16:00:00Z" },
                    "five_hour": { "used": 62, "resetsAt": "2026-01-01T12:14:00Z" },
                    "spend_limit": { "used": 0.38, "currency": "USD", "spent": 7.6, "limit": 20, "resetsAt": "2026-02-01T00:00:00Z" }
                }
            }
        });
        let mapped = map_limits(&limits, &json!({}), &[provider("claude-code")], &["claude-code".into()], now());
        let row = &mapped[0];
        assert_eq!(row.plan.as_deref(), Some("Max"));
        assert_eq!(row.windows.len(), 2);
        assert_eq!(row.windows[0].id, "five_hour");
        assert!((row.windows[0].used - 0.62).abs() < 0.001);
        assert_eq!(row.money.len(), 1);
        assert_eq!(row.money[0].spent, Some(7.6));
        let dumped = serde_json::to_string(row).unwrap();
        assert!(!dumped.contains("drop-me"));
    }

    #[test]
    fn a_spend_window_without_amounts_stays_a_percent_window() {
        let limits = json!({
            "claude-code": {
                "updatedAt": "2026-01-01T10:00:00Z",
                "windows": { "spend_limit": { "used": 0.25, "resetsAt": "2026-02-01T00:00:00Z" } }
            }
        });
        let row = &map_limits(&limits, &json!({}), &[provider("claude-code")], &["claude-code".into()], now())[0];
        assert!(row.money.is_empty());
        assert_eq!(row.windows[0].label, "Spend limit");
    }

    #[test]
    fn a_failed_refresh_keeps_newer_values_without_the_old_error() {
        let limits = json!({
            "claude-code": {
                "updatedAt": "2026-01-01T10:00:00Z",
                "windows": { "five_hour": { "used": 0.2, "resetsAt": "2026-01-01T12:00:00Z" } }
            }
        });
        let status = json!({
            "claude-code": { "at": "2026-01-01T09:00:00Z", "ok": false, "reason": "timeout" }
        });
        let row = &map_limits(&limits, &status, &[provider("claude-code")], &["claude-code".into()], now())[0];
        assert!(row.issue.is_none());
        assert!(!row.stale);
        assert_eq!(row.windows.len(), 1);
    }

    #[test]
    fn a_newer_failure_keeps_the_last_good_windows() {
        let limits = json!({
            "claude-code": {
                "updatedAt": "2026-01-01T09:00:00Z",
                "windows": { "five_hour": { "used": 0.2, "resetsAt": "2026-01-01T12:00:00Z" } }
            }
        });
        let status = json!({
            "claude-code": { "at": "2026-01-01T10:00:00Z", "ok": false, "reason": "timeout" }
        });
        let row = &map_limits(&limits, &status, &[provider("claude-code")], &["claude-code".into()], now())[0];
        assert_eq!(row.issue.as_ref().map(|i| i.code.as_str()), Some("timeout"));
        assert!(row.stale);
        assert_eq!(row.windows.len(), 1);
    }

    #[test]
    fn not_installed_is_hidden_and_no_subscription_is_an_issue() {
        let status = json!({
            "claude-code": { "at": "2026-01-01T10:00:00Z", "ok": false, "reason": "not-installed" },
            "codex": { "at": "2026-01-01T10:00:00Z", "ok": false, "reason": "no-subscription" }
        });
        let providers = vec![provider("claude-code"), provider("codex")];
        let order = vec!["claude-code".into(), "codex".into()];
        let rows = map_limits(&json!({}), &status, &providers, &order, now());
        assert!(!rows[0].installed);
        assert_eq!(rows[1].issue.as_ref().map(|i| i.code.as_str()), Some("no-subscription"));
    }

    #[test]
    fn prefer_stable_when_both_answer_and_fall_back_when_it_does_not() {
        let stable = Instance { port: 1, instance: "stable".into(), label: "STABLE".into(), token: None };
        let testing = Instance { port: 2, instance: "testing".into(), label: "TESTING".into(), token: None };
        assert_eq!(choose_instance(&[stable.clone(), testing.clone()], "stable").unwrap().port, 1);
        assert_eq!(choose_instance(&[testing.clone()], "stable").unwrap().port, 2);
        assert_eq!(choose_instance(&[stable.clone(), testing.clone()], "any").unwrap().port, 1);
    }

    #[test]
    fn debug_output_does_not_contain_the_token() {
        let instance = Instance {
            port: 7700,
            instance: "stable".into(),
            label: "STABLE".into(),
            token: Some("bridge-test-token".into()),
        };
        let text = format!("{instance:?}");
        assert!(!text.contains("bridge-test-token"));
        assert!(text.contains("redacted"));
    }

    #[test]
    fn probe_read_and_refresh_against_a_local_server() {
        let server = TestServer::spawn(|method, path, raw| {
            let body = match (method, path) {
                ("GET", "/api/instance") => {
                    r#"{"instance":"stable","label":"STABLE","token":"bridge-test-token"}"#.to_string()
                }
                ("GET", "/api/limits") => {
                    r#"{"claude-code":{"updatedAt":"2026-01-01T10:00:00Z","plan":"Max","windows":{"five_hour":{"used":0.5,"resetsAt":"2026-01-01T12:00:00Z"}}}}"#.to_string()
                }
                ("GET", "/api/limits-status") => "{}".to_string(),
                ("POST", "/api/limits-refresh") => {
                    assert!(raw.to_ascii_lowercase().contains("x-aos-token: bridge-test-token") || raw.contains("x-aos-token: bridge-test-token"));
                    assert!(raw.contains("claude-code"));
                    r#"{"ok":true}"#.to_string()
                }
                _ => return (404, r#"{"error":"not found"}"#.to_string()),
            };
            (200, body)
        });
        let found = probe(&[server.port()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label, "STABLE");
        assert!(found[0].has_token());
        let (limits, _) = read_limits(&found[0]).unwrap();
        assert!(limits.get("claude-code").is_some());
        refresh_provider(&found[0], "claude-code").unwrap();
    }

    #[test]
    fn a_closed_port_is_not_an_instance() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert!(probe(&[port]).is_empty());
    }

    #[test]
    fn redaction_strips_the_bridge_token() {
        let line = "sent x-aos-token: bridge-test-token to refresh";
        assert_eq!(crate::model::redact(line), "sent x-aos-token: redacted to refresh");
    }
}
