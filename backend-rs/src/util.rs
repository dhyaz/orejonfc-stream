//! Utilidades compartidas: normalización de texto, helpers de JSON, fechas y
//! parsers de escalares del feed (equivalentes a parsers.py de Python).

use chrono::{DateTime, Datelike, Utc};
use chrono_tz::Europe::Madrid;
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Raíz del proyecto (donde viven panel.html, index.html, overlay.js, etc.).
pub fn project_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if let Ok(r) = std::env::var("OREJONA_ROOT") {
            let p = PathBuf::from(r);
            if p.join("panel.html").exists() {
                return p;
            }
        }
        let has_files = |p: &Path| p.join("panel.html").exists() && p.join("overlay.js").exists();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for anc in dir.ancestors().take(7) {
                    if has_files(anc) {
                        return anc.to_path_buf();
                    }
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            for anc in cwd.ancestors().take(4) {
                if has_files(anc) {
                    return anc.to_path_buf();
                }
            }
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    })
}

pub const SITE: &str = "https://www.flashscore.com";
pub const IMG_BASE: &str = "https://static.flashscore.com/res/image/data/";

pub fn re<'a>(cell: &'a OnceLock<Regex>, pat: &str) -> &'a Regex {
    cell.get_or_init(|| Regex::new(pat).expect("regex válida"))
}

/// Quita acentos (NFKD + marcas combinantes) y pasa a minúsculas.
pub fn strip_accents_lower(text: &str) -> String {
    text.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}

/// Equivalente a `norm()` de server.py: minúsculas sin acentos, solo
/// [a-z0-9 ] y sin palabras vacías (fc, cf, club, de…).
pub fn norm(text: &str) -> String {
    static RX_PUNCT: OnceLock<Regex> = OnceLock::new();
    static RX_STOP: OnceLock<Regex> = OnceLock::new();
    static RX_WS: OnceLock<Regex> = OnceLock::new();
    let base = strip_accents_lower(text);
    let s = re(&RX_PUNCT, "[^a-z0-9 ]+").replace_all(&base, " ");
    let s = re(&RX_STOP, r"\b(fc|cf|afc|sc|ac|as|club|de|del|the)\b").replace_all(&s, " ");
    re(&RX_WS, r"\s+").replace_all(&s, " ").trim().to_string()
}

pub fn slugify(text: &str) -> String {
    static RX: OnceLock<Regex> = OnceLock::new();
    let n = norm(text);
    let s = re(&RX, "[^a-z0-9]+").replace_all(&n, "-");
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "equipo".to_string() } else { s }
}

pub fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn iso_to_dt(value: Option<&str>) -> Option<DateTime<Utc>> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// Fecha local de Madrid en formato "13 DIC 2026".
pub fn fmt_date(dt: Option<DateTime<Utc>>) -> String {
    const MONTHS: [&str; 12] = [
        "ENE", "FEB", "MAR", "ABR", "MAY", "JUN", "JUL", "AGO", "SEP", "OCT", "NOV", "DIC",
    ];
    let Some(dt) = dt else {
        return String::new();
    };
    let local = dt.with_timezone(&Madrid);
    format!(
        "{:02} {} {}",
        local.day(),
        MONTHS[(local.month() as usize).saturating_sub(1).min(11)],
        local.year()
    )
}

/// Hora local de Madrid "HH:MM".
pub fn kickoff_local(dt: Option<DateTime<Utc>>) -> String {
    let Some(dt) = dt else {
        return String::new();
    };
    let local = dt.with_timezone(&Madrid);
    format!("{:02}:{:02}", chrono::Timelike::hour(&local), chrono::Timelike::minute(&local))
}

// ---- escalares del feed ------------------------------------------------------------

/// Texto de un Value escalar (string/número/bool) como lo haría str(v).
pub fn raw_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "True".to_string() } else { "False".to_string() }),
        _ => None,
    }
}

static RX_WS: OnceLock<Regex> = OnceLock::new();

/// Colapsa espacios; "", "-", "–", "—", "?", "N/A", "n/a" -> None.
pub fn clean_s(text: &str) -> Option<String> {
    let replaced = text.replace('\u{a0}', " ");
    let collapsed = re(&RX_WS, r"\s+").replace_all(&replaced, " ");
    let trimmed = collapsed.trim();
    if matches!(trimmed, "" | "-" | "–" | "—" | "?" | "N/A" | "n/a") {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn clean_opt(v: Option<&Value>) -> Option<String> {
    let v = v?;
    if v.is_null() {
        return None;
    }
    clean_s(&raw_text(v)?)
}

pub fn clean_id_opt(v: Option<&Value>) -> Option<String> {
    match clean_opt(v) {
        Some(s) if s != "0" => Some(s),
        _ => None,
    }
}

static RX_INT: OnceLock<Regex> = OnceLock::new();

pub fn to_int_s(text: &str) -> Option<i64> {
    let cleaned = clean_s(text)?;
    let m = re(&RX_INT, r"-?\d[\d\s,.]*").find(&cleaned)?;
    let mut digits: String = m.as_str().chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    if digits.matches('.').count() == 1 {
        if let Some((_, frac)) = digits.split_once('.') {
            if frac.chars().count() == 3 {
                digits = digits.replace('.', "");
            }
        }
    }
    let whole = digits.split('.').next().unwrap_or("").to_string();
    whole.parse::<i64>().ok()
}

pub fn to_int_opt(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => to_int_s(s),
        _ => None,
    }
}

static RX_FLOAT: OnceLock<Regex> = OnceLock::new();

pub fn to_float_s(text: &str) -> Option<f64> {
    let cleaned = clean_s(text)?;
    let m = re(&RX_FLOAT, r"-?\d+(?:[.,]\d+)?").find(&cleaned)?;
    m.as_str().replace(',', ".").parse::<f64>().ok()
}

pub fn to_float_opt(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => to_float_s(s),
        _ => None,
    }
}

pub fn to_bool_opt(v: Option<&Value>) -> bool {
    let Some(v) = v else { return false };
    match v {
        Value::String(s) => matches!(s.trim().to_lowercase().as_str(), "1" | "y" | "yes" | "true"),
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::Bool(b) => *b,
        _ => false,
    }
}

pub fn timestamp_secs(secs: Option<i64>) -> Option<String> {
    let s = secs?;
    if s == 0 {
        return None;
    }
    DateTime::<Utc>::from_timestamp(s, 0).map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

pub fn timestamp_opt(v: Option<&Value>) -> Option<String> {
    timestamp_secs(to_int_opt(v))
}

pub fn date_of(v: Option<&Value>) -> Option<String> {
    timestamp_opt(v).map(|s| s.chars().take(10).collect())
}

// ---- enlaces e imágenes ------------------------------------------------------------

pub fn link_opt(v: Option<&Value>) -> Option<String> {
    let path = clean_opt(v)?;
    let mut path = if path.starts_with("http://") || path.starts_with("https://") {
        path
    } else if path.starts_with('/') {
        format!("{SITE}{path}")
    } else {
        format!("{SITE}/{path}")
    };
    let last = path.rsplit('/').next().unwrap_or("");
    if path.contains('?') || path.contains('#') || last.contains('.') {
        return Some(path);
    }
    if !path.ends_with('/') {
        path.push('/');
    }
    Some(path)
}

pub fn match_link(match_id: &str) -> String {
    format!("{SITE}/match/{match_id}/")
}

pub fn team_link(team_id: &str, slug: Option<&str>) -> Option<String> {
    let slug = slug?;
    if team_id.is_empty() || slug.is_empty() {
        return None;
    }
    Some(format!("{SITE}/team/{slug}/{team_id}/"))
}

pub fn player_link(player_id: &str, slug: Option<&str>) -> Option<String> {
    let slug = slug?;
    if player_id.is_empty() || slug.is_empty() {
        return None;
    }
    Some(format!("{SITE}/player/{slug}/{player_id}/"))
}

pub fn image_opt(v: Option<&Value>) -> Option<String> {
    let path = clean_opt(v)?;
    if path.starts_with("http://") || path.starts_with("https://") {
        return Some(path);
    }
    let lower = path.to_lowercase();
    if !(lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".svg"))
    {
        return None;
    }
    if path.starts_with('/') {
        Some(format!("{SITE}{path}"))
    } else {
        Some(format!("{IMG_BASE}{path}"))
    }
}

// ---- refs de entidades -------------------------------------------------------------

pub fn country_ref(id_v: Option<&Value>, name_v: Option<&Value>) -> Value {
    let id = to_int_opt(id_v);
    let name = clean_opt(name_v);
    if id.is_none() && name.is_none() {
        return Value::Null;
    }
    json!({"id": id, "name": name})
}

/// Equivalente a parsers.player_ref(id, name, slug=..., image_path=..., link_path=...).
/// `link_path` presente (aunque sea null) replica el argumento de Python: si es
/// null se usa player_link(id, slug) (normalmente None porque no hay slug).
pub fn player_ref_full(
    id_v: Option<&Value>,
    name_v: Option<&Value>,
    slug: Option<String>,
    image_path_v: Option<&Value>,
    link_path_v: Option<&Value>,
) -> Value {
    let id = clean_opt(id_v);
    let name = clean_opt(name_v);
    if id.is_none() && name.is_none() {
        return Value::Null;
    }
    let id_s = id.clone().unwrap_or_default();
    let link = if let Some(lp) = link_path_v {
        if lp.is_null() {
            player_link(&id_s, slug.as_deref())
        } else {
            link_opt(Some(lp))
        }
    } else {
        player_link(&id_s, slug.as_deref())
    };
    json!({
        "id": id,
        "name": name,
        "link": link,
        "image": image_opt(image_path_v),
    })
}

pub fn player_ref(id_v: Option<&Value>, name_v: Option<&Value>, link_path_v: Option<&Value>) -> Value {
    player_ref_full(id_v, name_v, None, None, link_path_v)
}

/// team_ref de parsers.py.
pub fn team_ref_full(
    id_v: Option<&Value>,
    name_v: Option<&Value>,
    slug: Option<String>,
    logo_v: Option<&Value>,
    short_v: Option<&Value>,
    link_path_v: Option<&Value>,
) -> Value {
    let id = clean_opt(id_v);
    let name = clean_opt(name_v);
    if id.is_none() && name.is_none() {
        return Value::Null;
    }
    let id_s = id.clone().unwrap_or_default();
    let link = if let Some(lp) = link_path_v {
        if lp.is_null() {
            team_link(&id_s, slug.as_deref())
        } else {
            link_opt(Some(lp))
        }
    } else {
        team_link(&id_s, slug.as_deref())
    };
    json!({
        "id": id,
        "name": name,
        "short_name": clean_opt(short_v),
        "link": link,
        "logo": image_opt(logo_v),
    })
}

