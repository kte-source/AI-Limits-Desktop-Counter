//! Pure parsers. Fixtures are invented or copied from the documented shapes, never from a real account.

use chrono::{DateTime, Datelike, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::Value;

use crate::model::{Issue, MoneyReading, WindowReading};

use super::run::Converse;

#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub plan: Option<String>,
    pub windows: Vec<WindowReading>,
    pub money: Vec<MoneyReading>,
    pub issue: Option<Issue>,
    pub hold: bool,
    pub installed: bool,
}

impl Parsed {
    pub fn empty() -> Self {
        Self {
            plan: None,
            windows: Vec::new(),
            money: Vec::new(),
            issue: None,
            hold: false,
            installed: true,
        }
    }

    pub fn issue(code: &str, detail: Option<String>, hold: bool) -> Self {
        Self {
            plan: None,
            windows: Vec::new(),
            money: Vec::new(),
            issue: Some(Issue {
                code: code.into(),
                detail,
            }),
            hold,
            installed: code != "not-installed",
        }
    }
}

pub fn parse_claude(stdout: &str, now: DateTime<Utc>) -> Parsed {
    let text = claude_text(stdout);
    if text.to_ascii_lowercase().contains("estimated cost") && !text.contains("% used") {
        return Parsed::issue("no-subscription", None, true);
    }
    let mut windows = Vec::new();
    let mut unread = None;
    for line in text.lines() {
        let Some((label, used, reset)) = usage_line(line.trim()) else {
            continue;
        };
        let (id, shown) = claude_window(&label);
        let resets_at = reset.as_deref().and_then(|text| parse_reset(text, now));
        if resets_at.is_none() && unread.is_none() {
            unread = reset;
        }
        windows.push(WindowReading {
            id,
            label: shown,
            used,
            resets_at,
        });
    }
    if windows.is_empty() {
        let detail = text
            .lines()
            .find(|line| !line.trim().is_empty())
            .map(|line| short(line));
        return Parsed::issue("message", detail, false);
    }
    Parsed {
        windows,
        // The percentages are good, but a countdown must not disappear without a word.
        issue: unread.map(|text| Issue {
            code: "message".into(),
            detail: Some(short(&format!("unknown reset time: {text}"))),
        }),
        ..Parsed::empty()
    }
}

fn claude_text(stdout: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(stdout.trim()) {
        if let Some(result) = value.get("result").and_then(Value::as_str) {
            return result.to_string();
        }
    }
    stdout.to_string()
}

fn usage_line(line: &str) -> Option<(String, f64, Option<String>)> {
    let (label, rest) = line.split_once(':')?;
    let rest = rest.trim();
    let (num, after) = rest.split_once("% used")?;
    let used = (num.trim().parse::<f64>().ok()? / 100.0).clamp(0.0, 1.0);
    // Other parts may stand before the reset: `· 1h 5m of 5h · resets …`, `· day 3 of 7 · …`.
    let reset = after
        .split('·')
        .map(str::trim)
        .find(|part| part.to_ascii_lowercase().starts_with("reset"))
        .map(|part| part.strip_prefix("resets").unwrap_or(part).trim())
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    Some((label.trim().to_string(), used, reset))
}

fn claude_window(label: &str) -> (String, String) {
    let lower = label.to_ascii_lowercase();
    if lower == "current session" {
        return ("five_hour".into(), "5 h window".into());
    }
    if lower.starts_with("current week") {
        if let Some(family) = family(label) {
            let id = format!("week-{}", slug(&family));
            return (id, format!("Week · {family}"));
        }
        return ("seven_day".into(), "Week".into());
    }
    (slug(label), label.to_string())
}

fn family(label: &str) -> Option<String> {
    let start = label.find('(')?;
    let end = label.rfind(')')?;
    if end <= start {
        return None;
    }
    let inner = label[start + 1..end].trim();
    if inner.eq_ignore_ascii_case("all models") || inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

/// The reset text of `/usage`. The CLI builds it with the runtime's own date formatting, so
/// the wording differs between versions and systems: `Jan 1, 3:20am (Zone)`,
/// `Jan 1 at 3:20am (Zone)`, `Jan 1, 2027, 3:20am (Zone)`, `3:20am (Zone)`.
pub fn parse_reset(text: &str, now: DateTime<Utc>) -> Option<String> {
    let (when, zone) = text.rsplit_once('(')?;
    let tz: Tz = zone.trim().trim_end_matches(')').trim().parse().ok()?;
    // `split_whitespace` also splits on the narrow no-break space some systems put before am/pm.
    let words = when.replace(',', " ").to_ascii_lowercase();
    let mut words: Vec<&str> = words.split_whitespace().filter(|word| *word != "at").collect();
    let suffix = match words.last() {
        Some(&"am") | Some(&"pm") => words.pop()?,
        _ => "",
    };
    let (hour, minute) = clock(&format!("{}{suffix}", words.pop()?))?;
    let local = now.with_timezone(&tz);
    let utc = match words[..] {
        // A time alone is the next time the clock shows it.
        [] => [local.date_naive(), local.date_naive().succ_opt()?]
            .into_iter()
            .filter_map(|day| zoned(tz, day.year(), day.month(), day.day(), hour, minute))
            .find(|time| *time > now)?,
        // Without a year it is the nearest such date: a reset that has just passed must not
        // turn into one a year away.
        [month, day] => {
            let (month, day) = (month_number(month)?, day.parse().ok()?);
            (local.year() - 1..=local.year() + 1)
                .filter_map(|year| zoned(tz, year, month, day, hour, minute))
                .min_by_key(|time| (*time - now).num_seconds().abs())?
        }
        [month, day, year] => zoned(
            tz,
            year.parse().ok()?,
            month_number(month)?,
            day.parse().ok()?,
            hour,
            minute,
        )?,
        _ => return None,
    };
    Some(utc.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn zoned(tz: Tz, year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Option<DateTime<Utc>> {
    tz.with_ymd_and_hms(year, month, day, hour, minute, 0)
        .earliest()
        .map(|local| local.with_timezone(&Utc))
}

fn clock(text: &str) -> Option<(u32, u32)> {
    let lower = text.to_ascii_lowercase();
    let (body, pm, am) = if let Some(rest) = lower.strip_suffix("pm") {
        (rest.trim(), true, false)
    } else if let Some(rest) = lower.strip_suffix("am") {
        (rest.trim(), false, true)
    } else {
        (lower.as_str(), false, false)
    };
    let (hour, minute) = match body.split_once(':') {
        Some((hour, minute)) => (hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?),
        None => (body.parse::<u32>().ok()?, 0),
    };
    let hour = if pm && hour < 12 {
        hour + 12
    } else if am && hour == 12 {
        0
    } else {
        hour
    };
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn month_number(name: &str) -> Option<u32> {
    Some(match &name.to_ascii_lowercase()[..] {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    })
}

pub struct CodexState {
    phase: u8,
    pub parsed: Parsed,
}

impl CodexState {
    pub fn new() -> Self {
        Self {
            phase: 0,
            parsed: Parsed::empty(),
        }
    }

    pub fn on_line(&mut self, line: Option<&str>) -> Converse {
        if self.phase == 0 {
            self.phase = 1;
            return Converse::Send(vec![
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"ai-limits-desktop-counter","version":"1"}}}"#.into(),
            ]);
        }
        let Some(line) = line else {
            return Converse::Wait;
        };
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Converse::Wait;
        };
        // Requests and notifications from the server carry `method`; only answers count.
        if value.get("method").is_some() {
            return Converse::Wait;
        }
        if self.phase == 1 && value.get("id").and_then(Value::as_i64) == Some(1) {
            if let Some(message) = rpc_error(&value) {
                self.parsed = login_or_message(&message);
                return Converse::Done;
            }
            self.phase = 2;
            return Converse::Send(vec![
                r#"{"jsonrpc":"2.0","method":"initialized"}"#.into(),
                r#"{"jsonrpc":"2.0","id":2,"method":"account/rateLimits/read","params":{}}"#.into(),
            ]);
        }
        if self.phase == 2 && value.get("id").and_then(Value::as_i64) == Some(2) {
            if let Some(message) = rpc_error(&value) {
                self.parsed = login_or_message(&message);
            } else {
                self.parsed = parse_codex(value.get("result").unwrap_or(&value));
            }
            return Converse::Done;
        }
        Converse::Wait
    }
}

pub fn parse_codex(value: &Value) -> Parsed {
    let limits = value.pointer("/rateLimits").unwrap_or(value);
    let mut windows = Vec::new();
    if let Some(window) = codex_window(limits.get("primary"), "five_hour", "5 h window") {
        windows.push(window);
    }
    if let Some(window) = codex_window(limits.get("secondary"), "seven_day", "Week") {
        windows.push(window);
    }
    if windows.is_empty() {
        return Parsed::issue("message", Some("rate limits were missing".into()), false);
    }
    let plan = limits
        .get("planType")
        .and_then(Value::as_str)
        .map(title_word);
    let money = codex_money(limits.get("credits"));
    Parsed {
        plan,
        windows,
        money,
        ..Parsed::empty()
    }
}

fn codex_window(value: Option<&Value>, id: &str, fallback: &str) -> Option<WindowReading> {
    let value = value?;
    let used = value.get("usedPercent").and_then(Value::as_f64)? / 100.0;
    let minutes = value.get("windowDurationMins").and_then(Value::as_i64);
    let (id, label) = match minutes {
        Some(300) => ("five_hour".into(), "5 h window".into()),
        Some(10080) => ("seven_day".into(), "Week".into()),
        Some(other) => (format!("m{other}"), format!("{other} min window")),
        None => (id.into(), fallback.into()),
    };
    let resets_at = value
        .get("resetsAt")
        .and_then(Value::as_i64)
        .and_then(epoch_iso);
    Some(WindowReading {
        id,
        label,
        used: used.clamp(0.0, 1.0),
        resets_at,
    })
}

fn codex_money(credits: Option<&Value>) -> Vec<MoneyReading> {
    let Some(credits) = credits else {
        return Vec::new();
    };
    let Some(currency) = credits.get("currency").and_then(Value::as_str) else {
        return Vec::new();
    };
    let balance = credits.get("balance").and_then(Value::as_f64);
    let spent = credits.get("spent").and_then(Value::as_f64);
    let limit = credits.get("limit").and_then(Value::as_f64);
    if balance.is_none() && (spent.is_none() || limit.is_none()) {
        return Vec::new();
    }
    vec![MoneyReading {
        id: "credits".into(),
        label: "Credits".into(),
        currency: currency.to_string(),
        spent,
        limit,
        balance,
        resets_at: None,
    }]
}

pub struct GrokState {
    phase: u8,
    pub parsed: Parsed,
    now: DateTime<Utc>,
}

impl GrokState {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self {
            phase: 0,
            parsed: Parsed::empty(),
            now,
        }
    }

    pub fn on_line(&mut self, line: Option<&str>) -> Converse {
        if self.phase == 0 {
            self.phase = 1;
            return Converse::Send(vec![
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{"fs":{"readTextFile":false,"writeTextFile":false},"terminal":false}}}"#.into(),
            ]);
        }
        let Some(line) = line else {
            return Converse::Wait;
        };
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Converse::Wait;
        };
        // Requests and notifications from the server carry `method`; only answers count.
        if value.get("method").is_some() {
            return Converse::Wait;
        }
        let id = value.get("id").and_then(Value::as_i64);
        if self.phase == 1 && id == Some(1) {
            if let Some(message) = rpc_error(&value) {
                self.parsed = login_or_message(&format!("initialize: {message}"));
                return Converse::Done;
            }
            self.phase = 2;
            // `authenticate` reuses the CLI's own login; it needs the method id from the
            // `initialize` answer (`grok.com` when offered), as AgenticOS does.
            let methods: Vec<String> = value
                .pointer("/result/authMethods")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|item| item.get("id").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let method = if methods.iter().any(|item| item == "grok.com") {
                "grok.com".to_string()
            } else {
                methods.first().cloned().unwrap_or_else(|| "grok.com".into())
            };
            let request = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "authenticate",
                "params": { "methodId": method },
            });
            return Converse::Send(vec![request.to_string()]);
        }
        if self.phase == 2 && id == Some(2) {
            // Newer Grok CLIs have no `authenticate` (JSON-RPC -32601, "Method not found"):
            // they use their stored login for `_x.ai/billing` directly, so go on to it.
            if let Some(message) = rpc_error(&value) {
                if rpc_code(&value) != Some(-32601) {
                    self.parsed = login_or_message(&format!("authenticate: {message}"));
                    return Converse::Done;
                }
            }
            self.phase = 3;
            return Converse::Send(vec![
                r#"{"jsonrpc":"2.0","id":3,"method":"_x.ai/billing","params":{}}"#.into(),
            ]);
        }
        if self.phase == 3 && id == Some(3) {
            if let Some(message) = rpc_error(&value) {
                self.parsed = if rpc_code(&value) == Some(-32601) {
                    Parsed::issue(
                        "message",
                        Some("this grok version has no _x.ai/billing; update the Grok CLI".into()),
                        false,
                    )
                } else {
                    login_or_message(&format!("_x.ai/billing: {message}"))
                };
            } else {
                self.parsed = parse_grok(value.get("result").unwrap_or(&value), self.now);
            }
            return Converse::Done;
        }
        Converse::Wait
    }
}

pub fn parse_grok(value: &Value, now: DateTime<Utc>) -> Parsed {
    let plan = [
        "subscription_tier_display",
        "subscription_tier",
        "plan_type",
    ]
    .iter()
    .find_map(|key| value.get(*key).and_then(Value::as_str))
    .map(str::to_string);
    if let Some(windows) = grok_windows(value) {
        return Parsed {
            plan,
            windows,
            ..Parsed::empty()
        };
    }
    if let Some(windows) = grok_rate_limits(value) {
        return Parsed {
            plan,
            windows,
            ..Parsed::empty()
        };
    }
    if let Some(window) = grok_credit(value, now) {
        return Parsed {
            plan,
            windows: vec![window],
            ..Parsed::empty()
        };
    }
    Parsed::issue(
        "message",
        Some("billing payload had no windows".into()),
        false,
    )
}

fn grok_windows(value: &Value) -> Option<Vec<WindowReading>> {
    let list = value
        .pointer("/subscriptionUsage/windows")
        .or_else(|| value.pointer("/windows"))?;
    let list = list.as_array()?;
    let mut windows = Vec::new();
    for item in list {
        let used = item
            .get("usedPercent")
            .or_else(|| item.get("used_percent"))
            .and_then(Value::as_f64)?;
        let id = item.get("id").and_then(Value::as_str).unwrap_or("");
        let (id, label) = if id.eq_ignore_ascii_case("5h") {
            ("five_hour".into(), "5 h window".into())
        } else {
            ("seven_day".into(), "Week".into())
        };
        let resets_at = item
            .get("resetsAt")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.get("resetsAt")
                    .and_then(Value::as_i64)
                    .and_then(epoch_iso)
            });
        windows.push(WindowReading {
            id,
            label,
            used: (used / 100.0).clamp(0.0, 1.0),
            resets_at,
        });
    }
    (!windows.is_empty()).then_some(windows)
}

fn grok_rate_limits(value: &Value) -> Option<Vec<WindowReading>> {
    let limits = value.get("rate_limits")?;
    let mut windows = Vec::new();
    let pairs: [(&[&str], &str, &str); 2] = [
        (&["five_hour", "primary"], "five_hour", "5 h window"),
        (&["seven_day", "secondary", "weekly"], "seven_day", "Week"),
    ];
    for (keys, id, label) in pairs {
        if let Some(item) = keys.iter().find_map(|key| limits.get(*key)) {
            if let Some(window) = percent_window(item, id, label) {
                windows.push(window);
            }
        }
    }
    (!windows.is_empty()).then_some(windows)
}

fn percent_window(item: &Value, id: &str, label: &str) -> Option<WindowReading> {
    let used = item
        .get("usedPercent")
        .or_else(|| item.get("used_percent"))
        .and_then(Value::as_f64)?;
    let resets_at = item
        .get("resetsAt")
        .and_then(Value::as_str)
        .map(str::to_string);
    Some(WindowReading {
        id: id.into(),
        label: label.into(),
        used: (used / 100.0).clamp(0.0, 1.0),
        resets_at,
    })
}

fn grok_credit(value: &Value, now: DateTime<Utc>) -> Option<WindowReading> {
    // The `_x.ai/billing` credits answer, read the way AgenticOS reads it: the fields may sit
    // under `config`, and proto3 leaves out a zero `creditUsagePercent`.
    let inner = value.get("config").filter(|item| item.is_object()).unwrap_or(value);
    let period = value
        .get("currentPeriod")
        .or_else(|| inner.get("currentPeriod"))
        .or_else(|| value.get("billingCycle"))
        .or_else(|| inner.get("billingCycle"));
    let time = |item: Option<&Value>| -> Option<DateTime<Utc>> {
        let item = item?;
        if let Some(text) = item.as_str() {
            return DateTime::parse_from_rfc3339(text)
                .ok()
                .map(|time| time.with_timezone(&Utc));
        }
        let number = item.as_i64()?;
        let seconds = if number > 1_000_000_000_000 { number / 1000 } else { number };
        DateTime::from_timestamp(seconds, 0)
    };
    let pick = |keys: &[&str]| -> Option<DateTime<Utc>> {
        keys.iter().find_map(|key| {
            time(period.and_then(|item| item.get(*key)))
                .or_else(|| time(inner.get(*key)))
                .or_else(|| time(value.get(*key)))
        })
    };
    let start = pick(&["start", "billingPeriodStart"]);
    let end = pick(&["end", "billingPeriodEnd"]);
    let number = |item: Option<&Value>| item.and_then(Value::as_f64);
    let mut percent = number(inner.get("creditUsagePercent"))
        .or_else(|| number(value.get("creditUsagePercent")))
        .or_else(|| number(inner.get("usedPercent")))
        .or_else(|| number(value.get("usedPercent")));
    if percent.is_none() {
        let used = number(inner.pointer("/onDemandUsed/val"));
        let cap = number(inner.pointer("/onDemandCap/val"));
        let total = number(value.pointer("/usage/totalUsed/val"));
        let monthly = number(value.pointer("/monthlyLimit/val"));
        if let (Some(used), Some(cap)) = (used, cap) {
            if cap > 0.0 {
                percent = Some(used / cap * 100.0);
            }
        }
        if percent.is_none() {
            if let (Some(total), Some(monthly)) = (total, monthly) {
                if monthly > 0.0 {
                    let included = number(value.pointer("/usage/includedUsed/val")).unwrap_or(total);
                    percent = Some(included / monthly * 100.0);
                }
            }
        }
        let active = period
            .and_then(|item| item.get("active"))
            .and_then(Value::as_bool)
            != Some(false);
        if percent.is_none() {
            if let (Some(start), Some(end)) = (start, end) {
                if active && start <= now && now < end {
                    percent = Some(0.0);
                }
            }
        }
    }
    let percent = percent.filter(|item| item.is_finite() && *item >= 0.0)?;
    if end.is_some_and(|end| end <= now) {
        return None;
    }
    Some(WindowReading {
        id: "seven_day".into(),
        label: "Week".into(),
        used: (percent / 100.0).clamp(0.0, 1.0),
        resets_at: end.map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    })
}

fn span_rank(window: &str) -> u8 {
    match window.to_ascii_lowercase().as_str() {
        "5h" | "five_hour" => 0,
        "daily" | "1d" => 1,
        "weekly" | "7d" | "seven_day" => 2,
        _ => 3,
    }
}

pub fn parse_antigravity(stdout: &str) -> Parsed {
    let Some(value) = extract_json(stdout) else {
        return Parsed::issue("message", Some(short(stdout)), false);
    };
    if value
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|status| status != "SUCCESS")
    {
        return Parsed::issue("message", Some(short(stdout)), false);
    }
    let Some(groups) = value
        .pointer("/command/data/groups")
        .or_else(|| value.pointer("/data/groups"))
        .and_then(Value::as_array)
    else {
        return Parsed::issue("message", Some("usage groups were missing".into()), false);
    };
    let mut windows = Vec::new();
    for group in groups {
        let group_name = group.get("name").and_then(Value::as_str).unwrap_or("Group");
        let Some(buckets) = group.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        let mut extras = Vec::new();
        for bucket in buckets {
            let id = bucket.get("id").and_then(Value::as_str).unwrap_or("");
            let remaining = bucket.get("remaining_fraction").and_then(Value::as_f64);
            let Some(remaining) = remaining else { continue };
            let used = (1.0 - remaining).clamp(0.0, 1.0);
            let resets_at = bucket
                .get("reset_time")
                .and_then(Value::as_str)
                .map(str::to_string);
            let window = bucket.get("window").and_then(Value::as_str).unwrap_or("");
            if id == "gemini-5h" || window == "5h" && id.ends_with("5h") {
                windows.push(WindowReading {
                    id: "five_hour".into(),
                    label: "5 h window".into(),
                    used,
                    resets_at,
                });
            } else if id == "gemini-weekly"
                || (window == "weekly" && id.ends_with("weekly") && id.starts_with("gemini"))
            {
                windows.push(WindowReading {
                    id: "seven_day".into(),
                    label: "Week".into(),
                    used,
                    resets_at,
                });
            } else {
                extras.push((window.to_string(), used, resets_at));
            }
        }
        // Shortest window first in every group, like the main 5 h / Week pair.
        extras.sort_by_key(|(window, _, _)| span_rank(window));
        for (index, (window, used, resets_at)) in extras.iter().enumerate() {
            let label = if extras.len() == 1 || window.is_empty() {
                group_name.to_string()
            } else {
                format!("{group_name} · {window}")
            };
            let id = if extras.len() == 1 {
                slug(group_name)
            } else {
                format!("{}-{}", slug(group_name), index + 1)
            };
            windows.push(WindowReading {
                id,
                label,
                used: *used,
                resets_at: resets_at.clone(),
            });
        }
    }
    // The CLI lists the weekly bucket first; every provider shows 5 h before Week.
    windows.sort_by_key(|window| match window.id.as_str() {
        "five_hour" => 0,
        "seven_day" => 1,
        _ => 2,
    });
    if windows.is_empty() {
        return Parsed::issue("message", Some("usage groups were empty".into()), false);
    }
    Parsed {
        windows,
        ..Parsed::empty()
    }
}

pub fn parse_mapped(stdout: &str, map: &Value) -> Parsed {
    let Some(value) = extract_json(stdout) else {
        return Parsed::issue("message", Some(short(stdout)), false);
    };
    let plan = map
        .get("plan")
        .and_then(Value::as_str)
        .and_then(|pointer| pointed(&value, pointer))
        .and_then(|item| item.as_str())
        .map(str::to_string);
    let mut windows = Vec::new();
    if let Some(list) = map.get("windows").and_then(Value::as_array) {
        for item in list {
            let Some(used) = mapped_used(&value, item) else {
                continue;
            };
            windows.push(WindowReading {
                id: item
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("window")
                    .to_string(),
                label: item
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("Window")
                    .to_string(),
                used,
                resets_at: mapped_reset(&value, item),
            });
        }
    }
    let mut money = Vec::new();
    if let Some(list) = map.get("money").and_then(Value::as_array) {
        for item in list {
            if let Some(row) = mapped_money(&value, item) {
                money.push(row);
            }
        }
    }
    if windows.is_empty() && money.is_empty() {
        return Parsed::issue(
            "message",
            Some("the command map matched nothing".into()),
            false,
        );
    }
    Parsed {
        plan,
        windows,
        money,
        ..Parsed::empty()
    }
}

fn mapped_used(value: &Value, item: &Value) -> Option<f64> {
    if let Some(pointer) = item.get("usedPercent").and_then(Value::as_str) {
        return pointed(value, pointer)
            .and_then(Value::as_f64)
            .map(|number| (number / 100.0).clamp(0.0, 1.0));
    }
    if let Some(pointer) = item.get("usedFraction").and_then(Value::as_str) {
        return pointed(value, pointer)
            .and_then(Value::as_f64)
            .map(|number| number.clamp(0.0, 1.0));
    }
    if let Some(pointer) = item.get("remainingFraction").and_then(Value::as_str) {
        return pointed(value, pointer)
            .and_then(Value::as_f64)
            .map(|number| (1.0 - number).clamp(0.0, 1.0));
    }
    None
}

fn mapped_reset(value: &Value, item: &Value) -> Option<String> {
    let pointer = item.get("resetsAt").and_then(Value::as_str)?;
    let raw = pointed(value, pointer)?;
    if let Some(text) = raw.as_str() {
        if DateTime::parse_from_rfc3339(text).is_ok() {
            return Some(text.to_string());
        }
        if let Ok(number) = text.parse::<i64>() {
            return epoch_with_unit(number, item);
        }
        return None;
    }
    raw.as_i64()
        .and_then(|number| epoch_with_unit(number, item))
}

fn epoch_with_unit(number: i64, item: &Value) -> Option<String> {
    let millis = item.get("resetsAtUnit").and_then(Value::as_str) == Some("ms");
    let seconds = if millis { number / 1000 } else { number };
    epoch_iso(seconds)
}

fn mapped_money(value: &Value, item: &Value) -> Option<MoneyReading> {
    let currency = literal_or_pointer(value, item.get("currency")?)?;
    let number = |key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .and_then(|pointer| pointed(value, pointer))
            .and_then(Value::as_f64)
    };
    let spent = number("spent");
    let limit = number("limit");
    let balance = number("balance");
    if balance.is_none() && (spent.is_none() || limit.is_none()) {
        return None;
    }
    Some(MoneyReading {
        id: item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("money")
            .to_string(),
        label: item
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or("Money")
            .to_string(),
        currency,
        spent,
        limit,
        balance,
        resets_at: item
            .get("resetsAt")
            .and_then(Value::as_str)
            .and_then(|pointer| pointed(value, pointer))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn literal_or_pointer(value: &Value, spec: &Value) -> Option<String> {
    let text = spec.as_str()?;
    if text.starts_with('/') {
        pointed(value, text)
            .and_then(Value::as_str)
            .map(str::to_string)
    } else {
        Some(text.to_string())
    }
}

fn pointed<'a>(value: &'a Value, pointer: &str) -> Option<&'a Value> {
    value.pointer(pointer)
}

fn extract_json(text: &str) -> Option<Value> {
    let trim = text.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trim) {
        return Some(value);
    }
    if let (Some(start), Some(end)) = (trim.find('{'), trim.rfind('}')) {
        if let Ok(value) = serde_json::from_str::<Value>(&trim[start..=end]) {
            return Some(value);
        }
    }
    for line in text.lines() {
        if let Ok(value) = serde_json::from_str::<Value>(line.trim()) {
            return Some(value);
        }
    }
    None
}

fn rpc_code(value: &Value) -> Option<i64> {
    value.pointer("/error/code").and_then(Value::as_i64)
}

fn rpc_error(value: &Value) -> Option<String> {
    value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map(str::to_string)
}

pub fn login_or_message(message: &str) -> Parsed {
    if logged_out(message) {
        Parsed::issue("not-logged-in", None, false)
    } else {
        Parsed::issue("message", Some(short(message)), false)
    }
}

pub fn logged_out(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("not logged in")
        || lower.contains("please log in")
        || lower.contains("authentication required")
        || lower.contains("run login")
        || lower.contains("run `login`")
}

fn epoch_iso(seconds: i64) -> Option<String> {
    DateTime::from_timestamp(seconds, 0).map(|time| time.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn title_word(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(32).collect()
}

pub fn short(text: &str) -> String {
    let line = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim();
    line.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).unwrap()
    }

    #[test]
    fn claude_usage_text_becomes_the_two_windows() {
        let stdout = r#"{"type":"result","num_turns":0,"local_command":"usage","result":"You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 26% used · resets Jan 1, 3:20am (Europe/Warsaw)\nCurrent week (all models): 80% used · resets Jan 3, 10am (Europe/Warsaw)\nCurrent week (Opus): 10% used"}"#;
        let parsed = parse_claude(stdout, now());
        assert!(parsed.issue.is_none(), "{:?}", parsed.issue);
        assert_eq!(parsed.windows.len(), 3);
        assert_eq!(parsed.windows[0].id, "five_hour");
        assert!((parsed.windows[0].used - 0.26).abs() < 0.001);
        assert_eq!(
            parsed.windows[0].resets_at.as_deref(),
            Some("2026-01-01T02:20:00Z")
        );
        assert_eq!(parsed.windows[1].id, "seven_day");
        assert!((parsed.windows[1].used - 0.80).abs() < 0.001);
        assert_eq!(
            parsed.windows[1].resets_at.as_deref(),
            Some("2026-01-03T09:00:00Z")
        );
        assert_eq!(parsed.windows[2].label, "Week · Opus");
        assert!(parsed.money.is_empty());
    }

    #[test]
    fn claude_reset_times_are_read_in_every_wording() {
        let now = Utc.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap();
        for (text, expected) in [
            ("Dec 28, 3:20pm (Europe/Warsaw)", "2026-12-28T14:20:00Z"),
            ("Dec 28 at 3:20pm (Europe/Warsaw)", "2026-12-28T14:20:00Z"),
            ("Dec 28 at 3:20\u{202f}PM (Europe/Warsaw)", "2026-12-28T14:20:00Z"),
            ("3:20pm (Europe/Warsaw)", "2026-12-28T14:20:00Z"),
            ("3am (Europe/Warsaw)", "2026-12-29T02:00:00Z"),
            ("Jan 2 at 10am (Europe/Warsaw)", "2027-01-02T09:00:00Z"),
            ("Jan 2, 2027, 10am (Europe/Warsaw)", "2027-01-02T09:00:00Z"),
            ("Jan 2, 2027 at 10am (Europe/Warsaw)", "2027-01-02T09:00:00Z"),
            // Just passed: not a year away.
            ("Dec 28, 10:59am (Europe/Warsaw)", "2026-12-28T09:59:00Z"),
        ] {
            assert_eq!(parse_reset(text, now).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn claude_reset_is_found_after_the_elapsed_part() {
        let parsed = parse_claude(
            r#"{"result":"Current session: 12% used · 1h 5m of 5h · resets Jan 1, 3:20pm (Europe/Warsaw)\nCurrent week (all models): 34% used · day 3 of 7 · resets Jan 5, 10am (Europe/Warsaw)"}"#,
            now(),
        );
        assert!(parsed.issue.is_none(), "{:?}", parsed.issue);
        let resets: Vec<_> = parsed.windows.iter().map(|w| w.resets_at.as_deref()).collect();
        assert_eq!(
            resets,
            [Some("2026-01-01T14:20:00Z"), Some("2026-01-05T09:00:00Z")]
        );
    }

    #[test]
    fn an_unknown_claude_reset_time_keeps_the_percent_and_says_so() {
        let parsed = parse_claude(
            r#"{"result":"Current session: 26% used · resets someday\nCurrent week (all models): 0% used"}"#,
            now(),
        );
        assert_eq!(parsed.windows.len(), 2);
        assert!(parsed.windows[0].resets_at.is_none());
        let detail = parsed.issue.unwrap().detail.unwrap();
        assert_eq!(detail, "unknown reset time: someday");
        // No reset text at all (an unused window) is not an error.
        assert!(parse_claude("Current session: 0% used", now()).issue.is_none());
    }

    #[test]
    fn claude_cost_summary_is_no_subscription_and_is_not_retried() {
        let parsed = parse_claude(r#"{"result":"Estimated cost: $1.20"}"#, now());
        assert_eq!(parsed.issue.unwrap().code, "no-subscription");
        assert!(parsed.hold);
        assert!(parsed.windows.is_empty());
    }

    #[test]
    fn codex_rate_limits_use_the_window_length() {
        let value = json!({"rateLimits":{"limitId":"codex","primary":{"usedPercent":0,"windowDurationMins":300,"resetsAt":1767261600},"secondary":{"usedPercent":3,"windowDurationMins":10080,"resetsAt":1767700000},"planType":"plus"}});
        let parsed = parse_codex(&value);
        assert_eq!(parsed.plan.as_deref(), Some("Plus"));
        assert_eq!(parsed.windows[0].id, "five_hour");
        assert_eq!(parsed.windows[0].used, 0.0);
        assert_eq!(parsed.windows[1].id, "seven_day");
        assert!((parsed.windows[1].used - 0.03).abs() < 0.001);
        assert!(parsed.money.is_empty());
    }

    #[test]
    fn codex_credits_need_a_currency() {
        let with_currency = json!({"rateLimits":{"primary":{"usedPercent":1,"windowDurationMins":300,"resetsAt":1767261600},"credits":{"balance":42,"currency":"USD"}}});
        assert_eq!(parse_codex(&with_currency).money[0].balance, Some(42.0));
        let without = json!({"rateLimits":{"primary":{"usedPercent":1,"windowDurationMins":300,"resetsAt":1767261600},"credits":{"balance":42}}});
        assert!(parse_codex(&without).money.is_empty());
    }

    #[test]
    fn the_codex_exchange_stops_after_the_rate_limit_answer() {
        let mut state = CodexState::new();
        assert!(matches!(state.on_line(None), Converse::Send(_)));
        let step = state.on_line(Some(r#"{"id":1,"result":{}}"#));
        match step {
            Converse::Send(lines) => assert_eq!(lines.len(), 2),
            other => panic!("{other:?}"),
        }
        let done = state.on_line(Some(r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":10,"windowDurationMins":300,"resetsAt":1767261600},"planType":"plus"}}}"#));
        assert!(matches!(done, Converse::Done));
        assert!((state.parsed.windows[0].used - 0.10).abs() < 0.001);
    }

    #[test]
    fn antigravity_remaining_fraction_is_turned_into_used() {
        let stdout = "banner\n{\"status\":\"SUCCESS\",\"command\":{\"name\":\"usage\",\"data\":{\"groups\":[{\"name\":\"Gemini Models\",\"buckets\":[{\"id\":\"gemini-weekly\",\"window\":\"weekly\",\"remaining_fraction\":0.97,\"reset_time\":\"2026-01-05T00:00:00Z\"},{\"id\":\"gemini-5h\",\"window\":\"5h\",\"remaining_fraction\":0.96,\"reset_time\":\"2026-01-01T15:00:00Z\"}]},{\"name\":\"Other group\",\"buckets\":[{\"id\":\"other-weekly\",\"window\":\"weekly\",\"remaining_fraction\":0.5,\"reset_time\":\"2026-01-04T00:00:00Z\"}]}]}}}\n";
        let parsed = parse_antigravity(stdout);
        assert_eq!(parsed.windows[0].id, "five_hour", "5 h comes first, as for every provider");
        assert!((parsed.windows[0].used - 0.04).abs() < 0.001);
        assert_eq!(parsed.windows[1].id, "seven_day");
        assert!((parsed.windows[1].used - 0.03).abs() < 0.001);
        assert_eq!(parsed.windows[2].label, "Other group");
        assert!((parsed.windows[2].used - 0.5).abs() < 0.001);
    }

    #[test]
    fn grok_accepts_windows_then_rate_limits_then_a_credit_period() {
        let windows = json!({"subscription_tier_display":"Super","subscriptionUsage":{"windows":[{"id":"5h","usedPercent":24,"resetsAt":"2026-01-01T13:40:00Z"}]}});
        let parsed = parse_grok(&windows, now());
        assert_eq!(parsed.plan.as_deref(), Some("Super"));
        assert_eq!(parsed.windows[0].id, "five_hour");
        assert!(parsed.money.is_empty());

        let rates = json!({"plan_type":"plus","rate_limits":{"primary":{"usedPercent":12,"resetsAt":"2026-01-01T12:00:00Z"},"weekly":{"used_percent":40}}});
        let parsed = parse_grok(&rates, now());
        assert_eq!(parsed.windows.len(), 2);
        assert_eq!(parsed.windows[1].id, "seven_day");

        let credit = json!({"creditUsagePercent":15,"currentPeriod":{"start":"2026-01-01T00:00:00Z","end":"2026-02-01T00:00:00Z"},"onDemandUsed":{"val":760},"onDemandCap":{"val":2000}});
        let parsed = parse_grok(&credit, now());
        assert!((parsed.windows[0].used - 0.15).abs() < 0.001);
        assert_eq!(
            parsed.windows[0].resets_at.as_deref(),
            Some("2026-02-01T00:00:00Z")
        );
        assert!(
            parsed.money.is_empty(),
            "on-demand amounts stay hidden until the unit is confirmed"
        );

        let omitted =
            json!({"currentPeriod":{"start":"2026-01-01T00:00:00Z","end":"2026-02-01T00:00:00Z"}});
        assert_eq!(parse_grok(&omitted, now()).windows[0].used, 0.0);
    }

    #[test]
    fn grok_authenticates_with_the_offered_method_then_asks_for_billing() {
        let mut state = GrokState::new(now());
        match state.on_line(None) {
            Converse::Send(lines) => assert!(lines[0].contains("protocolVersion")),
            other => panic!("{other:?}"),
        }
        let auth = state.on_line(Some(
            r#"{"jsonrpc":"2.0","id":1,"result":{"authMethods":[{"id":"api-key"},{"id":"grok.com"}]}}"#,
        ));
        match auth {
            Converse::Send(lines) => {
                let sent: Value = serde_json::from_str(&lines[0]).unwrap();
                assert_eq!(sent["method"], "authenticate");
                assert_eq!(sent["params"]["methodId"], "grok.com");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            state.on_line(Some(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#)),
            Converse::Send(_)
        ));
        let done = state.on_line(Some(
            r#"{"jsonrpc":"2.0","id":3,"result":{"config":{"creditUsagePercent":30,"currentPeriod":{"end":"2026-01-08T00:00:00Z"}}}}"#,
        ));
        assert!(matches!(done, Converse::Done));
        assert!((state.parsed.windows[0].used - 0.30).abs() < 0.001);
    }

    #[test]
    fn grok_without_authenticate_goes_straight_to_billing() {
        let mut state = GrokState::new(now());
        state.on_line(None);
        state.on_line(Some(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#));
        let next = state.on_line(Some(
            r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"Method not found"}}"#,
        ));
        match next {
            Converse::Send(lines) => assert!(lines[0].contains("_x.ai/billing")),
            other => panic!("{other:?}"),
        }
        state.on_line(Some(
            r#"{"jsonrpc":"2.0","id":3,"result":{"creditUsagePercent":5,"currentPeriod":{"end":"2026-01-08T00:00:00Z"}}}"#,
        ));
        assert!(state.parsed.issue.is_none());
        assert!((state.parsed.windows[0].used - 0.05).abs() < 0.001);
    }

    #[test]
    fn a_missing_billing_method_names_the_method() {
        let mut state = GrokState::new(now());
        state.on_line(None);
        state.on_line(Some(r#"{"id":1,"result":{}}"#));
        state.on_line(Some(r#"{"id":2,"result":{}}"#));
        state.on_line(Some(r#"{"id":3,"error":{"code":-32601,"message":"Method not found"}}"#));
        let detail = state.parsed.issue.unwrap().detail.unwrap();
        assert!(detail.contains("_x.ai/billing"), "{detail}");
    }

    #[test]
    fn a_grok_period_that_ended_is_not_shown() {
        let ended = json!({"creditUsagePercent":10,"currentPeriod":{"end":"2025-12-01T00:00:00Z"}});
        assert!(parse_grok(&ended, now()).windows.is_empty());
    }

    #[test]
    fn a_command_map_reads_pointers_and_literal_currency() {
        let stdout = r#"{"plan":"Plus","daily":{"used_pct":25,"reset_epoch":1767261600},"credits":{"remaining":4.5}}"#;
        let map = json!({
            "plan": "/plan",
            "windows": [{"id":"daily","label":"Day","usedPercent":"/daily/used_pct","resetsAt":"/daily/reset_epoch","resetsAtUnit":"s"}],
            "money": [{"id":"credits","label":"Credits","currency":"USD","balance":"/credits/remaining"}]
        });
        let parsed = parse_mapped(stdout, &map);
        assert_eq!(parsed.plan.as_deref(), Some("Plus"));
        assert!((parsed.windows[0].used - 0.25).abs() < 0.001);
        assert_eq!(parsed.money[0].balance, Some(4.5));
        assert_eq!(parsed.money[0].currency, "USD");
    }
}
