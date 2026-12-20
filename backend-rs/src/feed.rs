//! Cliente HTTP y parsers de los endpoints de Flashscore usados por el backend:
//! lista del día (`f_`), resumen de incidencias (`df_sui_` + `dc_`), ficha del
//! partido (página HTML con `window.environment`), alineaciones (`dlie2`),
//! estadísticas (`df_st_`), estadísticas por jugador (`epmsse`/`epmsd`) y
//! clasificación de la competición (`to_`).

use crate::util::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const FEED: &str = "https://global.flashscore.ninja/2/x/feed/";
const GQL: &str = "https://2.ds.lsapp.eu/pq_graphql";

pub const SPORTS: &[(i64, &str, &str)] = &[
    (1, "football", "Football"),
    (2, "tennis", "Tennis"),
    (3, "basketball", "Basketball"),
    (4, "hockey", "Hockey"),
    (5, "american-football", "American Football"),
    (6, "baseball", "Baseball"),
    (7, "handball", "Handball"),
    (8, "rugby-union", "Rugby Union"),
    (9, "floorball", "Floorball"),
    (10, "bandy", "Bandy"),
    (11, "futsal", "Futsal"),
    (12, "volleyball", "Volleyball"),
    (13, "cricket", "Cricket"),
    (14, "darts", "Darts"),
    (15, "snooker", "Snooker"),
    (16, "boxing", "Boxing"),
    (17, "beach-volleyball", "Beach Volleyball"),
    (18, "aussie-rules", "Aussie Rules"),
    (19, "rugby-league", "Rugby League"),
    (21, "badminton", "Badminton"),
    (22, "water-polo", "Water Polo"),
    (23, "golf", "Golf"),
    (24, "field-hockey", "Field Hockey"),
    (25, "table-tennis", "Table Tennis"),
    (26, "beach-soccer", "Beach Soccer"),
    (28, "mma", "MMA"),
    (29, "netball", "Netball"),
    (30, "pesapallo", "Pesäpallo"),
    (31, "motorsport", "Motorsport"),
    (34, "cycling", "Cycling"),
    (35, "horse-racing", "Horse Racing"),
    (36, "esports", "eSports"),
    (37, "winter-sports", "Winter Sports"),
    (38, "ski-jumping", "Ski Jumping"),
    (39, "alpine-skiing", "Alpine Skiing"),
    (41, "biathlon", "Biathlon"),
    (42, "kabaddi", "Kabaddi"),
];

pub fn sport_ref(sport_id: i64) -> Value {
    if let Some((id, slug, name)) = SPORTS.iter().find(|(id, _, _)| *id == sport_id) {
        json!({"id": id, "name": name, "slug": slug})
    } else {
        Value::Null
    }
}

const STAGES: &[(i64, &str)] = &[
    (1, "Scheduled"),
    (2, "Live"),
    (3, "Finished"),
    (4, "Postponed"),
    (5, "Cancelled"),
    (6, "Extra Time"),
    (7, "Penalties"),
    (8, "Finished / retired"),
    (9, "Walkover"),
    (10, "After Extra Time"),
    (11, "After Penalties"),
    (12, "1st Half"),
    (13, "2nd Half"),
    (17, "Set 1"),
    (18, "Set 2"),
    (19, "Set 3"),
    (20, "Set 4"),
    (21, "Set 5"),
    (22, "1st Quarter"),
    (23, "2nd Quarter"),
    (24, "3rd Quarter"),
    (25, "4th Quarter"),
    (26, "1st Inns"),
    (27, "2nd Inns"),
    (36, "Interrupted"),
    (37, "Abandoned"),
    (38, "Half Time"),
    (42, "Awaiting updates"),
    (43, "Delayed"),
    (45, "To finish"),
    (46, "Break Time"),
    (54, "Awarded"),
    (333, "Lunch"),
    (334, "Tea"),
    (335, "Medical timeout"),
];

pub fn stage_name(stage_id: Option<i64>) -> Option<&'static str> {
    let id = stage_id?;
    STAGES.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

pub fn status_of(bucket: Option<i64>) -> Option<&'static str> {
    match bucket? {
        1 => Some("scheduled"),
        2 => Some("live"),
        3 => Some("finished"),
        _ => None,
    }
}

// ---- HTTP ---------------------------------------------------------------------------

fn http() -> &'static reqwest::blocking::Client {
    static CLIENT: OnceLock<reqwest::blocking::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(45))
            .connect_timeout(Duration::from_secs(15))
            .gzip(true)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .expect("cliente HTTP")
    })
}

fn sign() -> &'static Mutex<String> {
    static SIGN: OnceLock<Mutex<String>> = OnceLock::new();
    SIGN.get_or_init(|| Mutex::new("SW9D1eZo".to_string()))
}

fn refresh_sign() {
    static RX: OnceLock<Regex> = OnceLock::new();
    let rx = re(&RX, r#"feed_sign\s*[:=]\s*["']([A-Za-z0-9_-]{4,32})["']"#);
    if let Ok(resp) = http()
        .get(format!("{SITE}/"))
        .header("accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .header("accept-language", "en-US,en;q=0.9")
        .send()
    {
        if let Ok(text) = resp.text() {
            if let Some(caps) = rx.captures(&text) {
                if let Ok(mut guard) = sign().lock() {
                    *guard = caps[1].to_string();
                }
            }
        }
    }
}

/// GET a un feed `global.flashscore.ninja/2/x/feed/<name>`; "" significa "sin datos".
pub fn get_feed(name: &str, optional: bool) -> Result<String, String> {
    let url = format!("{FEED}{name}");
    let mut refreshed = false;
    let mut last = String::new();
    for attempt in 1..=3 {
        let sig = sign().lock().map(|g| g.clone()).unwrap_or_else(|_| "SW9D1eZo".to_string());
        let res = http()
            .get(&url)
            .header("accept", "*/*")
            .header("accept-language", "en-US,en;q=0.9")
            .header("referer", format!("{SITE}/"))
            .header("origin", SITE)
            .header("x-fsign", sig)
            .send();
        match res {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 204 {
                    return Ok(String::new());
                }
                if status == 404 {
                    return if optional { Ok(String::new()) } else { Err(format!("feed {name} not found")) };
                }
                if matches!(status, 401 | 403 | 429) {
                    last = format!("HTTP {status} on feed {name}");
                    if !refreshed {
                        refreshed = true;
                        refresh_sign();
                    }
                } else if status == 400 {
                    return Err(format!("upstream rejected feed {name}"));
                } else if status >= 500 || status != 200 {
                    last = format!("HTTP {status} on feed {name}");
                } else {
                    let text = resp.text().unwrap_or_default();
                    let trimmed = text.trim();
                    if trimmed.is_empty() || trimmed == "0" || trimmed == "A1÷¬~" {
                        return Ok(String::new());
                    }
                    return Ok(text);
                }
            }
            Err(e) => last = format!("request failed: {e}"),
        }
        if attempt < 3 {
            std::thread::sleep(Duration::from_millis(400 * attempt as u64));
        }
    }
    Err(last)
}

/// GET a una persisted query de GraphQL; devuelve `data` o error.
pub fn get_graphql(hash: &str, params: &[(&str, &str)]) -> Result<Value, String> {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("_hash", hash);
    for (k, v) in params {
        ser.append_pair(k, v);
    }
    let url = format!("{GQL}?{}", ser.finish());
    let mut last = String::new();
    for attempt in 1..=3 {
        let res = http()
            .get(&url)
            .header("accept", "*/*")
            .header("accept-language", "en-US,en;q=0.9")
            .header("referer", format!("{SITE}/"))
            .header("origin", SITE)
            .send();
        match res {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 404 {
                    return Err(format!("graphql {hash} not found"));
                }
                if status == 400 {
                    return Err(format!("upstream rejected graphql {hash}"));
                }
                if matches!(status, 401 | 403 | 429) || status >= 500 || status != 200 {
                    last = format!("HTTP {status} on graphql {hash}");
                } else {
                    let body = resp.text().unwrap_or_default();
                    let trimmed = body.trim_start();
                    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
                        return Err(format!("graphql {hash} returned HTML, not JSON"));
                    }
                    let payload: Value = match serde_json::from_str(&body) {
                        Ok(v) => v,
                        Err(_) => return Err(format!("could not parse JSON from graphql {hash}")),
                    };
                    if let Some(errors) = payload.get("errors").and_then(|e| e.as_array()) {
                        let has_data = payload.get("data").map(|d| !d.is_null()).unwrap_or(false);
                        if !errors.is_empty() && !has_data {
                            let msg = errors
                                .first()
                                .and_then(|e| e.get("message"))
                                .and_then(|m| m.as_str())
                                .unwrap_or("query failed");
                            return Err(format!("graphql {hash} failed: {msg}"));
                        }
                    }
                    return Ok(payload.get("data").cloned().unwrap_or_else(|| json!({})));
                }
            }
            Err(e) => last = format!("request failed: {e}"),
        }
        if attempt < 3 {
            std::thread::sleep(Duration::from_millis(400 * attempt as u64));
        }
    }
    Err(last)
}

pub fn get_graphql_optional(hash: &str, params: &[(&str, &str)]) -> Value {
    match get_graphql(hash, params) {
        Ok(data) if !data.is_null() => data,
        _ => json!({}),
    }
}

/// GET a una página de flashscore.com; `expect` debe aparecer en la URL final.
pub fn get_page(path: &str, expect: Option<&str>) -> Result<String, String> {
    let url = format!("{SITE}{path}");
    let mut last = String::new();
    for attempt in 1..=3 {
        let res = http()
            .get(&url)
            .header(
                "accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
            )
            .header("accept-language", "en-US,en;q=0.9")
            .header("upgrade-insecure-requests", "1")
            .send();
        match res {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 404 {
                    return Err(format!("{path} not found"));
                }
                if status == 400 {
                    return Err(format!("upstream rejected {path}"));
                }
                if matches!(status, 401 | 403 | 429) || status >= 500 || status != 200 {
                    last = format!("HTTP {status} on {path}");
                } else {
                    let final_url = resp.url().to_string();
                    if let Some(exp) = expect {
                        if !final_url.contains(exp) {
                            return Err(format!("{path} not found"));
                        }
                    }
                    return Ok(resp.text().unwrap_or_default());
                }
            }
            Err(e) => last = format!("request failed: {e}"),
        }
        if attempt < 3 {
            std::thread::sleep(Duration::from_millis(400 * attempt as u64));
        }
    }
    Err(last)
}

/// El objeto `window.environment = {...}` de una página (emparejado por llaves).
pub fn page_environment(html: &str) -> Value {
    js_object(html, "window.environment")
}

fn js_object(html: &str, marker: &str) -> Value {
    let Some(start) = html.find(marker) else {
        return json!({});
    };
    let Some(open_rel) = html[start..].find('{') else {
        return json!({});
    };
    let open = start + open_rel;
    let bytes = html.as_bytes();
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut i = open;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' && in_string {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if !in_string {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&html[open..=i]).unwrap_or_else(|_| json!({}));
                }
            }
        }
        i += 1;
    }
    json!({})
}

/// Para el proxy /api/crest: descarga un escudo con cabeceras de navegador.
pub fn fetch_crest(url: &str) -> Result<(Vec<u8>, String), String> {
    let resp = http()
        .get(url)
        .timeout(Duration::from_secs(12))
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .header("Referer", "https://www.flashscore.com/")
        .header("Accept", "image/avif,image/webp,image/png,image/svg+xml,*/*")
        .send()
        .map_err(|e| format!("URLError: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("HTTPError: HTTP {status}"));
    }
    let ctype = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/png")
        .to_string();
    let data = resp.bytes().map_err(|e| format!("URLError: {e}"))?.to_vec();
    Ok((data, ctype))
}

// ---- formato wire 1: registros planos -----------------------------------------------

/// "~"-separados de pares "¬"-separados KEY÷VALUE (gana la primera aparición).
pub fn parse_records(text: &str) -> Vec<Map<String, Value>> {
    let mut out = Vec::new();
    for chunk in text.split('~') {
        let mut rec = Map::new();
        for pair in chunk.split('¬') {
            if let Some((key, value)) = pair.split_once('÷') {
                if !rec.contains_key(key) {
                    rec.insert(key.to_string(), Value::String(value.to_string()));
                }
            }
        }
        if !rec.is_empty() {
            out.push(rec);
        }
    }
    out
}

fn rec_clean(rec: &Map<String, Value>, key: &str) -> Option<String> {
    rec.get(key).and_then(|v| clean_opt(Some(v)))
}

fn rec_int(rec: &Map<String, Value>, key: &str) -> Option<i64> {
    rec.get(key).and_then(|v| to_int_opt(Some(v)))
}

// ---- lista del día --------------------------------------------------------------------

fn competition_ref(header: &Map<String, Value>) -> Value {
    let display = rec_clean(header, "ZA").unwrap_or_default();
    let mut category = rec_clean(header, "ZAF").or_else(|| rec_clean(header, "ZY"));
    let mut name = display.clone();
    if let Some((prefix, rest)) = display.split_once(':') {
        let p = prefix.trim();
        let r = rest.trim();
        match &category {
            Some(cat) if cat.trim().eq_ignore_ascii_case(p) => name = r.to_string(),
            None => {
                category = Some(p.to_string());
                name = r.to_string();
            }
            _ => name = r.to_string(),
        }
    }
    json!({
        "id": clean_id_opt(header.get("ZE")),
        "stage_id": clean_id_opt(header.get("ZC")),
        "template_id": clean_id_opt(header.get("ZEE")),
        "name": clean_s(&name),
        "display_name": clean_s(&display),
        "category": category,
        "link": link_opt(header.get("ZL")),
        "logo": image_opt(header.get("OAJ")),
        "country": country_ref(header.get("ZB"), header.get("ZY")),
    })
}

fn match_side(rec: &Map<String, Value>, home: bool) -> Value {
    let (idk, namek, fullk, slugk, logok, shortk) = if home {
        ("PX", "AE", "FH", "WU", "OA", "WM")
    } else {
        ("PY", "AF", "FK", "WV", "OB", "WN")
    };
    let slug = rec_clean(rec, slugk);
    let mut r = team_ref_full(
        rec.get(idk),
        rec.get(namek),
        slug,
        rec.get(logok),
        rec.get(shortk),
        None,
    );
    if let Some(obj) = r.as_object_mut() {
        if let Some(full) = rec_clean(rec, fullk) {
            let same = obj.get("name").and_then(|v| v.as_str()) == Some(full.as_str());
            if !same {
                obj.insert("full_name".to_string(), Value::String(full));
            }
        }
    }
    r
}

fn match_row(rec: &Map<String, Value>, header: Option<&Map<String, Value>>) -> Value {
    let match_id = rec_clean(rec, "AA").unwrap_or_default();
    let bucket = rec_int(rec, "AB");
    let stage_id = rec_int(rec, "AC");
    let sport_id = rec_int(rec, "DV").unwrap_or(1);
    let status = status_of(bucket);
    let stage = stage_name(stage_id).or(status);
    let home_score = rec_int(rec, "AG");
    let away_score = rec_int(rec, "AH");
    let winner = match rec_int(rec, "AS") {
        Some(1) => Some("home"),
        Some(2) => Some("away"),
        Some(0) => Some("draw"),
        _ => None,
    };
    let mut row = json!({
        "id": if match_id.is_empty() { Value::Null } else { Value::String(match_id.clone()) },
        "link": if match_id.is_empty() { Value::Null } else { Value::String(match_link(&match_id)) },
        "sport_id_hint": sport_id,
        "status": status,
        "stage": stage,
        "stage_id": stage_id,
        "start_time": timestamp_opt(rec.get("AD")),
        "date": date_of(rec.get("AD")),
        "end_time": timestamp_opt(rec.get("AO")),
        "round": rec_clean(rec, "ER"),
        "note": rec_clean(rec, "AM"),
        "home": match_side(rec, true),
        "away": match_side(rec, false),
        "home_score": home_score,
        "away_score": away_score,
        "winner": winner,
        "has_live_coverage": to_bool_opt(rec.get("AN")),
    });
    if let Some(obj) = row.as_object_mut() {
        obj.remove("sport_id_hint");
        if let Some(h) = header {
            obj.insert("competition".to_string(), competition_ref(h));
        }
    }
    row
}

/// `get_matches("football", day=day)` -> forma {sport, competitions:[{competition, matches}]}.
pub fn get_matches(day: i32) -> Result<Value, String> {
    let text = get_feed(&format!("f_1_{day}_0_en_1"), true)?;
    let records = parse_records(&text);
    let mut header: Option<Map<String, Value>> = None;
    let mut rows: Vec<Value> = Vec::new();
    for rec in records {
        if rec.contains_key("ZA") {
            header = Some(rec);
        } else if rec.contains_key("AA") {
            rows.push(match_row(&rec, header.as_ref()));
        }
    }
    // agrupar por competición conservando el orden del feed
    let mut groups: Vec<(String, Value, Vec<Value>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for mut item in rows {
        let comp = item
            .as_object_mut()
            .and_then(|o| o.remove("competition"))
            .unwrap_or(Value::Null);
        let key_val = if let Some(c) = comp.as_object() {
            c.get("stage_id")
                .filter(|v| !v.is_null())
                .or_else(|| c.get("id").filter(|v| !v.is_null()))
                .or_else(|| c.get("name").filter(|v| !v.is_null()))
                .cloned()
                .unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let key = match &key_val {
            Value::String(s) => format!("s:{s}"),
            Value::Null => "null".to_string(),
            other => other.to_string(),
        };
        if let Some(&idx) = index.get(&key) {
            groups[idx].2.push(item);
        } else {
            let idx = groups.len();
            index.insert(key.clone(), idx);
            groups.push((key, comp, vec![item]));
        }
    }
    let mut comps = Vec::new();
    for (_, comp, matches) in groups {
        let count = matches.len();
        comps.push(json!({
            "competition": if comp.is_null() { Value::Null } else { comp },
            "matches": matches,
            "entry_count": count,
        }));
    }
    let match_count: usize = comps
        .iter()
        .map(|g| g.get("matches").and_then(|m| m.as_array()).map(|a| a.len()).unwrap_or(0))
        .sum();
    let competition_count = comps.len();
    Ok(json!({
        "sport": sport_ref(1),
        "format": "matches",
        "day_offset": day,
        "timezone_offset": 0,
        "match_count": match_count,
        "competition_count": competition_count,
        "competitions": comps,
    }))
}

// ---- resumen de incidencias ---------------------------------------------------------

fn core_record(match_id: &str) -> Result<Map<String, Value>, String> {
    let text = get_feed(&format!("dc_1_{match_id}"), false)?;
    if text.is_empty() {
        return Err(format!("{match_id} has no match detail"));
    }
    Ok(parse_records(&text).into_iter().next().unwrap_or_default())
}

/// `get_summary(mid)`: periods/incidents + home_pens/away_pens + venue del core.
pub fn get_summary(match_id: &str) -> Result<Value, String> {
    let core = core_record(match_id)?;
    let text = get_feed(&format!("df_sui_1_{match_id}"), true)?;
    let mut periods: Vec<Value> = Vec::new();
    for rec in parse_records(&text) {
        if rec.contains_key("AC") && !rec.contains_key("III") {
            periods.push(json!({
                "period": rec_clean(&rec, "AC"),
                "home_score": rec_int(&rec, "IG"),
                "away_score": rec_int(&rec, "IH"),
                "incidents": [],
            }));
            continue;
        }
        if !rec.contains_key("III") && !rec.contains_key("IK") {
            continue;
        }
        let player = player_ref(rec.get("IM"), rec.get("IF"), rec.get("IU"));
        let assist = player_ref(rec.get("IN"), rec.get("IO"), rec.get("IP"));
        let team = match rec_int(&rec, "IA") {
            Some(1) => Some("home"),
            Some(2) => Some("away"),
            _ => None,
        };
        let incident = json!({
            "id": rec_clean(&rec, "III"),
            "team": team,
            "minute": rec_clean(&rec, "IB"),
            "minute_number": rec_int(&rec, "IB"),
            "type": rec_clean(&rec, "IK"),
            "reason": rec_clean(&rec, "IL"),
            "description": rec_clean(&rec, "ICT"),
            "player": player,
            "assist_player": assist,
            "home_score": rec_int(&rec, "INX"),
            "away_score": rec_int(&rec, "IOX"),
        });
        if periods.is_empty() {
            periods.push(json!({
                "period": null,
                "home_score": null,
                "away_score": null,
                "incidents": [],
            }));
        }
        if let Some(last) = periods.last_mut() {
            if let Some(arr) = last.get_mut("incidents").and_then(|v| v.as_array_mut()) {
                arr.push(incident);
            }
        }
    }
    if periods.is_empty() {
        // El feed de incidencias puede responder 204/vacío de forma pasajera
        // (sobre todo en mitad de un gol o una revisión VAR). Devolver error
        // hace que el tracker conserve el último resumen válido en caché en
        // vez de sustituirlo por uno vacío y hacer desaparecer los goles.
        return Err(format!("empty summary for {match_id}"));
    }
    Ok(json!({
        "venue": rec_clean(&core, "DM"),
        "home_pens": rec_int(&core, "RPA"),
        "away_pens": rec_int(&core, "RPB"),
        "periods": periods,
    }))
}

// ---- ficha del partido (página HTML) -------------------------------------------------

/// `get_details(mid)`: round, venue y competition.link desde window.environment.
pub fn get_details(match_id: &str) -> Result<Value, String> {
    let html = get_page(&format!("/match/{match_id}/"), Some(match_id))?;
    let env = page_environment(&html);
    if env.as_object().map(|o| o.is_empty()).unwrap_or(true) {
        return Err(format!("match {match_id} not found"));
    }
    // common_feed -> core (última clave gana), como en matches.get_details
    let mut dm: Option<Value> = None;
    if let Some(arr) = env.get("common_feed").and_then(|v| v.as_array()) {
        for entry in arr {
            if let Some(obj) = entry.as_object() {
                if let Some(v) = obj.get("DM") {
                    dm = Some(v.clone());
                }
            }
        }
    }
    let venue = clean_opt(dm.as_ref());
    let header = env.get("header").cloned().unwrap_or_else(|| json!({}));
    let tournament = header.get("tournament").cloned().unwrap_or_else(|| json!({}));
    let raw_name = clean_opt(tournament.get("tournament"));
    let mut name = raw_name.clone();
    let mut round_name: Option<String> = None;
    if let Some(n) = &raw_name {
        if let Some((left, right)) = n.split_once(" - ") {
            name = clean_s(left);
            round_name = clean_s(right);
        }
    }
    Ok(json!({
        "venue": venue,
        "round": round_name,
        "competition": {
            "name": name,
            "link": link_opt(tournament.get("link")),
        },
    }))
}

// ---- alineaciones (dql dlie2) --------------------------------------------------------

fn incident_type(typename: &str) -> String {
    let name = typename.strip_prefix("EventIncident").unwrap_or(typename);
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn lineup_player_ref(player: &Value) -> Value {
    let image = player
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|i| i.get("variantType").and_then(|v| v.as_i64()) == Some(81))
                .and_then(|i| i.get("path"))
        });
    let id_v = player.get("id").filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)).or_else(|| player.get("participantId").filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)));
    let name_v = player.get("listName").filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)).or_else(|| player.get("name").filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)));
    let slug = player
        .get("participant")
        .and_then(|p| p.get("url"))
        .and_then(|v| clean_opt(Some(v)));
    let image_clone = image.cloned();
    // player_ref(player_id, name, slug=slug, image_path=image)
    player_ref_full(id_v, name_v, slug, image_clone.as_ref(), Some(&Value::Null))
}

/// `get_lineups(mid)` -> {home:{groups:[{players:[{player, incidents}]}]}, away:{...}}.
pub fn get_lineups(match_id: &str) -> Result<Value, String> {
    let data = get_graphql_optional("dlie2", &[("eventId", match_id), ("projectId", "2")]);
    let event = data.get("findEventById").cloned().unwrap_or_else(|| json!({}));
    let participants = event
        .get("eventParticipants")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    // refs_by_id con todos los jugadores de todas las alineaciones
    let mut refs_by_id: HashMap<String, Value> = HashMap::new();
    for participant in &participants {
        if let Some(players) = participant
            .get("lineup")
            .and_then(|l| l.get("players"))
            .and_then(|v| v.as_array())
        {
            for player in players {
                let r = lineup_player_ref(player);
                if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                    if !id.is_empty() {
                        refs_by_id.insert(id.to_string(), r.clone());
                    }
                }
            }
        }
    }
    let mut sides = json!({
        "home": {"groups": []},
        "away": {"groups": []},
    });
    for participant in &participants {
        let side = participant
            .get("type")
            .and_then(|t| t.get("side"))
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_lowercase();
        if side != "home" && side != "away" {
            continue;
        }
        let lineup = participant.get("lineup").cloned().unwrap_or_else(|| json!({}));
        // players por id (conservando el orden de la alineación)
        let mut by_id: HashMap<String, Value> = HashMap::new();
        let mut players_order: Vec<String> = Vec::new();
        if let Some(players) = lineup.get("players").and_then(|v| v.as_array()) {
            for p in players {
                if let Some(id) = p.get("id").and_then(|v| v.as_str()) {
                    if !id.is_empty() {
                        if !by_id.contains_key(id) {
                            players_order.push(id.to_string());
                        }
                        by_id.insert(id.to_string(), p.clone());
                    }
                }
            }
        }
        let mut groups_out: Vec<Value> = Vec::new();
        let mut placed: HashSet<String> = HashSet::new();
        if let Some(groups) = lineup.get("groups").and_then(|v| v.as_array()) {
            let mut sorted: Vec<&Value> = groups.iter().collect();
            sorted.sort_by_key(|g| g.get("sortKey").and_then(|v| v.as_i64()).unwrap_or(0));
            for group in sorted {
                let mut members: Vec<&Value> = Vec::new();
                if let Some(ids) = group.get("playerIds").and_then(|v| v.as_array()) {
                    for pid in ids {
                        if let Some(pid) = pid.as_str() {
                            if let Some(p) = by_id.get(pid) {
                                members.push(p);
                                placed.insert(pid.to_string());
                            }
                        }
                    }
                }
                if members.is_empty() {
                    continue;
                }
                let entries: Vec<Value> = members.iter().map(|p| lineup_entry(p, &refs_by_id)).collect();
                groups_out.push(json!({
                    "name": clean_opt(group.get("name")),
                    "players": entries,
                }));
            }
        }
        let rest: Vec<Value> = players_order
            .iter()
            .filter(|pid| !placed.contains(*pid))
            .filter_map(|pid| by_id.get(pid))
            .map(|p| lineup_entry(p, &refs_by_id))
            .collect();
        if !rest.is_empty() {
            groups_out.push(json!({"name": null, "players": rest}));
        }
        if let Some(coaches) = lineup.get("coaches").and_then(|c| c.get("players")).and_then(|v| v.as_array()) {
            if !coaches.is_empty() {
                let entries: Vec<Value> = coaches.iter().map(|c| lineup_entry(c, &refs_by_id)).collect();
                groups_out.push(json!({
                    "name": clean_opt(lineup.get("coaches").and_then(|c| c.get("name"))).unwrap_or_else(|| "Coaches".to_string()),
                    "players": entries,
                }));
            }
        }
        if let Some(side_obj) = sides.get_mut(&side) {
            side_obj["groups"] = Value::Array(groups_out);
        }
    }
    Ok(sides)
}

fn lineup_entry(player: &Value, refs_by_id: &HashMap<String, Value>) -> Value {
    let base = lineup_player_ref(player);
    let mut incidents = Vec::new();
    if let Some(items) = player.get("incidents").and_then(|v| v.as_array()) {
        for item in items {
            let data = item.get("incident").cloned().unwrap_or_else(|| json!({}));
            let partner_id = item
                .get("playerInId")
                .filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true))
                .or_else(|| item.get("playerOutId").filter(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)));
            let partner = partner_id
                .and_then(|v| match v {
                    Value::String(s) => refs_by_id.get(s).cloned(),
                    other => refs_by_id.get(&other.to_string()).cloned(),
                })
                .unwrap_or(Value::Null);
            let typename = item.get("__typename").and_then(|v| v.as_str()).unwrap_or("");
            let minute = clean_opt(data.get("minute"));
            let reasons: Vec<Value> = data
                .get("reasons")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| clean_opt(Some(x)).map(Value::String)).collect())
                .unwrap_or_default();
            incidents.push(json!({
                "type": incident_type(typename),
                "minute": minute,
                "reasons": reasons,
                "player": partner,
            }));
        }
    }
    json!({
        "player": base,
        "incidents": incidents,
    })
}

// ---- estadísticas del partido -------------------------------------------------------

/// `get_statistics(mid)`: periods[0].groups[].statistics[] con home_value/away_value.
pub fn get_statistics(match_id: &str) -> Result<Value, String> {
    let text = get_feed(&format!("df_st_1_{match_id}"), true)?;
    let mut periods: Vec<Value> = Vec::new();
    for rec in parse_records(&text) {
        if rec.contains_key("SE") {
            periods.push(json!({"period": rec_clean(&rec, "SE"), "groups": []}));
            continue;
        }
        if rec.contains_key("SF") {
            if periods.is_empty() {
                periods.push(json!({"period": null, "groups": []}));
            }
            if let Some(groups) = periods.last_mut().and_then(|p| p.get_mut("groups")).and_then(|g| g.as_array_mut()) {
                groups.push(json!({"category": rec_clean(&rec, "SF"), "statistics": []}));
            }
            continue;
        }
        if !rec.contains_key("SG") {
            continue;
        }
        if periods.is_empty() {
            periods.push(json!({"period": null, "groups": []}));
        }
        let has_group = periods
            .last()
            .and_then(|p| p.get("groups"))
            .and_then(|g| g.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if !has_group {
            if let Some(groups) = periods.last_mut().and_then(|p| p.get_mut("groups")).and_then(|g| g.as_array_mut()) {
                groups.push(json!({"category": null, "statistics": []}));
            }
        }
        let home_text = rec_clean(&rec, "SH");
        let away_text = rec_clean(&rec, "SI");
        let home_value = rec.get("SH").and_then(|v| to_float_opt(Some(v)));
        let away_value = rec.get("SI").and_then(|v| to_float_opt(Some(v)));
        let stat = json!({
            "id": rec_clean(&rec, "SD"),
            "name": rec_clean(&rec, "SG"),
            "home": home_text,
            "away": away_text,
            "home_value": home_value,
            "away_value": away_value,
        });
        if let Some(groups) = periods.last_mut().and_then(|p| p.get_mut("groups")).and_then(|g| g.as_array_mut()) {
            if let Some(group) = groups.last_mut() {
                if let Some(arr) = group.get_mut("statistics").and_then(|s| s.as_array_mut()) {
                    arr.push(stat);
                }
            }
        }
    }
    Ok(json!({"periods": periods}))
}

// ---- estadísticas por jugador (epmsse / epmsd) --------------------------------------

/// `get_player_statistics(mid)` -> players [{player:{name}, statistics:[{id, numeric_value}]}].
pub fn get_player_statistics(match_id: &str) -> Result<Value, String> {
    let meta = get_graphql_optional("epmsse", &[("eventId", match_id), ("projectId", "2")]);
    let values = get_graphql_optional("epmsd", &[("eventId", match_id), ("providerId", "7")]);
    let holder = meta.get("findEventPMSById").cloned().unwrap_or_else(|| json!({}));
    let values_holder = values.get("findEventPMSById").cloned().unwrap_or_else(|| json!({}));
    let mut entries: HashMap<String, Vec<Value>> = HashMap::new();
    if let Some(list) = values_holder
        .get("stats")
        .and_then(|s| s.get("entries"))
        .and_then(|e| e.as_array())
    {
        for entry in list {
            let pid = entry
                .get("playerId")
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            entries.entry(pid).or_default().push(entry.clone());
        }
    }
    let mut players_out = Vec::new();
    if let Some(players) = holder.get("players").and_then(|v| v.as_array()) {
        for player in players {
            let participant = player.get("participant").cloned().unwrap_or_else(|| json!({}));
            let player_id = clean_opt(participant.get("id")).unwrap_or_default();
            let mut stats = Vec::new();
            if let Some(list) = entries.get(&player_id) {
                for entry in list {
                    let sid = clean_opt(entry.get("typeId"));
                    let numeric = entry.get("rawValue").and_then(|v| to_float_opt(Some(v)));
                    stats.push(json!({
                        "id": sid,
                        "numeric_value": numeric,
                    }));
                }
            }
            players_out.push(json!({
                "player": {"name": clean_opt(participant.get("name"))},
                "statistics": stats,
            }));
        }
    }
    Ok(json!({"players": players_out}))
}

// ---- clasificación de la competición (to_ vía página) --------------------------------

fn seasons_of(env: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    if let Some(list) = env.get("season_list").and_then(|v| v.as_array()) {
        for entry in list {
            let pathname = entry.get("pathname").and_then(|v| v.as_str()).unwrap_or("");
            let parts: Vec<&str> = pathname.split('/').filter(|p| !p.is_empty()).collect();
            let ids: Vec<&str> = parts
                .iter()
                .copied()
                .filter(|p| p.len() == 8 && p.chars().all(|c| c.is_ascii_alphanumeric()))
                .collect();
            out.push(json!({
                "name": clean_opt(entry.get("name")),
                "tournament_id": ids.get(0).map(|s| s.to_string()),
                "stage_id": ids.get(1).map(|s| s.to_string()),
            }));
        }
    }
    out
}

/// `tournaments.get_standings({"path": comp_path})` -> {standings:[...]}.
pub fn get_standings(path: &str) -> Result<Value, String> {
    let clean_path = path.trim().trim_end_matches('/');
    let marker = clean_path.rsplit('/').next().unwrap_or("").to_string();
    let full = format!("{clean_path}/");
    let html = get_page(&full, if marker.is_empty() { None } else { Some(&marker) })?;
    let env = page_environment(&html);
    let seasons = seasons_of(&env);
    let selected = to_int_opt(env.get("selected_season_id")).unwrap_or(0);
    let current = if selected >= 0 && (selected as usize) < seasons.len() {
        seasons[selected as usize].clone()
    } else if let Some(first) = seasons.first() {
        first.clone()
    } else {
        json!({})
    };
    let tid = current.get("tournament_id").and_then(|v| v.as_str()).unwrap_or("");
    let sid = current.get("stage_id").and_then(|v| v.as_str()).unwrap_or("");
    if tid.is_empty() || sid.is_empty() {
        return Ok(json!({"standings": []}));
    }
    let text = get_feed(&format!("to_{tid}_{sid}_1"), true)?;
    let mut rows = Vec::new();
    for rec in parse_records(&text) {
        if !rec.contains_key("TI") && !rec.contains_key("TN") {
            continue;
        }
        let (goals_for, goals_against) = split_goals(rec.get("TG"));
        let mut row = Map::new();
        let rank = rec_int(&rec, "TR");
        if let Some(r) = rank {
            row.insert("rank".to_string(), json!(r));
        }
        let team = json!({
            "id": clean_opt(rec.get("TI")),
            "name": clean_opt(rec.get("TN")),
            "short_name": Value::Null,
            "link": link_opt(rec.get("TIU")),
            "logo": Value::Null,
        });
        row.insert("team".to_string(), team);
        if let Some(v) = rec_int(&rec, "TM") { row.insert("matches_played".to_string(), json!(v)); }
        if let Some(v) = rec_int(&rec, "TP") { row.insert("points".to_string(), json!(v)); }
        if let Some(v) = rec_clean(&rec, "TU") { row.insert("zone".to_string(), json!(v)); }
        if let Some(v) = rec_clean(&rec, "TUC") { row.insert("zone_colour".to_string(), json!(v)); }
        if goals_for.is_some() || goals_against.is_some() {
            row.insert("goals_for".to_string(), json!(goals_for));
            row.insert("goals_against".to_string(), json!(goals_against));
            row.insert("goal_difference".to_string(), json!(rec_int(&rec, "TPF")));
        }
        rows.push(Value::Object(row));
    }
    Ok(json!({"standings": rows}))
}

fn split_goals(value: Option<&Value>) -> (Option<i64>, Option<i64>) {
    let Some(text) = value.and_then(|v| clean_opt(Some(v))) else {
        return (None, None);
    };
    let Some((left, right)) = text.split_once(':') else {
        return (None, None);
    };
    (to_int_s(left), to_int_s(right))
}
