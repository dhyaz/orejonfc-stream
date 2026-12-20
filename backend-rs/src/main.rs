//! Orejona FC · backend de datos en vivo (Rust).
//!
//! Réplica del backend Python (`backend/server.py`): tracker de Flashscore,
//! estado compartido, API JSON, stream SSE, proxy de escudos y archivos
//! estáticos del proyecto.
//!
//!     cargo run --release
//!     http://127.0.0.1:8124/panel.html

mod feed;
mod maps;
mod util;

use crate::util::{now_millis, now_secs, project_root};
use maps::*;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// --------------------------------------------------------------------------- //
// Configuración (variables de entorno, igual que server.py)
// --------------------------------------------------------------------------- //

struct Config {
    port: u16,
    poll_live: f64,
    poll_match: f64,
    poll_stats: f64,
    #[allow(dead_code)]
    poll_standings: f64,
    poll_details: f64,
    poll_lineups: f64,
    poll_pstats: f64,
    poll_comp_table: f64,
}

fn env_f(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(default)
}

impl Config {
    fn from_env() -> Config {
        Config {
            port: std::env::var("PORT")
                .ok()
                .and_then(|v| v.trim().parse::<u16>().ok())
                .unwrap_or(8124),
            poll_live: env_f("POLL_LIVE", 12.0),
            poll_match: env_f("POLL_MATCH", 12.0),
            poll_stats: env_f("POLL_STATS", 30.0),
            poll_standings: env_f("POLL_STANDINGS", 120.0),
            poll_details: env_f("POLL_DETAILS", 300.0),
            poll_lineups: env_f("POLL_LINEUPS", 30.0),
            poll_pstats: env_f("POLL_PSTATS", 60.0),
            poll_comp_table: env_f("POLL_COMP_TABLE", 600.0),
        }
    }
}

// --------------------------------------------------------------------------- //
// Estado compartido
// --------------------------------------------------------------------------- //

struct State {
    matches: Vec<Value>,
    selected: Option<String>,
    auto: bool,
    paused: bool,
    patch: Option<Value>,
    updated: u64,
    error: Option<String>,
}

impl State {
    fn new() -> State {
        State {
            matches: Vec::new(),
            selected: None,
            auto: true,
            paused: false,
            patch: None,
            updated: 0,
            error: None,
        }
    }
}

/// Señales del panel hacia el tracker (equivale a `TRACKER.force_next`,
/// `TRACKER.selected_id = None`, `TRACKER.last_match = 0` en Python).
struct Ctl {
    force_next: bool,
    reset_selected_id: bool,
    reset_last_match: bool,
}

impl Ctl {
    fn new() -> Ctl {
        Ctl {
            force_next: false,
            reset_selected_id: false,
            reset_last_match: false,
        }
    }
}

struct Shared {
    state: Mutex<State>,
    ctl: Mutex<Ctl>,
    subs: Mutex<Vec<(u64, SyncSender<Value>)>>,
    crest_cache: Mutex<HashMap<String, (Vec<u8>, String)>>,
    next_sub_id: AtomicU64,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            state: Mutex::new(State::new()),
            ctl: Mutex::new(Ctl::new()),
            subs: Mutex::new(Vec::new()),
            crest_cache: Mutex::new(HashMap::new()),
            next_sub_id: AtomicU64::new(1),
        }
    }

    /// Reparte un evento entre los clientes SSE; los que van llenos o cerrados
    /// se descartan (igual que la cola de 64 de server.py).
    fn broadcast(&self, payload: Value) {
        let mut subs = self.subs.lock().unwrap();
        subs.retain(|(_, tx)| match tx.try_send(payload.clone()) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => false,
        });
    }
}

// --------------------------------------------------------------------------- //
// Tracker
// --------------------------------------------------------------------------- //

#[derive(Clone)]
struct CompTableEntry {
    at: f64,
    data: Value,
}

struct Tracker {
    selected_id: Option<String>,
    last_live: f64,
    last_match: f64,
    last_stats: f64,
    #[allow(dead_code)]
    last_standings: f64,
    last_details: f64,
    last_lineups: f64,
    last_pstats: f64,
    last_fallback: f64,
    last_live_seen: f64,
    fallback_rows: Vec<Value>,
    summary_cache: HashMap<String, Value>,
    stats_cache: HashMap<String, Value>,
    standings_cache: HashMap<String, Value>,
    details_cache: HashMap<String, Value>,
    lineups_cache: HashMap<String, Value>,
    pstats_cache: HashMap<String, Value>,
    events_cache: HashMap<String, Vec<Value>>,
    comp_table_cache: HashMap<String, CompTableEntry>,
}

impl Tracker {
    fn new() -> Tracker {
        Tracker {
            selected_id: None,
            last_live: 0.0,
            last_match: 0.0,
            last_stats: 0.0,
            last_standings: 0.0,
            last_details: 0.0,
            last_lineups: 0.0,
            last_pstats: 0.0,
            last_fallback: 0.0,
            last_live_seen: 0.0,
            fallback_rows: Vec::new(),
            summary_cache: HashMap::new(),
            stats_cache: HashMap::new(),
            standings_cache: HashMap::new(),
            details_cache: HashMap::new(),
            lineups_cache: HashMap::new(),
            pstats_cache: HashMap::new(),
            events_cache: HashMap::new(),
            comp_table_cache: HashMap::new(),
        }
    }

    // -- descubrimiento ---------------------------------------------------- //

    fn collect_priority(&self, day: i32, want: &[&str]) -> Result<Vec<Value>, ()> {
        let Ok(data) = feed::get_matches(day) else {
            return Err(());
        };
        let mut out = Vec::new();
        let Some(groups) = data.get("competitions").and_then(|v| v.as_array()) else {
            return Ok(out);
        };
        for group in groups {
            let comp = group.get("competition").cloned().unwrap_or_else(|| json!({}));
            let Some(rows) = group.get("matches").and_then(|v| v.as_array()) else {
                continue;
            };
            for row in rows {
                let status = row.get("status").and_then(|v| v.as_str()).unwrap_or("");
                if !want.contains(&status) {
                    continue;
                }
                let home_name = row
                    .pointer("/home/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let away_name = row
                    .pointer("/away/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !is_priority_comp(&comp, home_name, away_name) {
                    continue;
                }
                out.push(normalize_row(row, &comp, now_secs()));
            }
        }
        Ok(out)
    }

    fn refresh_live(&mut self, shared: &Shared) {
        let now = now_secs();
        self.last_live = now;
        let live_rows = match self.collect_priority(0, &["live"]) {
            Ok(rows) => rows,
            Err(_) => {
                // Corte pasajero del feed: conserva la lista anterior tal cual.
                return;
            }
        };
        if !live_rows.is_empty() {
            self.last_live_seen = now;
        }
        // Directo que se estaba mostrando (para detectar parpadeos del feed).
        let prev_live: Vec<String> = {
            let st = shared.state.lock().unwrap();
            st.matches
                .iter()
                .filter(|m| m.get("isLive").and_then(|v| v.as_bool()).unwrap_or(false))
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()).map(String::from))
                .collect()
        };
        let rows: Vec<Value> = if !live_rows.is_empty() {
            self.fallback_rows = Vec::new();
            live_rows
        } else {
            // Sin directo en las competiciones prioritarias: se usan los
            // últimos partidos reales (terminados o programados) de esas ligas.
            if now - self.last_fallback >= 300.0 || self.fallback_rows.is_empty() {
                let mut finished: Vec<Value> = Vec::new();
                let mut scheduled: Vec<Value> = Vec::new();
                let mut ok = true;
                for day in (0..8).map(|d| -(d as i32)) {
                    match self.collect_priority(day, &["finished"]) {
                        Ok(rows) => finished.extend(rows),
                        Err(_) => ok = false,
                    }
                }
                finished.sort_by(|a, b| {
                    let ka = a.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
                    let kb = b.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
                    kb.cmp(ka)
                });
                for day in 0..4 {
                    match self.collect_priority(day, &["scheduled"]) {
                        Ok(rows) => scheduled.extend(rows),
                        Err(_) => ok = false,
                    }
                }
                scheduled.sort_by(|a, b| {
                    let ka = a.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
                    let kb = b.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
                    ka.cmp(kb)
                });
                let mut seen: HashSet<String> = HashSet::new();
                let mut merged: Vec<Value> = Vec::new();
                for row in finished.into_iter().chain(scheduled.into_iter()) {
                    let id = match row.get("id") {
                        Some(Value::String(s)) => format!("s:{s}"),
                        Some(Value::Null) | None => "null".to_string(),
                        Some(other) => other.to_string(),
                    };
                    if !seen.insert(id) {
                        continue;
                    }
                    merged.push(row);
                }
                if ok || (!merged.is_empty() && self.fallback_rows.is_empty()) {
                    self.fallback_rows = merged;
                    self.last_fallback = now;
                }
            }
            if self.fallback_rows.is_empty() {
                // Sin caché ni datos frescos: mejor no borrar lo que ya había.
                return;
            }
            // Si el directo anterior ya aparece como terminado/programado en la
            // lista de reserva, el partido acabó de verdad y se puede cambiar.
            let ended = self.fallback_rows.iter().any(|r| {
                r.get("id").and_then(|v| v.as_str()).map(|id| prev_live.iter().any(|p| p == id)).unwrap_or(false)
                    && !r.get("isLive").and_then(|v| v.as_bool()).unwrap_or(false)
            });
            // Parpadeo del feed (0 directos durante uno o dos sondeos): mantener
            // la lista actual en vez de saltar al partido de reserva y volver.
            if !prev_live.is_empty() && !ended && now - self.last_live_seen < 90.0 {
                return;
            }
            self.fallback_rows.clone()
        };
        // Directo primero; los terminados más recientes y luego los programados.
        let mut live: Vec<Value> = Vec::new();
        let mut finished: Vec<Value> = Vec::new();
        let mut scheduled: Vec<Value> = Vec::new();
        for r in rows {
            let is_live = r.get("isLive").and_then(|v| v.as_bool()).unwrap_or(false);
            let status = r.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if is_live {
                live.push(r);
            } else if status == "FT" || status == "PEN" {
                finished.push(r);
            } else if status == "PRE" {
                scheduled.push(r);
            }
        }
        finished.sort_by(|a, b| {
            let ka = a.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
            let kb = b.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
            kb.cmp(ka)
        });
        scheduled.sort_by(|a, b| {
            let ka = a.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
            let kb = b.get("startTime").and_then(|v| v.as_str()).unwrap_or("");
            ka.cmp(kb)
        });
        let mut rows: Vec<Value> = Vec::new();
        rows.extend(live);
        rows.extend(finished);
        rows.extend(scheduled);
        if rows.is_empty() {
            // Un resultado incompleto del feed no debe vaciar la lista.
            return;
        }
        rows.truncate(4);
        {
            let mut st = shared.state.lock().unwrap();
            st.matches = rows;
            st.error = None;
        }
    }

    // -- ciclo ------------------------------------------------------------- //

    fn step_match(&mut self, shared: &Shared, cfg: &Config) {
        let (rows, auto, selected_initial) = {
            let st = shared.state.lock().unwrap();
            if st.paused {
                return;
            }
            (st.matches.clone(), st.auto, st.selected.clone())
        };
        let mut selected: Option<String> = selected_initial;
        let mut chosen: Option<Value>;
        if auto || selected.is_none() {
            chosen = rows.first().cloned();
            selected = chosen
                .as_ref()
                .and_then(|c| c.get("id"))
                .and_then(|v| v.as_str())
                .map(String::from);
        } else {
            let sel = selected.clone().unwrap_or_default();
            chosen = rows
                .iter()
                .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(sel.as_str()))
                .cloned();
            if chosen.is_none() {
                chosen = rows.first().cloned();
                selected = chosen
                    .as_ref()
                    .and_then(|c| c.get("id"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
            }
        }
        let Some(chosen) = chosen else {
            // Sin filas no se borra el último estado: el overlay sigue mostrando
            // el último partido conocido en lugar de quedarse sin datos.
            return;
        };

        let now = now_secs();
        let mut changed = false;

        // Señales del panel (api_select) + cambio de selección.
        let force = {
            let mut ctl = shared.ctl.lock().unwrap();
            let force = ctl.force_next;
            ctl.force_next = false;
            if ctl.reset_last_match {
                ctl.reset_last_match = false;
                self.last_match = 0.0;
            }
            if ctl.reset_selected_id {
                ctl.reset_selected_id = false;
                self.selected_id = None;
            }
            force
        };
        if force {
            changed = true;
        }
        let mid = chosen
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if Some(mid.clone()) != self.selected_id {
            self.selected_id = Some(mid.clone());
            self.last_match = 0.0;
            self.last_stats = 0.0;
            self.last_standings = 0.0;
            self.last_details = 0.0;
            self.last_lineups = 0.0;
            self.last_pstats = 0.0;
            changed = true;
        }

        if now - self.last_match >= cfg.poll_match || changed {
            let res = feed::get_summary(&mid);
            match res {
                Ok(v) => {
                    self.summary_cache.insert(mid.clone(), v);
                }
                Err(_) => {
                    self.summary_cache
                        .entry(mid.clone())
                        .or_insert_with(|| json!({}));
                }
            }
            self.last_match = now;
            changed = true;
        }
        if now - self.last_details >= cfg.poll_details || changed {
            let res = feed::get_details(&mid);
            match res {
                Ok(v) => {
                    self.details_cache.insert(mid.clone(), v);
                }
                Err(_) => {
                    self.details_cache
                        .entry(mid.clone())
                        .or_insert_with(|| json!({}));
                }
            }
            self.last_details = now;
        }
        if now - self.last_lineups >= cfg.poll_lineups || changed {
            let res = feed::get_lineups(&mid);
            match res {
                Ok(v) => {
                    self.lineups_cache.insert(mid.clone(), v);
                }
                Err(_) => {
                    self.lineups_cache
                        .entry(mid.clone())
                        .or_insert_with(|| json!({}));
                }
            }
            self.last_lineups = now;
        }
        if now - self.last_stats >= cfg.poll_stats || changed {
            let res = feed::get_statistics(&mid);
            match res {
                Ok(v) => {
                    self.stats_cache.insert(mid.clone(), v);
                }
                Err(_) => {
                    self.stats_cache
                        .entry(mid.clone())
                        .or_insert_with(|| json!({}));
                }
            }
            self.last_stats = now;
        }

        let empty_obj = json!({});
        let summary = self
            .summary_cache
            .get(&mid)
            .cloned()
            .unwrap_or_else(|| json!({}));
        let shootout = matches!(
            chosen.get("stage_id").and_then(|v| v.as_i64()),
            Some(7) | Some(11)
        ) || summary
            .get("periods")
            .and_then(|v| v.as_array())
            .map(|periods| {
                periods.iter().any(|p| {
                    let name = p.get("period").and_then(|v| v.as_str()).unwrap_or("");
                    util::norm(name).contains("penalt")
                })
            })
            .unwrap_or(false);
        if shootout && (now - self.last_pstats >= cfg.poll_pstats || changed) {
            let res = feed::get_player_statistics(&mid);
            match res {
                Ok(v) => {
                    self.pstats_cache.insert(mid.clone(), v);
                }
                Err(_) => {
                    self.pstats_cache
                        .entry(mid.clone())
                        .or_insert_with(|| json!({}));
                }
            }
            self.last_pstats = now;
        }

        // Clasificación real de la competición (con caché por competición).
        let mut table_data = self.standings_cache.get(&mid).cloned().unwrap_or_else(|| json!({}));
        let table_count = table_data
            .get("standings")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        if table_count < 4 {
            let details = self.details_cache.get(&mid).cloned().unwrap_or_else(|| json!({}));
            let comp_link = chosen
                .get("compLink")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    details
                        .pointer("/competition/link")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or("")
                .to_string();
            let comp_path = url::Url::parse(&comp_link)
                .map(|u| u.path().to_string())
                .unwrap_or_default();
            if !comp_path.is_empty() && comp_path != "/" {
                let existing = self.comp_table_cache.get(&comp_path).cloned();
                let need = match &existing {
                    None => true,
                    Some(e) => now - e.at >= cfg.poll_comp_table,
                };
                if need {
                    let new_entry = match feed::get_standings(&comp_path) {
                        Ok(data) => Some(CompTableEntry { at: now, data }),
                        Err(_) => match existing {
                            Some(old) => Some(old),
                            None => Some(CompTableEntry {
                                at: now,
                                data: json!({}),
                            }),
                        },
                    };
                    if let Some(e) = new_entry {
                        self.comp_table_cache.insert(comp_path.clone(), e);
                    }
                }
                let entry = self
                    .comp_table_cache
                    .get(&comp_path)
                    .cloned()
                    .unwrap_or(CompTableEntry {
                        at: now,
                        data: json!({}),
                    });
                let has_rows = entry
                    .data
                    .get("standings")
                    .and_then(|v| v.as_array())
                    .map(|a| !a.is_empty())
                    .unwrap_or(false);
                if has_rows {
                    table_data = entry.data;
                }
            }
        }

        let details = self.details_cache.get(&mid).cloned().unwrap_or_else(|| json!({}));
        let old_patch = shared.state.lock().unwrap().patch.clone();
        let mut patch = build_patch(&chosen, &summary, &details, now);
        // En juego el marcador no puede retroceder de forma pasajera (parpadeo
        // del feed en medio de un gol): se conserva el último marcador vivo.
        if let Some(old) = old_patch.as_ref() {
            let same_teams = old.get("home") == patch.get("home") && old.get("away") == patch.get("away");
            let in_play = |p: &Value| matches!(p.get("status").and_then(|v| v.as_str()), Some("LIVE") | Some("HT") | Some("ET"));
            if same_teams && in_play(old) && in_play(&patch) {
                for (old_key, new_key) in [("/score/0", "/score/0"), ("/score/1", "/score/1")] {
                    let o = old.pointer(old_key).and_then(|v| v.as_i64()).unwrap_or(0);
                    let n = patch.pointer(new_key).and_then(|v| v.as_i64()).unwrap_or(0);
                    if o > n {
                        if let Some(slot) = patch.pointer_mut(new_key) {
                            *slot = json!(o);
                        }
                    }
                }
            }
        }

        let events = map_events(
            &summary,
            self.lineups_cache.get(&mid),
            if shootout { self.pstats_cache.get(&mid) } else { None },
        );
        if let Some(evs) = events {
            let prev_events = self.events_cache.get(&mid).cloned().unwrap_or_default();
            let merged = merge_events(&prev_events, evs);
            self.events_cache.insert(mid.clone(), merged.clone());
            let last_min = merged
                .iter()
                .filter(|e| e.get("type").and_then(|v| v.as_str()) != Some("shootout"))
                .filter_map(|e| e.get("min").and_then(|v| v.as_i64()))
                .max()
                .unwrap_or(0);
            let current_minute = patch.get("minute").and_then(|v| v.as_i64()).unwrap_or(0);
            let current_added = patch.get("added").and_then(|v| v.as_i64()).unwrap_or(0);
            let base_half = patch
                .pointer("/clock/half")
                .and_then(|v| v.as_str())
                .unwrap_or("1H")
                .to_string();
            if last_min > 0 {
                let half = if matches!(base_half.as_str(), "1H" | "2H" | "ET") {
                    base_half.as_str()
                } else if last_min <= 45 && current_minute <= 45 {
                    "1H"
                } else if last_min <= 90 && current_minute <= 90 {
                    "2H"
                } else {
                    "ET"
                };
                let cap = match half {
                    "1H" => 45,
                    "2H" => 90,
                    _ => 120,
                };
                let max_added = if half == "1H" { 10 } else { 20 };
                // El minuto mostrado nunca pasa del tope del tramo: 46' en la
                // primera parte se muestra como 45+1', y 91' como 90+1'.
                let (target_min, target_added) = if last_min > cap {
                    (cap, (last_min - cap).clamp(0, max_added))
                } else if last_min > current_minute {
                    (last_min, 0)
                } else {
                    (current_minute, current_added)
                };
                if target_min != current_minute || target_added != current_added {
                    let running = patch
                        .pointer("/clock/running")
                        .cloned()
                        .unwrap_or_else(|| json!(false));
                    patch["minute"] = json!(target_min);
                    patch["added"] = json!(target_added);
                    patch["clock"] = json!({
                        "at": (now * 1000.0) as i64,
                        "minute": target_min,
                        "added": target_added,
                        "half": half,
                        "running": running,
                    });
                }
            }
            patch["events"] = Value::Array(merged);
        }

        let stats = map_stats(self.stats_cache.get(&mid).unwrap_or(&empty_obj));
        if let Some(st) = stats {
            patch["stats"] = st;
            patch["noStats"] = json!(false);
        } else {
            patch["noStats"] = json!(true);
        }

        let (table, extra) = map_table(&table_data);
        if let Some(rows) = table {
            patch["table"] = Value::Array(rows);
            patch["noTable"] = json!(false);
            let base_teams: Vec<Value> = patch
                .get("teams")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            patch["teams"] = Value::Array(merge_teams(&base_teams, &extra));
        } else {
            patch["table"] = Value::Null;
            patch["noTable"] = json!(true);
        }

        // El reloj de pared del overlay solo cambia cuando cambia el reloj real;
        // así el SSE no reenvía el mismo estado cada segundo.
        if let Some(old) = old_patch.as_ref() {
            let same_teams = old.get("home") == patch.get("home")
                && old.get("away") == patch.get("away");
            if same_teams {
                let oc = old.get("clock");
                let same_clock = ["minute", "added", "half", "running"]
                    .iter()
                    .all(|k| {
                        oc.and_then(|c| c.get(*k))
                            == patch.get("clock").and_then(|c| c.get(*k))
                    });
                if same_clock {
                    let old_at = oc.and_then(|c| c.get("at")).cloned();
                    let old_has_at = oc.and_then(|c| c.get("at")).is_some();
                    if let Some(nc) = patch.get_mut("clock").and_then(|v| v.as_object_mut()) {
                        if old_has_at {
                            nc.insert("at".to_string(), old_at.unwrap_or(Value::Null));
                        } else if let Some(cur) = nc.get("at").cloned() {
                            nc.insert("at".to_string(), cur);
                        }
                    }
                }
            }
        }

        let new_json = serde_json::to_string(&patch).unwrap_or_default();
        let selected_changed = selected != self.selected_id;
        self.selected_id = selected.clone();
        let old_json = {
            let mut st = shared.state.lock().unwrap();
            let old_json = st
                .patch
                .as_ref()
                .map(|p| serde_json::to_string(p).unwrap_or_default())
                .unwrap_or_default();
            st.selected = selected;
            st.patch = Some(patch.clone());
            st.updated = (now * 1000.0) as u64;
            old_json
        };
        let broadcast_now = new_json != old_json || selected_changed || force;
        if broadcast_now {
            shared.broadcast(json!({
                "type": "state",
                "state": patch,
                "at": (now * 1000.0) as i64,
            }));
        }
    }

    fn run(mut self, shared: Arc<Shared>, cfg: Arc<Config>) {
        loop {
            let now = now_secs();
            if now - self.last_live >= cfg.poll_live {
                self.refresh_live(&shared);
            }
            self.step_match(&shared, &cfg);
            std::thread::sleep(Duration::from_millis(1000));
        }
    }
}

// --------------------------------------------------------------------------- //
// HTTP
// --------------------------------------------------------------------------- //

struct Resp {
    status: u16,
    ctype: String,
    body: Vec<u8>,
    extra: Vec<(String, String)>,
}

impl Resp {
    fn json(status: u16, v: &Value) -> Resp {
        Resp {
            status,
            ctype: "application/json; charset=utf-8".to_string(),
            body: serde_json::to_vec(v).unwrap_or_else(|_| b"{}".to_vec()),
            extra: Vec::new(),
        }
    }

    fn bytes(status: u16, ctype: &str, body: Vec<u8>, extra: Vec<(String, String)>) -> Resp {
        Resp {
            status,
            ctype: ctype.to_string(),
            body,
            extra,
        }
    }

    fn not_found() -> Resp {
        Resp {
            status: 404,
            ctype: "text/plain; charset=utf-8".to_string(),
            body: b"Not Found".to_vec(),
            extra: Vec::new(),
        }
    }
}

fn write_resp(writer: &mut TcpStream, resp: &Resp) {
    let reason = match resp.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let mut head = format!("HTTP/1.1 {} {}\r\n", resp.status, reason);
    head.push_str("Access-Control-Allow-Origin: *\r\n");
    head.push_str("Access-Control-Allow-Methods: GET,POST,OPTIONS\r\n");
    head.push_str("Access-Control-Allow-Headers: Content-Type\r\n");
    head.push_str(&format!("Content-Type: {}\r\n", resp.ctype));
    head.push_str(&format!("Content-Length: {}\r\n", resp.body.len()));
    head.push_str("Connection: close\r\n");
    for (k, v) in &resp.extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = writer.write_all(head.as_bytes());
    let _ = writer.write_all(&resp.body);
    let _ = writer.flush();
}

fn py_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn mime_of(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=UTF-8",
        "js" | "mjs" => "text/javascript; charset=UTF-8",
        "css" => "text/css; charset=UTF-8",
        "json" => "application/json; charset=UTF-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" | "md" => "text/plain; charset=UTF-8",
        _ => "application/octet-stream",
    }
}

/// Sirve un archivo del proyecto (equivalente a la ruta estática de bottle).
/// `rel` viene ya decodificado y sin la barra inicial.
fn serve_static(rel: &str) -> Resp {
    if rel.is_empty() || rel.starts_with("backend/") || rel.starts_with('.') {
        return Resp::not_found();
    }
    if rel.contains('\0') || rel.contains('\\') || rel.contains(':') {
        return Resp::not_found();
    }
    let root = project_root();
    let mut full = root.to_path_buf();
    for comp in rel.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            return Resp::not_found();
        }
        full.push(comp);
    }
    let Ok(canon_root) = std::fs::canonicalize(root) else {
        return Resp::not_found();
    };
    let Ok(canon) = std::fs::canonicalize(&full) else {
        return Resp::not_found();
    };
    if !canon.starts_with(&canon_root) || !canon.is_file() {
        return Resp::not_found();
    }
    let Ok(body) = std::fs::read(&canon) else {
        return Resp::not_found();
    };
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut extra = Vec::new();
    if matches!(ext.as_str(), "html" | "js" | "css") {
        extra.push(("Cache-Control".to_string(), "no-cache".to_string()));
    }
    Resp::bytes(200, mime_of(&canon), body, extra)
}

fn api_live(shared: &Shared) -> Value {
    let st = shared.state.lock().unwrap();
    let mut matches = Vec::new();
    for row in &st.matches {
        if let Some(obj) = row.as_object() {
            let mut m = obj.clone();
            m.remove("raw");
            matches.push(Value::Object(m));
        }
    }
    json!({
        "matches": matches,
        "selected": st.selected.clone(),
        "auto": st.auto,
        "paused": st.paused,
        "error": st.error.clone(),
        "updated": st.updated,
    })
}

fn api_health(shared: &Shared) -> Value {
    let st = shared.state.lock().unwrap();
    json!({
        "ok": true,
        "selected": st.selected.clone(),
        "matches": st.matches.len(),
        "updated": st.updated,
        "error": st.error.clone(),
    })
}

fn api_state(shared: &Shared) -> Resp {
    let st = shared.state.lock().unwrap();
    match st.patch.as_ref() {
        Some(p) => Resp::json(200, p),
        None => Resp::json(404, &json!({"error": "sin partido en directo"})),
    }
}

fn api_select(shared: &Shared, body: &[u8]) -> Resp {
    let payload: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body) {
            Ok(v @ Value::Object(_)) => v,
            Ok(other) => other,
            Err(_) => return Resp::json(400, &json!({"error": "json inválido"})),
        }
    };
    let match_id_val = payload.get("id").cloned().unwrap_or(Value::Null);
    let auto = py_truthy(payload.get("auto"));
    let pause = py_truthy(payload.get("pause"));
    let match_id_truthy = py_truthy(Some(&match_id_val));
    let match_id_str = match &match_id_val {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    {
        let mut st = shared.state.lock().unwrap();
        if pause {
            st.paused = true;
            st.auto = false;
        } else {
            st.paused = false;
            st.auto = auto;
            if match_id_truthy && !auto {
                if let Some(id) = &match_id_str {
                    st.selected = Some(id.clone());
                }
            }
        }
    }
    {
        let mut ctl = shared.ctl.lock().unwrap();
        if !pause {
            ctl.force_next = true; // al reanudar, reemite el estado aunque no cambie
        }
        if match_id_truthy && !auto {
            ctl.reset_selected_id = true; // fuerza recarga de eventos
            ctl.reset_last_match = true;
        }
    }
    shared.broadcast(json!({
        "type": "selected",
        "id": match_id_val,
        "auto": auto,
        "paused": pause,
    }));
    let response_selected = if auto {
        Value::Null
    } else {
        match_id_val.clone()
    };
    Resp::json(
        200,
        &json!({
            "ok": true,
            "selected": response_selected,
            "auto": auto,
            "paused": pause,
        }),
    )
}

fn api_crest(shared: &Shared, url: &str) -> Resp {
    let parsed = match url::Url::parse(url) {
        Ok(p) => p,
        Err(_) => return Resp::json(400, &json!({"error": "url no permitida"})),
    };
    let scheme = parsed.scheme().to_lowercase();
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    if !(scheme == "http" || scheme == "https")
        || !(host == "flashscore.com" || host.ends_with(".flashscore.com"))
    {
        return Resp::json(400, &json!({"error": "url no permitida"}));
    }
    let cached = shared.crest_cache.lock().unwrap().get(url).cloned();
    let (data, ctype) = match cached {
        Some((d, c)) => (d, c),
        None => match feed::fetch_crest(url) {
            Ok((d, c)) => {
                shared
                    .crest_cache
                    .lock()
                    .unwrap()
                    .insert(url.to_string(), (d.clone(), c.clone()));
                (d, c)
            }
            Err(e) => {
                let detail = e.split(':').next().unwrap_or("URLError").to_string();
                return Resp::json(
                    404,
                    &json!({"error": "escudo no disponible", "detail": detail}),
                );
            }
        },
    };
    Resp::bytes(
        200,
        &ctype,
        data,
        vec![(
            "Cache-Control".to_string(),
            "public, max-age=86400".to_string(),
        )],
    )
}

fn handle_sse(reader: &mut BufReader<TcpStream>, writer: &mut TcpStream, shared: &Arc<Shared>) {
    let _ = reader; // el stream SSE no vuelve a leer del cliente
    let (tx, rx) = sync_channel::<Value>(64);
    let id = shared.next_sub_id.fetch_add(1, Ordering::SeqCst);
    shared.subs.lock().unwrap().push((id, tx));

    struct SubGuard {
        shared: Arc<Shared>,
        id: u64,
    }
    impl Drop for SubGuard {
        fn drop(&mut self) {
            let mut subs = self.shared.subs.lock().unwrap();
            subs.retain(|(sid, _)| *sid != self.id);
        }
    }
    let _guard = SubGuard {
        shared: shared.clone(),
        id,
    };

    let head = concat!(
        "HTTP/1.1 200 OK\r\n",
        "Content-Type: text/event-stream\r\n",
        "Cache-Control: no-cache\r\n",
        "X-Accel-Buffering: no\r\n",
        "Connection: keep-alive\r\n",
        "Transfer-Encoding: chunked\r\n",
        "Access-Control-Allow-Origin: *\r\n",
        "Access-Control-Allow-Methods: GET,POST,OPTIONS\r\n",
        "Access-Control-Allow-Headers: Content-Type\r\n",
        "\r\n"
    );
    if writer.write_all(head.as_bytes()).is_err() || writer.flush().is_err() {
        return;
    }
    let mut send_chunk = |data: &str| -> bool {
        let chunk = format!("{:x}\r\n{}\r\n", data.len(), data);
        if writer.write_all(chunk.as_bytes()).is_err() {
            return false;
        }
        writer.flush().is_ok()
    };

    let (snapshot, paused) = {
        let st = shared.state.lock().unwrap();
        (st.patch.clone(), st.paused)
    };
    if paused {
        // En pausa el overlay está en control manual: nada de reenviarle
        // el último patch en directo al conectarse.
        let data = serde_json::to_string(&json!({"type": "selected", "paused": true}))
            .unwrap_or_else(|_| "{}".to_string());
        if !send_chunk(&format!("event: selected\ndata: {data}\n\n")) {
            return;
        }
    } else if let Some(snap) = snapshot {
        let env = json!({"at": now_millis(), "state": snap});
        let data = serde_json::to_string(&env).unwrap_or_else(|_| "{}".to_string());
        if !send_chunk(&format!("event: state\ndata: {data}\n\n")) {
            return;
        }
    } else if !send_chunk("event: hello\ndata: {}\n\n") {
        return;
    }

    let mut last_beat = now_secs();
    loop {
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(item) => {
                let typ = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if typ == "state" {
                    let at = item.get("at").cloned().unwrap_or_else(|| json!(now_millis()));
                    let env = json!({
                        "at": at,
                        "state": item.get("state").cloned().unwrap_or(Value::Null),
                    });
                    let data = serde_json::to_string(&env).unwrap_or_else(|_| "{}".to_string());
                    if !send_chunk(&format!("event: state\ndata: {data}\n\n")) {
                        break;
                    }
                } else if typ == "selected" {
                    let data = serde_json::to_string(&item).unwrap_or_else(|_| "{}".to_string());
                    if !send_chunk(&format!("event: selected\ndata: {data}\n\n")) {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if now_secs() - last_beat > 15.0 {
                    last_beat = now_secs();
                    if !send_chunk(": ping\n\n") {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn handle_client(stream: TcpStream, shared: Arc<Shared>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read_half);
    let mut writer = stream;

    // Cabecera HTTP hasta la línea en blanco.
    let mut head: Vec<u8> = Vec::new();
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if head.len() + line.len() > 64 * 1024 {
            return;
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
        head.extend_from_slice(&line);
    }
    let head_str = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head_str.split('\n').map(|l| l.trim_end_matches('\r'));
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();

    let mut content_length: usize = 0;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }
    let mut body: Vec<u8> = Vec::new();
    if content_length > 0 {
        if content_length > 1_048_576 {
            write_resp(&mut writer, &Resp::json(413, &json!({"error": "cuerpo demasiado grande"})));
            return;
        }
        body.resize(content_length, 0);
        if reader.read_exact(&mut body).is_err() {
            return;
        }
    }

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target.as_str(), ""),
    };
    let path = percent_decode_str(raw_path).decode_utf8_lossy().into_owned();

    if method == "GET" && path == "/api/stream" {
        handle_sse(&mut reader, &mut writer, &shared);
        return;
    }

    let resp: Resp = if method == "GET" && path == "/api/health" {
        Resp::json(200, &api_health(&shared))
    } else if method == "GET" && path == "/api/live" {
        Resp::json(200, &api_live(&shared))
    } else if method == "GET" && path == "/api/state" {
        api_state(&shared)
    } else if path == "/api/select" && method == "OPTIONS" {
        Resp::json(200, &json!({}))
    } else if path == "/api/select" && method == "POST" {
        api_select(&shared, &body)
    } else if method == "GET" && path == "/api/crest" {
        let url = url::form_urlencoded::parse(raw_query.as_bytes())
            .find(|(k, _)| k == "u")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        api_crest(&shared, &url)
    } else if path.starts_with("/api/") {
        if method == "GET" {
            Resp::json(404, &json!({"error": "no encontrado"}))
        } else {
            Resp::json(405, &json!({"error": "método no permitido"}))
        }
    } else if method == "GET" || method == "HEAD" {
        if path == "/" {
            serve_static("panel.html")
        } else {
            serve_static(path.trim_start_matches('/'))
        }
    } else {
        Resp::json(405, &json!({"error": "método no permitido"}))
    };

    if method == "HEAD" {
        let mut r = resp;
        r.body.clear();
        // Conserva Content-Length real en HEAD: se escribe a mano.
        let reason = if r.status == 200 { "OK" } else { "Not Found" };
        let head = format!(
            "HTTP/1.1 {} {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET,POST,OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Type: {}\r\nConnection: close\r\n\r\n",
            r.status, reason, r.ctype
        );
        let _ = writer.write_all(head.as_bytes());
        let _ = writer.flush();
        return;
    }
    write_resp(&mut writer, &resp);
}

// --------------------------------------------------------------------------- //
// main
// --------------------------------------------------------------------------- //

fn main() {
    let cfg = Arc::new(Config::from_env());
    let shared = Arc::new(Shared::new());

    // Índice de equipos y tracker: se inicializan antes de aceptar peticiones.
    let _ = is_overlay_team("");
    let shared_tracker = shared.clone();
    let cfg_tracker = cfg.clone();
    std::thread::Builder::new()
        .name("flashscore-tracker".to_string())
        .spawn(move || {
            Tracker::new().run(shared_tracker, cfg_tracker);
        })
        .expect("hilo del tracker");

    let addr = ("127.0.0.1", cfg.port);
    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("No se pudo abrir 127.0.0.1:{}: {e}", cfg.port);
            std::process::exit(1);
        }
    };
    println!("Orejona LIVE en http://127.0.0.1:{}/panel.html", cfg.port);
    println!("Overlay:  http://127.0.0.1:{}/index.html?live=1", cfg.port);
    println!("API:      http://127.0.0.1:{}/api/live", cfg.port);

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let shared_conn = shared.clone();
                std::thread::spawn(move || {
                    handle_client(stream, shared_conn);
                });
            }
            Err(_) => continue,
        }
    }
}
