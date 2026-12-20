//! Mapeos del overlay: equipos del proyecto, competiciones prioritarias,
//! reloj en directo, incidencias, estadísticas, tabla y construcción del patch.

use crate::util::*;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

// --------------------------------------------------------------------------- //
// Equipos del overlay (data-teams-*.js) -> índice de nombres
// --------------------------------------------------------------------------- //

struct TeamLite {
    id: String,
    name: String,
    short: String,
}

struct TeamIndex {
    ids: HashSet<String>,
    entries: Vec<(String, String)>, // (clave normalizada, id) en orden de inserción
    lookup: HashMap<String, String>,
}

static TEAM_INDEX: OnceLock<TeamIndex> = OnceLock::new();

const TEAM_ALIASES: &[(&str, &str)] = &[
    ("athletic bilbao", "athletic-club"),
    ("athletic club", "athletic-club"),
    ("atletico madrid", "atletico-madrid"),
    ("atletico de madrid", "atletico-madrid"),
    ("real betis", "real-betis"),
    ("betis", "real-betis"),
    ("celta vigo", "celta"),
    ("deportivo la coruna", "deportivo-la-coruna"),
    ("deportivo", "deportivo-la-coruna"),
    ("malaga", "malaga"),
    ("racing santander", "racing-santander"),
    ("real oviedo", "real-oviedo"),
    ("real sociedad", "real-sociedad"),
    ("rayo vallecano", "rayo-vallecano"),
    ("alaves", "alaves"),
    ("espanyol", "espanyol"),
    ("inter milan", "inter"),
    ("internazionale", "inter"),
    ("ac milan", "milan"),
    ("milan", "milan"),
    ("hellas verona", "hellas-verona"),
    ("bayern munich", "bayern-munchen"),
    ("bayern", "bayern-munchen"),
    ("borussia monchengladbach", "borussia-monchengladbach"),
    ("monchengladbach", "borussia-monchengladbach"),
    ("fc cologne", "koln"),
    ("cologne", "koln"),
    ("hamburger sv", "hamburger-sv"),
    ("hamburg", "hamburger-sv"),
    ("mainz 05", "mainz-05"),
    ("mainz", "mainz-05"),
    ("vfl wolfsburg", "wolfsburg"),
    ("wolfsburg", "wolfsburg"),
    ("paris saint germain", "psg"),
    ("paris sg", "psg"),
    ("psg", "psg"),
    ("olympique marseille", "marseille"),
    ("marseille", "marseille"),
    ("as monaco", "as-monaco"),
    ("monaco", "as-monaco"),
    ("olympique lyonnais", "lyon"),
    ("lyon", "lyon"),
    ("rc lens", "rc-lens"),
    ("lens", "rc-lens"),
    ("rc strasbourg", "rc-strasbourg-alsace"),
    ("strasbourg", "rc-strasbourg-alsace"),
    ("paris fc", "paris-fc"),
    ("fc porto", "fc-porto"),
    ("porto", "fc-porto"),
    ("sporting cp", "sporting-cp"),
    ("sporting lisbon", "sporting-cp"),
    ("copenhagen", "copenhagen"),
    ("fc copenhagen", "copenhagen"),
    ("union saint gilloise", "union-saint-gilloise"),
    ("union sg", "union-saint-gilloise"),
    ("slavia prague", "slavia-praha"),
    ("slavia praga", "slavia-praha"),
    ("bodo glimt", "bodo-glimt"),
    ("bodoe glimt", "bodo-glimt"),
    ("qarabag", "qarabag"),
    ("fenerbahce", "fenerbahce"),
    ("galatasaray", "galatasaray"),
    ("kairat almaty", "kairat"),
    ("hull city", "hull-city"),
    ("hull", "hull-city"),
];

fn load_overlay_teams() -> Vec<TeamLite> {
    static RX: OnceLock<Regex> = OnceLock::new();
    let rx = re(
        &RX,
        r#"\{"id":"([^"]+)","name":"([^"]+)","short":"([^"]*)","country":"([^"]*)","leagues":\[([^\]]*)\]"#,
    );
    let root = project_root();
    let mut teams = Vec::new();
    for name in ["data-teams-1.js", "data-teams-2.js"] {
        let path = root.join(name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for caps in rx.captures_iter(&text) {
            teams.push(TeamLite {
                id: caps[1].to_string(),
                name: caps[2].to_string(),
                short: caps[3].to_string(),
            });
        }
    }
    teams
}

fn key_of(text: &str) -> String {
    static RX: OnceLock<Regex> = OnceLock::new();
    let key = norm(text);
    let key = re(&RX, r"\ba coruna\b").replace_all(&key, "la coruna");
    key.split_whitespace()
        .map(|w| match w {
            "atl" => "atletico",
            "ath" => "athletic",
            "dep" | "depor" => "deportivo",
            "utd" => "united",
            "st" => "saint",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn team_index() -> &'static TeamIndex {
    TEAM_INDEX.get_or_init(|| {
        let teams = load_overlay_teams();
        let ids: HashSet<String> = teams.iter().map(|t| t.id.clone()).collect();
        let mut entries: Vec<(String, String)> = Vec::new();
        let mut lookup: HashMap<String, String> = HashMap::new();
        for t in &teams {
            let id_spaced = t.id.replace('-', " ");
            for n in [&t.name, &t.short, &id_spaced] {
                let key = key_of(n);
                if key.is_empty() {
                    continue;
                }
                if !lookup.contains_key(&key) {
                    lookup.insert(key.clone(), t.id.clone());
                    entries.push((key, t.id.clone()));
                }
            }
        }
        for (alias, id) in TEAM_ALIASES {
            let key = key_of(alias);
            if key.is_empty() {
                continue;
            }
            lookup.insert(key.clone(), (*id).to_string());
            if let Some(existing) = entries.iter_mut().find(|(k, _)| k == &key) {
                existing.1 = (*id).to_string();
            } else {
                entries.push((key, (*id).to_string()));
            }
        }
        TeamIndex { ids, entries, lookup }
    })
}

pub fn is_overlay_team(tid: &str) -> bool {
    team_index().ids.contains(tid)
}

/// Devuelve el id del overlay o None si el club no está en el proyecto.
pub fn map_team(name: &str, short: &str) -> Option<String> {
    let index = team_index();
    for raw in [name, short] {
        let key = key_of(raw);
        if key.is_empty() {
            continue;
        }
        if let Some(id) = index.lookup.get(&key) {
            return Some(id.clone());
        }
        for suffix in [" fc", " cf", " sc", " ac", " club"] {
            if let Some(prefix) = key.strip_suffix(suffix) {
                if let Some(id) = index.lookup.get(prefix) {
                    return Some(id.clone());
                }
            }
        }
    }
    let key = key_of(name);
    let a: HashSet<&str> = key.split_whitespace().collect();
    if a.is_empty() {
        return None;
    }
    let mut best: Option<String> = None;
    let mut best_score: f64 = 0.0;
    for (known, tid) in &index.entries {
        if known.is_empty() {
            continue;
        }
        let b: HashSet<&str> = known.split_whitespace().collect();
        if b.is_empty() {
            continue;
        }
        let inter = a.intersection(&b).count() as f64;
        let union = a.union(&b).count() as f64;
        let score = inter / union;
        if score > best_score {
            best = Some(tid.clone());
            best_score = score;
        }
    }
    if best_score >= 0.72 { best } else { None }
}

// --------------------------------------------------------------------------- //
// Competiciones prioritarias
// --------------------------------------------------------------------------- //

fn split_phase(raw: &str) -> String {
    static RX: OnceLock<Regex> = OnceLock::new();
    let rx = re(&RX, r"\s+[-–]\s+");
    let base = rx.split(raw).next().unwrap_or(raw).trim();
    if base.is_empty() { raw.to_string() } else { base.to_string() }
}

fn is_real_madrid_or_barca(name: &str) -> bool {
    matches!(norm(name).as_str(), "real madrid" | "barcelona")
}

/// Solo Champions, LaLiga, Premier, Supercopa y Copa del Rey (esta última
/// únicamente con Real Madrid o Barcelona).
pub fn is_priority_comp(comp: &Value, home_name: &str, away_name: &str) -> bool {
    let name_raw = comp
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| comp.get("display_name").and_then(|v| v.as_str()))
        .unwrap_or("")
        .trim();
    let base = split_phase(name_raw);
    let key = norm(&base);
    let country = norm(
        comp.get("country")
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    );
    if country == "spain" {
        if matches!(key.as_str(), "laliga" | "la liga" | "laliga ea sports") {
            return true;
        }
        if key == "copa del rey" {
            return is_real_madrid_or_barca(home_name) || is_real_madrid_or_barca(away_name);
        }
        if key.starts_with("supercopa") {
            return true;
        }
    }
    if country == "england" && key == "premier league" {
        return true;
    }
    if country == "europe" && matches!(key.as_str(), "champions league" | "uefa champions league") {
        return true;
    }
    false
}

fn comp_country(country: &str, name: &str) -> Option<&'static str> {
    match (country, name) {
        ("spain", "laliga") | ("spain", "la liga") | ("spain", "laliga ea sports")
        | ("spain", "primera division") => Some("laliga"),
        ("england", "premier league") => Some("premier"),
        ("italy", "serie a") => Some("seriea"),
        ("germany", "bundesliga") => Some("bundesliga"),
        ("france", "ligue 1") | ("france", "ligue 1 uber eats") => Some("ligue1"),
        _ => None,
    }
}

fn comp_world(name: &str) -> Option<&'static str> {
    match name {
        "champions league" | "uefa champions league" => Some("champions"),
        "europa league" | "uefa europa league" => Some("europa"),
        "conference league" | "uefa conference league" => Some("conference"),
        _ => None,
    }
}

pub fn map_comp(name: &str, display: &str, country: &str) -> (String, String) {
    let raw = if !name.trim().is_empty() {
        name.trim()
    } else if !display.trim().is_empty() {
        display.trim()
    } else {
        ""
    };
    let base = split_phase(raw);
    let clean_name = norm(raw);
    let clean_base = norm(&base);
    let clean_country = norm(country);
    if let Some(world) = comp_world(&clean_name).or_else(|| comp_world(&clean_base)) {
        return (world.to_string(), base);
    }
    if let Some(cid) = comp_country(&clean_country, &clean_name)
        .or_else(|| comp_country(&clean_country, &clean_base))
    {
        return (cid.to_string(), base);
    }
    ("otros".to_string(), base)
}

// --------------------------------------------------------------------------- //
// Utilidades de payload
// --------------------------------------------------------------------------- //

const CREST_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub fn crest_url(url: Option<&Value>) -> Option<String> {
    let raw = url?.as_str()?;
    let mut url = raw.trim().to_string();
    if url.is_empty() {
        return None;
    }
    if url.starts_with("//") {
        url = format!("https:{url}");
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        if let Ok(parsed) = url::Url::parse(&url) {
            let host = parsed.host_str().unwrap_or("").to_lowercase();
            if host == "flashscore.com" || host.ends_with(".flashscore.com") {
                return Some(format!(
                    "/api/crest?u={}",
                    utf8_percent_encode(&url, CREST_SET)
                ));
            }
        }
        return Some(url);
    }
    Some(url)
}

fn nonempty(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    if s.is_empty() { None } else { Some(s.to_string()) }
}

pub fn team_payload(side: Option<&Value>) -> Option<Value> {
    let side = side?.as_object()?;
    let side_v = Value::Object(side.clone());
    let name = nonempty(side_v.pointer("/name"))
        .or_else(|| nonempty(side_v.pointer("/short_name")))
        .unwrap_or_else(|| "Equipo".to_string());
    let short = nonempty(side_v.pointer("/short_name")).unwrap_or_default();
    Some(json!({
        "name": name,
        "short": short,
        "logo": crest_url(side_v.pointer("/logo")),
        "flashscore_id": side_v.pointer("/id").cloned().unwrap_or(Value::Null),
    }))
}

fn vstr<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn as_i64_opt(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        _ => None,
    }
}

pub fn round_number(row: &Value) -> Option<i64> {
    static RX: OnceLock<Regex> = OnceLock::new();
    let raw = match row.get("round") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let caps = re(&RX, r"(\d+)").captures(&raw)?;
    caps[1].parse::<i64>().ok()
}

pub fn stage_kind(stage_id: Option<i64>, status: &str) -> &'static str {
    if status == "finished" {
        if stage_id == Some(11) {
            return "PEN";
        }
        return "FT";
    }
    if status == "scheduled" {
        return "PRE";
    }
    if matches!(stage_id, Some(38) | Some(46)) {
        return "HT";
    }
    if stage_id == Some(7) {
        return "PEN";
    }
    if matches!(stage_id, Some(6) | Some(10)) {
        return "ET";
    }
    "LIVE"
}

/// (minuto, añadido, tramo). Reloj de pared menos descansos.
pub fn live_clock(row: &Value, now_ts: f64) -> (i64, i64, &'static str) {
    let start = iso_to_dt(row.get("start_time").and_then(|v| v.as_str()));
    let stage = as_i64_opt(row.get("stage_id"));
    let status = vstr(row, "status");
    let Some(start) = start else {
        return (0, 0, "1H");
    };
    let secs = now_ts - start.timestamp() as f64;
    let elapsed = (secs / 60.0).max(0.0);
    if status == "finished" {
        return if matches!(stage, Some(6) | Some(10) | Some(11)) {
            (120, 0, "FT")
        } else {
            (90, 0, "FT")
        };
    }
    match stage {
        Some(38) => {
            let extra = ((elapsed - 45.0).floor() as i64).clamp(0, 10);
            return (45, extra, "HT");
        }
        Some(46) => {
            // Descanso largo o espera de la reanudación.
            return if elapsed >= 105.0 {
                (90, ((elapsed - 105.0).floor() as i64).clamp(0, 15), "HT")
            } else if elapsed > 45.0 {
                (45, ((elapsed - 45.0).floor() as i64).clamp(0, 10), "HT")
            } else {
                (45, 0, "HT")
            };
        }
        Some(7) => {
            let extra = ((elapsed - 120.0).floor() as i64).clamp(0, 15);
            return (120, extra, "PEN");
        }
        Some(6) | Some(10) => {
            let m = elapsed - 20.0;
            if m > 120.0 {
                return (120, ((m - 120.0).floor() as i64).clamp(0, 10), "ET");
            }
            return ((m.floor() as i64).clamp(90, 120), 0, "ET");
        }
        Some(13) => {
            let m = elapsed - 15.0;
            if m > 90.0 {
                return (90, ((m - 90.0).floor() as i64).clamp(0, 15), "2H");
            }
            return ((m.floor() as i64).clamp(46, 90), 0, "2H");
        }
        _ => {}
    }
    // Primera parte (etapa 12 o etapa ausente/anómala): el minuto nunca pasa
    // de 45; el exceso se acumula aparte en `added`.
    if elapsed <= 45.0 {
        return (elapsed.floor() as i64, 0, "1H");
    }
    if elapsed <= 60.0 {
        return (45, ((elapsed - 45.0).floor() as i64).clamp(0, 10), "1H");
    }
    // Segunda parte con etapa desconocida: descontamos un descanso estándar.
    let m = elapsed - 15.0;
    if m > 90.0 {
        return (90, ((m - 90.0).floor() as i64).clamp(0, 15), "2H");
    }
    ((m.floor() as i64).clamp(46, 90), 0, "2H")
}

pub fn minute_value(text: Option<&Value>) -> i64 {
    static RX: OnceLock<Regex> = OnceLock::new();
    let s = match text {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    re(&RX, r"\d+")
        .find(&s)
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .unwrap_or(0)
}

pub fn make_short(name: &str) -> String {
    static RX: OnceLock<Regex> = OnceLock::new();
    let words: Vec<&str> = re(&RX, r"[^A-Za-z0-9]+")
        .split(name)
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return "EQP".to_string();
    }
    if words.len() == 1 {
        let w = words[0];
        let cut: String = w.chars().take(3).collect();
        return cut.to_uppercase();
    }
    words
        .iter()
        .take(3)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase()
}

fn reason_es(value: Option<&Value>) -> String {
    let raw = value
        .map(|v| match v {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        })
        .unwrap_or_default();
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    let mapped = match norm(text).as_str() {
        "foul" => "Falta",
        "tripping" => "Zancadilla",
        "injury" => "Lesión",
        "argument" => "Protesta",
        "unsportsmanlike conduct" => "Protesta",
        "bad language" => "Protesta",
        "roughing" => "Juego brusco",
        "diving" => "Simulación",
        "time wasting" => "Pérdida de tiempo",
        "holding" => "Agarre",
        "pushing" => "Empujón",
        "penalty" => "Penalti",
        "own goal" => "Propia puerta",
        "free kick" => "Falta directa",
        "corner" => "Córner",
        "handball" => "Mano",
        "second yellow card" => "2ª amarilla",
        "serious foul play" => "Juego peligroso",
        "violent conduct" => "Conducta violenta",
        _ => "",
    };
    if mapped.is_empty() { text.to_string() } else { mapped.to_string() }
}

fn event_kind(itype: &str) -> Option<&'static str> {
    match itype {
        "goal" => Some("goal"),
        "penalty" | "penalty goal" | "penalty scored" => Some("pen"),
        "penalty missed" | "penalty saved" => Some("pen_miss"),
        "own goal" => Some("own"),
        "yellow card" => Some("yellow"),
        "red card" | "yellow red card" | "second yellow card" => Some("red"),
        "var" | "var decision" => Some("var"),
        "disallowed goal" | "goal disallowed" => Some("disallowed"),
        _ => None,
    }
}

// --------------------------------------------------------------------------- //
// Incidencias
// --------------------------------------------------------------------------- //

/// Suplencias reales desde las alineaciones: jugador que entra y por quién sale.
fn map_substitutions(lineups: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<(String, i64, String, String)> = HashSet::new();
    for side in ["home", "away"] {
        let Some(groups) = lineups
            .get(side)
            .and_then(|s| s.get("groups"))
            .and_then(|g| g.as_array())
        else {
            continue;
        };
        for group in groups {
            let Some(players) = group.get("players").and_then(|p| p.as_array()) else {
                continue;
            };
            for player in players {
                let base_name = player
                    .pointer("/player/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let Some(incidents) = player.get("incidents").and_then(|i| i.as_array()) else {
                    continue;
                };
                for inc in incidents {
                    if inc.get("type").and_then(|v| v.as_str()) != Some("substitution_out") {
                        continue;
                    }
                    let in_name = inc
                        .pointer("/player/name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let out_name = base_name.clone();
                    if in_name.is_empty() {
                        continue;
                    }
                    let minute = minute_value(inc.get("minute"));
                    let key = (side.to_string(), minute, out_name.clone(), in_name.clone());
                    if seen.contains(&key) {
                        continue;
                    }
                    seen.insert(key);
                    let detail = if out_name.is_empty() {
                        "Entra".to_string()
                    } else {
                        format!("Entra por {out_name}")
                    };
                    out.push(json!({
                        "min": minute,
                        "type": "sub",
                        "side": side,
                        "player": in_name,
                        "out": out_name,
                        "detail": detail,
                    }));
                }
            }
        }
    }
    out
}

fn map_shootout(kicks: &[Value], pstats: &Value, pens: Option<[i64; 2]>) -> Vec<Value> {
    if kicks.is_empty() {
        return Vec::new();
    }
    let mut stats_by_player: HashMap<String, HashMap<String, f64>> = HashMap::new();
    if let Some(players) = pstats.get("players").and_then(|v| v.as_array()) {
        for player in players {
            let name = player
                .pointer("/player/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let mut values: HashMap<String, f64> = HashMap::new();
            if let Some(stats) = player.get("statistics").and_then(|v| v.as_array()) {
                for stat in stats {
                    let sid = stat.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    if sid == "PENALTY_SHOOTOUT_ATTEMPTS_SCORED"
                        || sid == "PENALTY_SHOOTOUT_ATTEMPTS_NOT_CONVERTED"
                    {
                        let num = stat.get("numeric_value").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        values.insert(sid.to_string(), num);
                    }
                }
            }
            if !values.is_empty() {
                stats_by_player.insert(norm(name), values);
            }
        }
    }
    let mut sides: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, kick) in kicks.iter().enumerate() {
        let side = kick.get("team").and_then(|v| v.as_str()).unwrap_or("");
        sides.entry(side).or_default().push(i);
    }
    let mut outcome: HashMap<usize, &'static str> = HashMap::new();
    for (side, side_kicks) in &sides {
        let mut known_scored: i64 = 0;
        let mut known_missed: i64 = 0;
        let mut unknown: Vec<usize> = Vec::new();
        for &i in side_kicks {
            let name = kicks[i]
                .pointer("/player/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let values = stats_by_player.get(&norm(name));
            let scored = values
                .and_then(|v| v.get("PENALTY_SHOOTOUT_ATTEMPTS_SCORED").copied())
                .unwrap_or(0.0);
            let missed = values
                .and_then(|v| v.get("PENALTY_SHOOTOUT_ATTEMPTS_NOT_CONVERTED").copied())
                .unwrap_or(0.0);
            if scored != 0.0 {
                outcome.insert(i, "Gol");
                known_scored += 1;
            } else if missed != 0.0 {
                outcome.insert(i, "Falló");
                known_missed += 1;
            } else {
                unknown.push(i);
            }
        }
        let total: Option<i64> = match pens {
            Some([h, _]) if *side == "home" => Some(h),
            Some([_, a]) if *side == "away" => Some(a),
            _ => None,
        };
        if let Some(total) = total {
            if unknown.len() == 1 {
                let attempts = side_kicks.len() as i64;
                let missing_scored = (total - known_scored).max(0);
                let missing_missed = ((attempts - total) - known_missed).max(0);
                if missing_scored + missing_missed == 1 {
                    outcome.insert(unknown[0], if missing_scored > 0 { "Gol" } else { "Falló" });
                }
            }
        }
    }
    let mut out = Vec::new();
    for (index, kick) in kicks.iter().enumerate() {
        let n = index + 1;
        out.push(json!({
            "min": 120 + n as i64,
            "pen": n as i64,
            "type": "shootout",
            "side": kick.get("team").cloned().unwrap_or(Value::Null),
            "player": kick.pointer("/player/name").and_then(|v| v.as_str()).unwrap_or(""),
            "detail": outcome.get(&index).copied().unwrap_or(""),
        }));
    }
    out
}

fn score_pair(inc: &Value) -> Option<[i64; 2]> {
    let hs = inc.get("home_score")?;
    let as_ = inc.get("away_score")?;
    if !hs.is_number() || !as_.is_number() {
        return None;
    }
    Some([as_i64_opt(Some(hs))?, as_i64_opt(Some(as_))?])
}

/// Mapea el resumen de Flashscore a la lista de eventos del overlay.
pub fn map_events(summary: &Value, lineups: Option<&Value>, pstats: Option<&Value>) -> Option<Vec<Value>> {
    let summary_empty = summary.as_object().map(|o| o.is_empty()).unwrap_or(true);
    let lineups_empty = lineups
        .map(|l| l.as_object().map(|o| o.is_empty()).unwrap_or(true))
        .unwrap_or(true);
    let pstats_empty = pstats
        .map(|p| p.as_object().map(|o| o.is_empty()).unwrap_or(true))
        .unwrap_or(true);
    if summary_empty && lineups_empty && pstats_empty {
        return None;
    }
    let empty_obj = json!({});
    let lineups_v = lineups.unwrap_or(&empty_obj);
    let pstats_v = pstats.unwrap_or(&empty_obj);
    let mut events: Vec<Value> = Vec::new();
    let mut kicks: Vec<Value> = Vec::new();
    let subs = map_substitutions(lineups_v);
    let sides_with_subs: HashSet<String> = subs
        .iter()
        .filter_map(|e| e.get("side").and_then(|v| v.as_str()).map(String::from))
        .collect();
    let mut last_score = [0i64, 0i64];
    if let Some(periods) = summary.get("periods").and_then(|v| v.as_array()) {
        for period in periods {
            let period_name = period.get("period").and_then(|v| v.as_str()).unwrap_or("");
            let is_shootout = norm(period_name).contains("penalt");
            let Some(incidents) = period.get("incidents").and_then(|v| v.as_array()) else {
                continue;
            };
            for inc in incidents {
                let team = inc.get("team").and_then(|v| v.as_str()).unwrap_or("");
                if team != "home" && team != "away" {
                    continue;
                }
                let raw_type = inc.get("type").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let itype = norm(&raw_type);
                let player = inc.pointer("/player/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let minute = if inc.get("minute_number").map(|v| v.is_number()).unwrap_or(false) {
                    as_i64_opt(inc.get("minute_number")).unwrap_or(0)
                } else {
                    minute_value(inc.get("minute"))
                };
                if is_shootout {
                    let has_player = inc
                        .get("player")
                        .map(|p| !p.is_null() && p.as_object().map(|o| !o.is_empty()).unwrap_or(true))
                        .unwrap_or(false);
                    if has_player {
                        kicks.push(inc.clone());
                    }
                    continue;
                }
                if matches!(
                    itype.as_str(),
                    "substitution out"
                        | "substitution in"
                        | "substitution"
                        | "substitution - out"
                        | "substitution - in"
                ) {
                    if matches!(itype.as_str(), "substitution out" | "substitution - out")
                        && !player.is_empty()
                        && !sides_with_subs.contains(team)
                    {
                        events.push(json!({
                            "min": minute,
                            "type": "sub",
                            "side": team,
                            "player": player,
                            "out": player,
                            "detail": "Sale",
                        }));
                    }
                    continue;
                }
                if itype == "penalty awarded" {
                    let mut scored = false;
                    if let Some(pair) = score_pair(inc) {
                        let idx = if team == "home" { 0 } else { 1 };
                        scored = pair[idx] > last_score[idx];
                        last_score = pair;
                    }
                    events.push(json!({
                        "min": minute,
                        "type": if scored { "pen" } else { "penalty_awarded" },
                        "side": team,
                        "player": player,
                        "detail": "Penalti",
                    }));
                    continue;
                }
                if raw_type.is_empty() || matches!(itype.as_str(), "medical" | "water break" | "corner" | "offside") {
                    continue;
                }
                let kind = event_kind(&itype).unwrap_or("other");
                let mut detail = String::new();
                let raw_reason = inc.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                let raw_reason_norm = norm(raw_reason);
                let reason = reason_es(inc.get("reason"));
                if matches!(kind, "goal" | "pen" | "own") {
                    let assist = inc.pointer("/assist_player/name").and_then(|v| v.as_str()).unwrap_or("");
                    if !assist.is_empty() {
                        detail = format!("Asist. {assist}");
                    }
                    if kind == "own" && detail.is_empty() {
                        detail = "Propia puerta".to_string();
                    }
                    if !reason.is_empty() && raw_reason_norm != "regular play" && !raw_reason_norm.is_empty() {
                        if detail.is_empty() {
                            detail = reason;
                        } else {
                            detail = format!("{detail} · {reason}");
                        }
                    }
                } else if matches!(kind, "yellow" | "red" | "var" | "disallowed" | "pen_miss") {
                    detail = reason;
                } else if kind == "other" {
                    if !reason.is_empty() && reason != raw_type {
                        detail = format!("{raw_type} · {reason}");
                    } else {
                        detail = raw_type.clone();
                    }
                }
                if let Some(pair) = score_pair(inc) {
                    last_score = pair;
                }
                events.push(json!({
                    "min": minute,
                    "type": kind,
                    "side": team,
                    "player": player,
                    "detail": detail,
                }));
            }
        }
    }
    events.extend(subs);
    let pens = match (
        summary.get("home_pens").and_then(|v| as_i64_opt(Some(v))),
        summary.get("away_pens").and_then(|v| as_i64_opt(Some(v))),
    ) {
        (Some(h), Some(a)) => Some([h, a]),
        _ => None,
    };
    events.extend(map_shootout(&kicks, pstats_v, pens));
    events.sort_by_key(|e| e.get("min").and_then(|v| v.as_i64()).unwrap_or(0));
    Some(events)
}

fn is_goal_event(e: &Value) -> bool {
    matches!(
        e.get("type").and_then(|v| v.as_str()),
        Some("goal") | Some("pen") | Some("penalty") | Some("own") | Some("og")
    )
}

fn event_key(e: &Value) -> String {
    let f = |k: &str| {
        e.get(k)
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    };
    format!("{}|{}|{}|{}|{}", f("type"), f("min"), f("side"), f("player"), f("detail"))
}

/// Un gol antiguo está explicado si la lista nueva trae un VAR/anulado del
/// mismo lado y jugador o minuto cercano.
fn goal_overturned(old: &Value, fresh: &[Value]) -> bool {
    let side = old.get("side").and_then(|v| v.as_str()).unwrap_or("");
    let player = old.get("player").and_then(|v| v.as_str()).unwrap_or("");
    let min = old.get("min").and_then(|v| v.as_i64()).unwrap_or(0);
    fresh.iter().any(|n| {
        let t = n.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if !matches!(t, "disallowed" | "anulado" | "var") {
            return false;
        }
        let ns = n.get("side").and_then(|v| v.as_str()).unwrap_or("");
        let np = n.get("player").and_then(|v| v.as_str()).unwrap_or("");
        let nm = n.get("min").and_then(|v| v.as_i64()).unwrap_or(0);
        ns == side
            && nm >= min.saturating_sub(1)
            && ((!np.is_empty() && !player.is_empty() && norm(np) == norm(player))
                || (nm - min).abs() <= 2)
    })
}

/// Fusiona las incidencias reales con las ya mostradas para que un corte
/// pasajero del feed no haga desaparecer y reaparecer goles en bucle.
pub fn merge_events(prev: &[Value], fresh: Vec<Value>) -> Vec<Value> {
    if prev.is_empty() {
        return fresh;
    }
    let incident_count = |list: &[Value]| {
        list.iter()
            .filter(|e| {
                !matches!(
                    e.get("type").and_then(|v| v.as_str()),
                    Some("sub") | Some("shootout")
                )
            })
            .count()
    };
    if incident_count(&fresh) == 0 && incident_count(prev) > 0 {
        // Solo llegaron suplencias (o nada): conservar las incidencias previas.
        let mut merged = prev.to_vec();
        let keys: HashSet<String> = prev.iter().map(event_key).collect();
        for e in &fresh {
            if !keys.contains(&event_key(e)) {
                merged.push(e.clone());
            }
        }
        merged.sort_by_key(|e| e.get("min").and_then(|v| v.as_i64()).unwrap_or(0));
        return merged;
    }
    let prev_goals = prev.iter().filter(|e| is_goal_event(e)).count();
    let fresh_goals = fresh.iter().filter(|e| is_goal_event(e)).count();
    if fresh_goals >= prev_goals {
        return fresh;
    }
    let mut out = fresh.clone();
    let keys: HashSet<String> = fresh.iter().map(event_key).collect();
    let mut out_goals = fresh_goals;
    for e in prev.iter().filter(|e| is_goal_event(e)) {
        if keys.contains(&event_key(e)) || goal_overturned(e, &fresh) {
            continue;
        }
        out.push(e.clone());
        out_goals += 1;
    }
    if out_goals <= fresh_goals {
        return fresh;
    }
    out.sort_by_key(|e| e.get("min").and_then(|v| v.as_i64()).unwrap_or(0));
    out
}

// --------------------------------------------------------------------------- //
// Texto de fase / sede / tabla / estadísticas
// --------------------------------------------------------------------------- //

pub fn clean_venue(value: &str) -> String {
    static RX_WS: OnceLock<Regex> = OnceLock::new();
    static RX_PREFIX: OnceLock<Regex> = OnceLock::new();
    let collapsed = re(&RX_WS, r"\s+").replace_all(value, " ");
    let text = collapsed.trim();
    let text = re(&RX_PREFIX, r"(?i)^(neutral location|neutral venue)\s*[-–]\s*").replace(text, "");
    let text = text.to_string();
    if matches!(
        norm(&text).as_str(),
        "first leg" | "second leg" | "leg 1" | "leg 2" | "1st leg" | "2nd leg"
    ) {
        return String::new();
    }
    text.trim_end_matches('.').trim().to_string()
}

fn phase_word(normalized: &str) -> Option<&'static str> {
    match normalized {
        "play offs" | "playoffs" => Some("PLAY OFFS"),
        "semi finals" => Some("SEMIFINALES"),
        "quarter finals" => Some("CUARTOS"),
        "round of 16" => Some("OCTAVOS"),
        "final" => Some("FINAL"),
        "apertura" => Some("APERTURA"),
        "clausura" => Some("CLAUSURA"),
        _ => None,
    }
}

fn split_phase_parts(label: &str) -> Vec<String> {
    static RX: OnceLock<Regex> = OnceLock::new();
    re(&RX, r"\s*[-–]\s*")
        .split(label)
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn phase_label(label: &str) -> String {
    split_phase_parts(label)
        .into_iter()
        .map(|p| phase_word(&norm(&p)).map(String::from).unwrap_or_else(|| p.to_uppercase()))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn phase_short(label: &str) -> String {
    let parts = split_phase_parts(label);
    let Some(last) = parts.last() else {
        return String::new();
    };
    let mapped = phase_word(&norm(last)).map(String::from).unwrap_or_else(|| last.to_uppercase());
    mapped.chars().take(12).collect()
}

pub fn parse_round(label: &str) -> Option<i64> {
    static RX: OnceLock<Regex> = OnceLock::new();
    static RX_FULL: OnceLock<Regex> = OnceLock::new();
    let normalized = norm(label);
    if let Some(caps) = re(&RX, r"(?:round|jornada|matchday)\s*(\d+)").captures(&normalized) {
        return caps[1].parse::<i64>().ok();
    }
    let full = re(&RX_FULL, r"^\s*(\d+)\s*$");
    full.captures(label).and_then(|c| c[1].parse::<i64>().ok())
}

pub fn merge_teams(base: &[Value], extra: &[Value]) -> Vec<Value> {
    let mut order: Vec<String> = Vec::new();
    let mut merged: HashMap<String, Value> = HashMap::new();
    for t in base {
        let Some(id) = t.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        if !merged.contains_key(id) {
            order.push(id.to_string());
        }
        merged.insert(id.to_string(), t.clone());
    }
    for team in extra {
        let Some(id) = team.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        match merged.get_mut(id) {
            None => {
                order.push(id.to_string());
                merged.insert(id.to_string(), team.clone());
            }
            Some(old) => {
                let old_src = old.get("src").map(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)).unwrap_or(false);
                let new_src = team.get("src").map(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)).unwrap_or(false);
                if !old_src && new_src {
                    old["src"] = team.get("src").cloned().unwrap_or(Value::Null);
                }
                let old_short = old.get("short").map(|v| v.as_str().map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false);
                let new_short = team.get("short").map(|v| v.as_str().map(|s| !s.is_empty()).unwrap_or(false)).unwrap_or(false);
                if !old_short && new_short {
                    old["short"] = team.get("short").cloned().unwrap_or(Value::Null);
                }
            }
        }
    }
    order.into_iter().filter_map(|id| merged.remove(&id)).collect()
}

const ZONE_CODES: &[(&str, &str)] = &[
    ("q1", "ucl"),
    ("q2", "uel"),
    ("q3", "uecl"),
    ("q4", "uecl"),
    ("p1", "ucl"),
    ("p2", "uel"),
    ("p3", "uecl"),
    ("r1", "rel"),
    ("r2", "rel"),
    ("r3", "rel"),
];

/// Tabla real -> filas del overlay + equipos ad-hoc que haya que registrar.
pub fn map_table(data: &Value) -> (Option<Vec<Value>>, Vec<Value>) {
    static RX_HEX: OnceLock<Regex> = OnceLock::new();
    let rows: Vec<Value> = match data.get("standings").and_then(|v| v.as_array()) {
        Some(r) => r.clone(),
        None => return (None, Vec::new()),
    };
    if rows.len() < 4 {
        return (None, Vec::new());
    }
    let mut out: Vec<Value> = Vec::new();
    let mut extra_order: Vec<String> = Vec::new();
    let mut extra: HashMap<String, Value> = HashMap::new();
    for row in rows {
        let team = row.get("team").cloned().unwrap_or_else(|| json!({}));
        let name = team.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let short_name = team.get("short_name").and_then(|v| v.as_str()).unwrap_or("");
        let tid = map_team(name, short_name).unwrap_or_else(|| slugify(name));
        let colour_full = row.get("zone_colour").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let colour = colour_full.trim_start_matches('#');
        let zone_raw = row.get("zone").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
        let mut zone: String = if matches!(zone_raw.as_str(), "ucl" | "uel" | "uecl" | "rel") {
            zone_raw.clone()
        } else {
            ZONE_CODES
                .iter()
                .find(|(k, _)| *k == zone_raw)
                .map(|(_, v)| v.to_string())
                .unwrap_or_default()
        };
        if zone.is_empty() {
            if zone_raw.starts_with("q1") || zone_raw.starts_with("p1") {
                zone = "ucl".to_string();
            } else if zone_raw.starts_with("q2") {
                zone = "uel".to_string();
            } else if zone_raw.starts_with("q3") {
                zone = "uecl".to_string();
            } else if zone_raw.starts_with('r') || zone_raw.starts_with("releg") {
                zone = "rel".to_string();
            }
        }
        let rank = row
            .get("rank")
            .and_then(|v| as_i64_opt(Some(v)))
            .filter(|v| *v != 0)
            .unwrap_or(out.len() as i64 + 1);
        let pj = row.get("matches_played").and_then(|v| as_i64_opt(Some(v))).filter(|v| *v != 0).unwrap_or(0);
        let dg = row.get("goal_difference").and_then(|v| as_i64_opt(Some(v))).filter(|v| *v != 0).unwrap_or(0);
        let pts = row.get("points").and_then(|v| as_i64_opt(Some(v))).filter(|v| *v != 0).unwrap_or(0);
        let zone_color = if re(&RX_HEX, r"^[0-9a-fA-F]{6}$").is_match(colour) {
            format!("#{colour}")
        } else {
            String::new()
        };
        out.push(json!({
            "team": tid,
            "rank": rank,
            "pj": pj,
            "dg": dg,
            "pts": pts,
            "zone": zone,
            "zoneColor": zone_color,
        }));
        if !is_overlay_team(&tid) && !extra.contains_key(&tid) {
            let short = short_name.to_string();
            extra_order.push(tid.clone());
            extra.insert(
                tid.clone(),
                json!({
                    "id": tid,
                    "name": name,
                    "short": if short.is_empty() { make_short(name) } else { short },
                    "src": crest_url(team.get("logo")),
                    "leagues": [],
                }),
            );
        }
    }
    if out.len() < 4 {
        return (None, Vec::new());
    }
    let extra_list = extra_order.into_iter().filter_map(|id| extra.remove(&id)).collect();
    (Some(out), extra_list)
}

fn stat_key(name: &str) -> Option<&'static str> {
    match name {
        "ball possession" => Some("possession"),
        "total shots" => Some("shots"),
        "shots on target" => Some("onTarget"),
        "corner kicks" => Some("corners"),
        "fouls" => Some("fouls"),
        "expected goals xg" => Some("xg"),
        _ => None,
    }
}

pub fn map_stats(stats: &Value) -> Option<Value> {
    let periods = stats.get("periods").and_then(|v| v.as_array())?;
    let first = periods.first()?;
    let groups = first.get("groups").and_then(|v| v.as_array())?;
    let mut out = Map::new();
    for group in groups {
        let Some(rows) = group.get("statistics").and_then(|v| v.as_array()) else {
            continue;
        };
        for row in rows {
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let Some(key) = stat_key(&norm(name)) else {
                continue;
            };
            if out.contains_key(key) {
                continue;
            }
            let hv = row.get("home_value").filter(|v| !v.is_null()).cloned();
            let av = row.get("away_value").filter(|v| !v.is_null()).cloned();
            if let (Some(hv), Some(av)) = (hv, av) {
                out.insert(key.to_string(), json!([hv, av]));
            }
        }
    }
    if out.is_empty() {
        return None;
    }
    for key in ["possession", "shots", "onTarget", "corners", "fouls"] {
        out.entry(key.to_string()).or_insert_with(|| json!([0, 0]));
    }
    Some(Value::Object(out))
}

// --------------------------------------------------------------------------- //
// Fila normalizada y patch
// --------------------------------------------------------------------------- //

/// Normaliza una fila del feed diario al shape que usa el tracker.
pub fn normalize_row(row: &Value, comp: &Value, now: f64) -> Value {
    let (minute, added, half) = live_clock(row, now);
    let home = team_payload(row.get("home")).unwrap_or_else(|| json!({"name": "Local", "short": ""}));
    let away = team_payload(row.get("away")).unwrap_or_else(|| json!({"name": "Visitante", "short": ""}));
    let home_name = row.pointer("/home/name").and_then(|v| v.as_str()).unwrap_or("");
    let home_short = row.pointer("/home/short_name").and_then(|v| v.as_str()).unwrap_or("");
    let away_name = row.pointer("/away/name").and_then(|v| v.as_str()).unwrap_or("");
    let away_short = row.pointer("/away/short_name").and_then(|v| v.as_str()).unwrap_or("");
    let home_id = map_team(home_name, home_short);
    let away_id = map_team(away_name, away_short);
    let comp_name_raw = comp.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let comp_display = comp.get("display_name").and_then(|v| v.as_str()).unwrap_or("");
    let comp_country = comp.pointer("/country/name").and_then(|v| v.as_str()).unwrap_or("");
    let (comp_id, comp_name) = map_comp(comp_name_raw, comp_display, comp_country);
    let comp_raw = comp_name_raw.trim();
    let comp_base = split_phase(comp_raw);
    let comp_suffix = if comp_raw != comp_base {
        comp_raw
            .strip_prefix(&comp_base)
            .unwrap_or("")
            .trim_matches(|c| c == ' ' || c == '-' || c == '–')
            .to_string()
    } else {
        String::new()
    };
    let mut priority = if comp_id != "otros" { 0 } else { 1 };
    if home_id.is_some() && away_id.is_some() {
        priority = -1;
    }
    let mut home_obj = home;
    if let Some(o) = home_obj.as_object_mut() {
        o.insert("overlayId".to_string(), json!(home_id));
    }
    let mut away_obj = away;
    if let Some(o) = away_obj.as_object_mut() {
        o.insert("overlayId".to_string(), json!(away_id));
    }
    let status_raw = row.get("status").and_then(|v| v.as_str()).unwrap_or("");
    let stage_id = as_i64_opt(row.get("stage_id"));
    // Un partido en juego no puede etiquetarse como cancelado/aplazado aunque
    // el feed parpadee con un stage_id anómalo mientras se actualiza un gol o
    // una revisión del VAR.
    let mut stage_label = row.get("stage").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if status_raw == "live"
        && matches!(
            stage_id,
            Some(4) | Some(5) | Some(9) | Some(37) | Some(42) | Some(43) | Some(45)
        )
    {
        stage_label = "Live".to_string();
    }
    let score = [
        as_i64_opt(row.get("home_score")).unwrap_or(0),
        as_i64_opt(row.get("away_score")).unwrap_or(0),
    ];
    json!({
        "id": row.get("id").cloned().unwrap_or(Value::Null),
        "link": row.get("link").cloned().unwrap_or(Value::Null),
        "comp": comp_id,
        "compName": comp_name,
        "compLogo": crest_url(comp.get("logo")),
        "compLink": comp.get("link").cloned().unwrap_or(Value::Null),
        "phaseRaw": comp_suffix,
        "priority": priority,
        "isLive": status_raw == "live",
        "home": home_obj,
        "away": away_obj,
        "score": score,
        "minute": minute,
        "added": added,
        "half": half,
        "status": stage_kind(stage_id, status_raw),
        "stage": stage_label,
        "stage_id": row.get("stage_id").cloned().unwrap_or(Value::Null),
        "round": round_number(row),
        "startTime": row.get("start_time").cloned().unwrap_or(Value::Null),
        "raw": row.clone(),
    })
}

/// Construye el patch base (sin events/stats/table) para un partido elegido.
pub fn build_patch(match_v: &Value, summary: &Value, details: &Value, now: f64) -> Value {
    let raw = match_v.get("raw").cloned().unwrap_or_else(|| json!({}));
    let home = match_v.get("home").cloned().unwrap_or_else(|| json!({}));
    let away = match_v.get("away").cloned().unwrap_or_else(|| json!({}));
    let home_name = home.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let away_name = away.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let home_id = home
        .get("overlayId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| slugify(home_name));
    let away_id = away
        .get("overlayId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| slugify(away_name));
    let comp_id = match_v.get("comp").and_then(|v| v.as_str()).unwrap_or("otros").to_string();
    let mut teams: Vec<Value> = Vec::new();
    for (tid, src) in [(&home_id, &home), (&away_id, &away)] {
        if is_overlay_team(tid) {
            continue;
        }
        let src_name = src.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let src_short = src.get("short").and_then(|v| v.as_str()).unwrap_or("");
        let name = if src_name.is_empty() { tid.clone() } else { src_name.to_string() };
        let short = if !src_short.is_empty() {
            src_short.to_string()
        } else if !src_name.is_empty() {
            make_short(src_name)
        } else {
            make_short(tid)
        };
        let src_logo = src.get("logo").cloned().filter(|v| !v.is_null());
        teams.push(json!({
            "id": tid,
            "name": name,
            "short": short,
            "src": src_logo,
            "leagues": [],
        }));
    }
    let status = match_v.get("status").and_then(|v| v.as_str()).unwrap_or("LIVE");
    let clock = json!({
        "at": (now * 1000.0) as i64,
        "minute": as_i64_opt(match_v.get("minute")).unwrap_or(0),
        "added": as_i64_opt(match_v.get("added")).unwrap_or(0),
        "half": match_v.get("half").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("1H"),
        "running": status == "LIVE",
    });
    let phase_raw = details
        .get("round")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| match_v.get("phaseRaw").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string();
    let parsed_round = parse_round(&phase_raw).filter(|v| *v != 0);
    let round_no = parsed_round.or_else(|| as_i64_opt(match_v.get("round")).filter(|v| *v != 0));
    let phase = if parsed_round.is_some() { String::new() } else { phase_raw };
    let venue = clean_venue(
        summary
            .get("venue")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| details.get("venue").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
            .unwrap_or(""),
    );
    let pens = match (
        summary.get("home_pens").and_then(|v| as_i64_opt(Some(v))),
        summary.get("away_pens").and_then(|v| as_i64_opt(Some(v))),
    ) {
        (Some(h), Some(a)) => json!([h, a]),
        _ => Value::Null,
    };
    let start_time = raw.get("start_time").and_then(|v| v.as_str());
    let date = if start_time.is_some() { fmt_date(iso_to_dt(start_time)) } else { String::new() };
    let kickoff = if raw.get("start_time").map(|v| !v.is_null()).unwrap_or(false) {
        kickoff_local(iso_to_dt(start_time))
    } else {
        String::new()
    };
    let score = match_v.get("score").cloned().unwrap_or_else(|| json!([0, 0]));
    let mut patch = Map::new();
    patch.insert("home".into(), json!(home_id));
    patch.insert("away".into(), json!(away_id));
    patch.insert("teams".into(), Value::Array(teams));
    patch.insert("comp".into(), json!(comp_id));
    patch.insert(
        "compName".into(),
        json!(match_v.get("compName").and_then(|v| v.as_str()).unwrap_or("")),
    );
    patch.insert("compLogo".into(), match_v.get("compLogo").cloned().unwrap_or(Value::Null));
    patch.insert("score".into(), score);
    patch.insert("minute".into(), json!(as_i64_opt(match_v.get("minute")).unwrap_or(0)));
    patch.insert("added".into(), json!(as_i64_opt(match_v.get("added")).unwrap_or(0)));
    patch.insert("status".into(), json!(status));
    patch.insert("pens".into(), pens);
    patch.insert("venue".into(), json!(venue));
    patch.insert("phase".into(), json!(if phase.is_empty() { String::new() } else { phase_label(&phase) }));
    patch.insert(
        "phaseShort".into(),
        json!(if phase.is_empty() { String::new() } else { phase_short(&phase) }),
    );
    patch.insert("date".into(), json!(date));
    patch.insert("kickoff".into(), json!(kickoff));
    patch.insert("clock".into(), clock);
    patch.insert(
        "live".into(),
        json!({
            "id": match_v.get("id").cloned().unwrap_or(Value::Null),
            "link": match_v.get("link").cloned().unwrap_or(Value::Null),
            "stage": match_v.get("stage").cloned().unwrap_or(Value::Null),
        }),
    );
    patch.insert("round".into(), json!(round_no));
    Value::Object(patch)
}
