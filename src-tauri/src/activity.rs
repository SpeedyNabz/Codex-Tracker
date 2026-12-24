//! Local Codex turn history. Session contents are never written or uploaded.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::{Duration, SystemTime},
};
use tauri::{AppHandle, Manager, State};

const HISTORY_SECONDS: i64 = 30 * 24 * 60 * 60;
const RUNNING_SECONDS: i64 = 30 * 60;
const MAX_RECORD_BYTES: u64 = 16 * 1024 * 1024;
const PAGE_SIZE: usize = 25;
const MAX_BASELINE_AGE_MS: i64 = 5 * 60 * 1_000;

#[derive(Clone)]
pub struct ActivityStore(Arc<RwLock<History>>);

#[derive(Default)]
struct History {
    ready: bool,
    partial: bool,
    turns: Vec<MeasuredTurn>,
}

#[derive(Clone, Default)]
struct Turn {
    id: String,
    root: Option<String>,
    started_at: i64,
    seen_at: i64,
    project: Option<String>,
    prompt: Option<String>,
    model: Option<String>,
    outcome: Option<&'static str>,
    partial: bool,
    child: bool,
    requests: Vec<Request>,
    quota: [QuotaSpan; 2],
}

#[derive(Clone, Copy)]
struct QuotaReading {
    used: f64,
    resets_at: i64,
    at_ms: i64,
}

#[derive(Clone, Copy, Default)]
struct QuotaSpan {
    baseline: Option<QuotaReading>,
    latest: Option<QuotaReading>,
    discontinuous: bool,
}

impl QuotaSpan {
    fn record(&mut self, reading: QuotaReading) {
        if let Some(prior) = self.latest.or(self.baseline) {
            self.discontinuous |= reading.resets_at != prior.resets_at
                || reading.used < prior.used
                || reading.at_ms < prior.at_ms;
        }
        self.latest = Some(reading);
    }

    fn estimate(self, last_request_ms: i64) -> Option<f64> {
        let (baseline, latest) = (self.baseline?, self.latest?);
        if self.discontinuous || latest.at_ms < last_request_ms {
            return None;
        }
        Some(latest.used - baseline.used)
    }
}

fn quota_readings(limits: &Value, at_ms: i64) -> [Option<QuotaReading>; 2] {
    if at_ms <= 0 || limits["limit_id"].as_str().is_some_and(|id| id != "codex") {
        return [None; 2];
    }
    [300, 10_080].map(|minutes| {
        ["primary", "secondary"].into_iter().find_map(|key| {
            let window = &limits[key];
            if window["window_minutes"].as_i64() != Some(minutes) {
                return None;
            }
            let used = window["used_percent"].as_f64()?;
            let resets_at = window["resets_at"].as_i64()?;
            if !(0.0..=100.0).contains(&used) || resets_at <= at_ms.div_euclid(1_000) {
                return None;
            }
            Some(QuotaReading {
                used,
                resets_at,
                at_ms,
            })
        })
    })
}

#[derive(Clone)]
struct Request {
    at_ms: i64,
    model: Option<String>,
    agent: bool,
    tokens: Counts,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    input: Option<u64>,
    cached_input: Option<u64>,
    output: Option<u64>,
    reasoning_output: Option<u64>,
    total: u64,
}

impl Counts {
    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            input: value.get("input_tokens").and_then(Value::as_u64),
            cached_input: value.get("cached_input_tokens").and_then(Value::as_u64),
            output: value.get("output_tokens").and_then(Value::as_u64),
            reasoning_output: value.get("reasoning_output_tokens").and_then(Value::as_u64),
            total: value.get("total_tokens")?.as_u64()?,
        })
    }

    fn delta(self, previous: Self) -> Option<Self> {
        let field = |value: Option<u64>, prior: Option<u64>| {
            value
                .zip(prior)
                .and_then(|(value, prior)| value.checked_sub(prior))
        };
        Some(Self {
            input: field(self.input, previous.input),
            cached_input: field(self.cached_input, previous.cached_input),
            output: field(self.output, previous.output),
            reasoning_output: field(self.reasoning_output, previous.reasoning_output),
            total: self.total.checked_sub(previous.total)?,
        })
    }
}

#[derive(Default)]
struct Session {
    turns: HashMap<String, Turn>,
    active: Option<String>,
    previous: Option<Counts>,
    project: Option<String>,
    pending_prompt: Option<String>,
    child: bool,
    partial: bool,
    previous_quota: [Option<QuotaReading>; 2],
}

impl Session {
    fn active(&mut self) -> Option<&mut Turn> {
        self.turns.get_mut(self.active.as_ref()?)
    }

    fn start(&mut self, payload: &Value, at_ms: i64) {
        let at = at_ms.div_euclid(1_000);
        let Some(id) = short_text(payload.get("turn_id")) else {
            return;
        };
        if self.active.as_ref() != Some(&id) {
            if let Some(previous) = self.active() {
                previous.outcome.get_or_insert("interrupted");
            }
            self.active = Some(id.clone());
        }
        let turn = self.turns.entry(id.clone()).or_insert_with(|| Turn {
            id,
            started_at: at,
            project: self.project.clone(),
            prompt: self.pending_prompt.take(),
            child: self.child,
            quota: self.previous_quota.map(|reading| QuotaSpan {
                baseline: reading
                    .filter(|reading| (0..=MAX_BASELINE_AGE_MS).contains(&(at_ms - reading.at_ms))),
                ..QuotaSpan::default()
            }),
            ..Turn::default()
        });
        let root = payload
            .get("root_turn_id")
            .or_else(|| payload.get("turn_attribution")?.get("root_turn_id"));
        turn.root = short_text(root).or_else(|| turn.root.clone());
        turn.child |= turn.root.as_ref().is_some_and(|root| root != &turn.id);
        turn.model = short_text(payload.get("model")).or_else(|| turn.model.clone());
        turn.project = project_name(payload.get("cwd")).or_else(|| turn.project.clone());
        turn.seen_at = at.max(turn.seen_at);
    }

    fn record(&mut self, record: &Value) {
        let Some(payload) = record.get("payload") else {
            return;
        };
        let at_ms = record
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|stamp| DateTime::parse_from_rfc3339(stamp).ok())
            .map_or(0, |stamp| stamp.timestamp_millis());
        let at = at_ms.div_euclid(1_000);
        match (
            record.get("type").and_then(Value::as_str),
            payload.get("type").and_then(Value::as_str),
        ) {
            (Some("session_meta"), _) => {
                self.project = project_name(payload.get("cwd"));
                self.child = payload
                    .get("parent_thread_id")
                    .is_some_and(Value::is_string)
                    || payload
                        .get("source")
                        .and_then(|value| value.get("subagent"))
                        .is_some();
            }
            (Some("turn_context"), _) | (Some("event_msg"), Some("task_started")) => {
                self.start(payload, at_ms);
            }
            (Some("event_msg"), Some("user_message")) => {
                let prompt = short_text(payload.get("message"));
                if let Some(turn) = self.active() {
                    if turn.prompt.is_none() {
                        turn.prompt = prompt;
                    }
                } else {
                    self.pending_prompt = prompt;
                }
            }
            (Some("event_msg"), Some("task_complete" | "task_aborted" | "turn_aborted")) => {
                let id = short_text(payload.get("turn_id")).or_else(|| self.active.clone());
                if let Some(turn) = id.as_ref().and_then(|id| self.turns.get_mut(id)) {
                    turn.outcome = Some(if payload["type"] == "task_complete" {
                        "completed"
                    } else {
                        "interrupted"
                    });
                    turn.seen_at = at.max(turn.seen_at);
                }
                if id == self.active {
                    self.active = None;
                }
            }
            (Some("event_msg"), Some("token_count")) => {
                for (index, reading) in quota_readings(&payload["rate_limits"], at_ms)
                    .into_iter()
                    .enumerate()
                {
                    if let Some(reading) = reading {
                        self.previous_quota[index] = Some(reading);
                        if let Some(turn) = self.active() {
                            turn.quota[index].record(reading);
                        }
                    }
                }
                if let Some(info) = payload.get("info").filter(|info| !info.is_null()) {
                    self.record_usage(info, at_ms);
                }
            }
            _ => {}
        }
    }

    fn record_usage(&mut self, info: &Value, at_ms: i64) {
        let Some(current) = info.get("total_token_usage").and_then(Counts::read) else {
            self.mark_partial();
            return;
        };
        let previous = self.previous.replace(current);
        if previous.is_some_and(|previous| current.total == previous.total) {
            return;
        }
        let last = info.get("last_token_usage").and_then(Counts::read);
        let expected = previous.map_or(Some(current), |previous| current.delta(previous));
        let Some(turn) = self.active() else {
            self.partial |= current.total > 0;
            return;
        };
        turn.seen_at = at_ms.div_euclid(1_000).max(turn.seen_at);
        let (Some(tokens), Some(expected)) = (last, expected) else {
            turn.partial = true;
            return;
        };
        if tokens.total != expected.total {
            turn.partial = true;
            if tokens.total > expected.total {
                return;
            }
        }
        if tokens.total > 0 {
            turn.requests.push(Request {
                at_ms,
                model: turn.model.clone(),
                agent: turn.child,
                tokens,
            });
        }
    }

    fn mark_partial(&mut self) {
        self.partial = true;
        if let Some(turn) = self.active() {
            turn.partial = true;
        }
    }
}

fn short_text(value: Option<&Value>) -> Option<String> {
    let value = value?.as_str()?;
    let label = value
        .split_whitespace()
        .flat_map(|word| word.chars().chain([' ']))
        .filter(|character| !character.is_control())
        .take(120)
        .collect::<String>();
    (!label.trim().is_empty()).then(|| label.trim().to_owned())
}

fn project_name(value: Option<&Value>) -> Option<String> {
    let name = value?
        .as_str()?
        .split(['/', '\\'])
        .rfind(|part| !part.is_empty())?;
    Some(name.chars().take(80).collect())
}

#[derive(Default)]
struct SessionFile {
    offset: u64,
    length: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
    session: Session,
}

impl SessionFile {
    fn read(&mut self, path: &Path, metadata: &fs::Metadata) -> std::io::Result<()> {
        use std::io::Read;

        let modified = metadata.modified().ok();
        let created = metadata.created().ok();
        if self.modified == modified && self.length == metadata.len() && self.created == created {
            return Ok(());
        }
        if self.created != created || metadata.len() <= self.length {
            *self = Self::default();
        }
        let mut reader = BufReader::new(fs::File::open(path)?);
        reader.seek(SeekFrom::Start(self.offset))?;
        let mut line = Vec::new();
        loop {
            line.clear();
            let bytes = reader
                .by_ref()
                .take(MAX_RECORD_BYTES)
                .read_until(b'\n', &mut line)?;
            if bytes == 0 {
                break;
            }
            let complete = line.last() == Some(&b'\n');
            if !complete && bytes < MAX_RECORD_BYTES as usize {
                // A writer can still be appending this line. Revisit it on the next scan.
                break;
            }
            let extra = if complete {
                0
            } else {
                reader.skip_until(b'\n')?
            };
            if complete {
                match serde_json::from_slice::<Value>(&line) {
                    Ok(record) => self.session.record(&record),
                    Err(_) => self.session.mark_partial(),
                }
            } else {
                self.session.mark_partial();
            }
            self.offset += (bytes + extra) as u64;
        }
        self.length = metadata.len();
        self.modified = modified;
        self.created = created;
        Ok(())
    }
}

struct MeasuredTurn {
    turn: Turn,
    status: &'static str,
    total: Option<String>,
}

fn scan(home: &Path, files: &mut HashMap<PathBuf, SessionFile>) -> History {
    let now = Utc::now().timestamp();
    let cutoff = SystemTime::now() - Duration::from_secs(HISTORY_SECONDS as u64);
    let mut directories = vec![home.join("sessions"), home.join("archived_sessions")];
    let mut found = HashMap::new();
    let mut partial = false;
    while let Some(directory) = directories.pop() {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                partial |= error.kind() != std::io::ErrorKind::NotFound;
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                partial = true;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                partial = true;
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == "jsonl")
            {
                let Ok(metadata) = entry.metadata() else {
                    partial = true;
                    continue;
                };
                if metadata.modified().is_ok_and(|modified| modified < cutoff) {
                    continue;
                }
                let mut file = files.remove(&path).unwrap_or_default();
                partial |= file.read(&path, &metadata).is_err() || file.session.partial;
                found.insert(path, file);
            }
        }
    }
    *files = found;

    let mut unique = HashMap::<&str, &Turn>::new();
    for turn in files.values().flat_map(|file| file.session.turns.values()) {
        if turn.started_at < now - HISTORY_SECONDS {
            continue;
        }
        let current = unique.entry(&turn.id).or_insert(turn);
        let rank = |turn: &Turn| {
            (
                turn.seen_at,
                turn.requests.len(),
                turn.outcome.is_some(),
                !turn.partial,
            )
        };
        if rank(turn) > rank(current) {
            *current = turn;
        }
    }
    let mut roots: HashMap<_, _> = unique
        .values()
        .filter(|turn| !turn.child)
        .map(|turn| (turn.id.as_str(), (*turn).clone()))
        .collect();
    for child in unique.values().filter(|turn| turn.child) {
        if let Some(root) = child.root.as_deref().and_then(|id| roots.get_mut(id)) {
            root.partial |= child.partial;
            root.seen_at = child.seen_at.max(root.seen_at);
            root.requests
                .extend(child.requests.iter().cloned().map(|mut request| {
                    request.agent = true;
                    request
                }));
        } else if !child.requests.is_empty() {
            partial = true;
        }
    }
    let mut turns: Vec<_> = roots
        .into_values()
        .map(|mut turn| {
            turn.requests
                .sort_by_key(|request| (request.at_ms, request.agent));
            let total = (!turn.requests.is_empty()).then(|| {
                turn.requests
                    .iter()
                    .map(|request| u128::from(request.tokens.total))
                    .sum::<u128>()
                    .to_string()
            });
            let status = turn
                .outcome
                .unwrap_or(if turn.seen_at < now - RUNNING_SECONDS {
                    turn.partial = true;
                    "interrupted"
                } else {
                    "running"
                });
            MeasuredTurn {
                turn,
                status,
                total,
            }
        })
        .collect();
    turns.sort_by(|a, b| {
        b.turn
            .started_at
            .cmp(&a.turn.started_at)
            .then_with(|| a.turn.id.cmp(&b.turn.id))
    });
    History {
        ready: true,
        partial,
        turns,
    }
}

pub fn start(app: &AppHandle) {
    let store = ActivityStore(Arc::new(RwLock::new(History::default())));
    app.manage(store.clone());
    let home = env::var_os("CODEX_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| app.path().home_dir().ok().map(|path| path.join(".codex")));
    let Some(home) = home else {
        *store.0.write().unwrap() = History {
            ready: true,
            partial: true,
            ..History::default()
        };
        return;
    };
    tauri::async_runtime::spawn(async move {
        let mut files = HashMap::new();
        loop {
            let home = home.clone();
            match tauri::async_runtime::spawn_blocking(move || {
                let history = scan(&home, &mut files);
                (files, history)
            })
            .await
            {
                Ok((next_files, history)) => {
                    files = next_files;
                    *store.0.write().unwrap() = history;
                }
                Err(_) => {
                    files = HashMap::new();
                    let mut history = store.0.write().unwrap();
                    history.ready = true;
                    history.partial = true;
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPage {
    ready: bool,
    partial: bool,
    has_more: bool,
    turns: Vec<TurnSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TurnSummary {
    id: String,
    started_at: i64,
    project: Option<String>,
    prompt: Option<String>,
    status: &'static str,
    partial: bool,
    total: Option<String>,
    request_count: usize,
    five_hour_percent: Option<f64>,
    weekly_percent: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestDto {
    at_ms: i64,
    model: Option<String>,
    agent: bool,
    total: String,
    input: Option<String>,
    cached_input: Option<String>,
    output: Option<String>,
    reasoning_output: Option<String>,
}

#[tauri::command]
pub fn get_activity(store: State<'_, ActivityStore>, limit: usize) -> ActivityPage {
    let history = store.0.read().unwrap();
    let limit = limit.max(PAGE_SIZE).min(history.turns.len());
    let turns = history
        .turns
        .iter()
        .take(limit)
        .map(|entry| {
            let estimate = |index: usize| {
                entry
                    .turn
                    .requests
                    .last()
                    .and_then(|request| entry.turn.quota[index].estimate(request.at_ms))
            };
            TurnSummary {
                id: entry.turn.id.clone(),
                started_at: entry.turn.started_at,
                project: entry.turn.project.clone(),
                prompt: entry.turn.prompt.clone(),
                status: entry.status,
                partial: entry.turn.partial,
                total: entry.total.clone(),
                request_count: entry.turn.requests.len(),
                five_hour_percent: estimate(0),
                weekly_percent: estimate(1),
            }
        })
        .collect();
    ActivityPage {
        ready: history.ready,
        partial: history.partial,
        has_more: history.turns.len() > limit,
        turns,
    }
}

#[tauri::command]
pub fn get_turn_requests(store: State<'_, ActivityStore>, id: String) -> Vec<RequestDto> {
    let history = store.0.read().unwrap();
    let Some(entry) = history.turns.iter().find(|entry| entry.turn.id == id) else {
        return Vec::new();
    };
    entry
        .turn
        .requests
        .iter()
        .map(|request| RequestDto {
            at_ms: request.at_ms,
            model: request.model.clone(),
            agent: request.agent,
            total: request.tokens.total.to_string(),
            input: request.tokens.input.map(|value| value.to_string()),
            cached_input: request.tokens.cached_input.map(|value| value.to_string()),
            output: request.tokens.output.map(|value| value.to_string()),
            reasoning_output: request
                .tokens
                .reasoning_output
                .map(|value| value.to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    fn record(event: &str, payload: Value) -> Value {
        json!({ "type": event, "timestamp": Utc::now().to_rfc3339(), "payload": payload })
    }

    fn start(id: &str, root: &str) -> Value {
        record(
            "event_msg",
            json!({ "type": "task_started", "turn_id": id, "root_turn_id": root }),
        )
    }

    fn usage(total: u64, last: u64) -> Value {
        record(
            "event_msg",
            json!({
                "type": "token_count",
                "info": {
                    "total_token_usage": { "total_tokens": total },
                    "last_token_usage": { "total_tokens": last, "input_tokens": last - 1, "output_tokens": 1 }
                }
            }),
        )
    }

    fn write_records(path: &Path, records: &[Value]) {
        let mut file = fs::File::create(path).unwrap();
        for event in records {
            writeln!(file, "{event}").unwrap();
        }
    }

    #[test]
    fn estimates_each_quota_window_without_interpolating_resets_or_stale_baselines() {
        let mut session = Session::default();
        let now = Utc::now();
        let snapshot = |total, five_hour, weekly, reset_shift| {
            let mut event = usage(total, 10);
            event["payload"]["rate_limits"] = json!({
                "limit_id": "codex",
                "primary": { "used_percent": five_hour, "window_minutes": 300,
                    "resets_at": now.timestamp() + 3600 + reset_shift },
                "secondary": { "used_percent": weekly, "window_minutes": 10_080,
                    "resets_at": now.timestamp() + 86_400 }
            });
            event
        };
        session.record(&start("first", "first"));
        session.record(&snapshot(10, 30.0, 55.0, 0));
        assert_eq!(session.turns["first"].quota[0].estimate(0), None);
        session.record(&start("recent", "recent"));
        session.record(&snapshot(20, 32.5, 55.0, 0));
        assert_eq!(session.turns["recent"].quota[0].estimate(0), Some(2.5));
        assert_eq!(session.turns["recent"].quota[1].estimate(0), Some(0.0));
        session.record(&snapshot(30, 1.0, 56.0, 3600));
        assert_eq!(session.turns["recent"].quota[0].estimate(0), None);
        assert_eq!(session.turns["recent"].quota[1].estimate(0), Some(1.0));
        assert_eq!(
            session.turns["recent"].quota[1].estimate(now.timestamp_millis() + 10_000),
            None
        );

        let mut late = start("late", "late");
        late["timestamp"] = json!((now + chrono::Duration::minutes(6)).to_rfc3339());
        session.record(&late);
        let mut later_sample = snapshot(40, 5.0, 58.0, 3600);
        later_sample["timestamp"] = json!((now + chrono::Duration::minutes(6)).to_rfc3339());
        session.record(&later_sample);
        assert_eq!(session.turns["late"].quota[0].estimate(0), None);
        assert_eq!(session.turns["late"].quota[1].estimate(0), None);
    }

    #[test]
    fn attributes_model_requests_and_marks_usage_gaps_without_billing_the_gap() {
        let mut session = Session::default();
        let large = 9_007_199_254_740_993;
        for event in [
            start("first", "first"),
            record(
                "turn_context",
                json!({ "turn_id": "first", "model": "example-model", "cwd": "X:\\work\\demo" }),
            ),
            record(
                "event_msg",
                json!({ "type": "user_message", "message": "Measure this" }),
            ),
            usage(large, large),
            usage(large, large),
            record(
                "event_msg",
                json!({ "type": "task_complete", "turn_id": "first" }),
            ),
            start("second", "second"),
            usage(large + 10, 4),
            usage(large + 11, 7),
            record(
                "event_msg",
                json!({ "type": "turn_aborted", "turn_id": "second" }),
            ),
        ] {
            session.record(&event);
        }
        let first = &session.turns["first"];
        assert_eq!(first.requests.len(), 1);
        assert_eq!(first.requests[0].tokens.total, large);
        assert_eq!(first.requests[0].model.as_deref(), Some("example-model"));
        assert_eq!(first.project.as_deref(), Some("demo"));
        assert_eq!(first.prompt.as_deref(), Some("Measure this"));
        assert_eq!(first.outcome, Some("completed"));
        let second = &session.turns["second"];
        assert_eq!(second.requests.len(), 1);
        assert_eq!(second.requests[0].tokens.total, 4);
        assert!(second.partial);
        assert_eq!(second.outcome, Some("interrupted"));
    }

    #[test]
    fn counts_linked_agents_once_and_waits_for_an_incomplete_record() {
        let home = tempfile::tempdir().unwrap();
        let sessions = home.path().join("sessions");
        let archive = home.path().join("archived_sessions");
        fs::create_dir(&sessions).unwrap();
        fs::create_dir(&archive).unwrap();
        let main = sessions.join("main.jsonl");
        write_records(&main, &[start("main", "main"), usage(30, 30)]);
        let worker = sessions.join("worker.jsonl");
        write_records(&worker, &[start("worker", "main"), usage(20, 20)]);
        fs::copy(&worker, archive.join("worker.jsonl")).unwrap();
        write_records(
            &sessions.join("other.jsonl"),
            &[start("other", "other"), usage(7, 7)],
        );
        write_records(
            &sessions.join("orphan.jsonl"),
            &[start("orphan", "missing"), usage(12, 12)],
        );

        let update = usage(40, 10).to_string();
        let (first, second) = update.split_at(update.len() / 2);
        let mut append = fs::OpenOptions::new().append(true).open(main).unwrap();
        write!(append, "{first}").unwrap();
        let mut files = HashMap::new();
        let history = scan(home.path(), &mut files);
        assert_eq!(history.turns.len(), 2);
        assert!(history.partial);
        let measured = |history: History| {
            history
                .turns
                .into_iter()
                .find(|turn| turn.turn.id == "main")
                .unwrap()
        };
        let turn = measured(history);
        assert_eq!(turn.total.as_deref(), Some("50"));
        assert_eq!(
            turn.turn
                .requests
                .iter()
                .filter(|request| request.agent)
                .count(),
            1
        );
        writeln!(append, "{second}").unwrap();
        let turn = measured(scan(home.path(), &mut files));
        assert_eq!(turn.total.as_deref(), Some("60"));
        assert_eq!(turn.turn.requests.len(), 3);
    }
}
