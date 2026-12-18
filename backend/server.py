"""Orejona FC · backend de datos en vivo.

Une el scraper de Flashscore (vendor/flashscore-scraper) con el overlay y el
panel. Sirve los archivos del proyecto y expone una API JSON + un stream SSE.

    backend\\.venv\\Scripts\\python.exe backend\\server.py

Luego abre http://127.0.0.1:8124/panel.html
"""

from __future__ import annotations

import io
import json
import os
import queue
import re
import sys
import threading
import time
import unicodedata
import urllib.parse
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
VENDOR = HERE / "vendor" / "flashscore-scraper"
sys.path.insert(0, str(VENDOR))

import bottle  # noqa: E402
from cheroot import wsgi  # noqa: E402

from flashscore import matches as fs_matches  # noqa: E402
from flashscore import tournaments as fs_tournaments  # noqa: E402

try:
    from zoneinfo import ZoneInfo
    TZ = ZoneInfo("Europe/Madrid")
except Exception:  # pragma: no cover
    TZ = timezone.utc

PORT = int(os.environ.get("PORT", "8124"))
POLL_LIVE = float(os.environ.get("POLL_LIVE", "12"))
POLL_MATCH = float(os.environ.get("POLL_MATCH", "12"))
POLL_STATS = float(os.environ.get("POLL_STATS", "30"))
POLL_STANDINGS = float(os.environ.get("POLL_STANDINGS", "120"))
POLL_DETAILS = float(os.environ.get("POLL_DETAILS", "300"))
POLL_LINEUPS = float(os.environ.get("POLL_LINEUPS", "30"))
POLL_PSTATS = float(os.environ.get("POLL_PSTATS", "60"))
POLL_COMP_TABLE = float(os.environ.get("POLL_COMP_TABLE", "600"))
CREST_CACHE: dict[str, tuple[bytes, str]] = {}

# --------------------------------------------------------------------------- #
# Equipos del overlay (data-teams-*.js) -> mapa de nombres
# --------------------------------------------------------------------------- #

TEAM_RE = re.compile(
    r'\{"id":"([^"]+)","name":"([^"]+)","short":"([^"]*)","country":"([^"]*)","leagues":\[([^\]]*)\]'
)


def load_overlay_teams() -> list[dict]:
    teams = []
    for name in ("data-teams-1.js", "data-teams-2.js"):
        path = ROOT / name
        if not path.exists():
            continue
        text = path.read_text(encoding="utf-8")
        for m in TEAM_RE.finditer(text):
            leagues = [x.strip().strip('"') for x in m.group(5).split(",") if x.strip()]
            teams.append({
                "id": m.group(1),
                "name": m.group(2),
                "short": m.group(3),
                "country": m.group(4),
                "leagues": leagues,
            })
    return teams


OVERLAY_TEAMS = load_overlay_teams()
TEAM_BY_ID = {t["id"]: t for t in OVERLAY_TEAMS}

# Nombres/localizaciones que el fuzzy no resuelve solo.
TEAM_ALIASES = {
    "athletic bilbao": "athletic-club",
    "athletic club": "athletic-club",
    "atletico madrid": "atletico-madrid",
    "atletico de madrid": "atletico-madrid",
    "real betis": "real-betis",
    "betis": "real-betis",
    "celta vigo": "celta",
    "deportivo la coruna": "deportivo-la-coruna",
    "deportivo": "deportivo-la-coruna",
    "malaga": "malaga",
    "racing santander": "racing-santander",
    "real oviedo": "real-oviedo",
    "real sociedad": "real-sociedad",
    "rayo vallecano": "rayo-vallecano",
    "alaves": "alaves",
    "espanyol": "espanyol",
    "inter milan": "inter",
    "internazionale": "inter",
    "ac milan": "milan",
    "milan": "milan",
    "hellas verona": "hellas-verona",
    "bayern munich": "bayern-munchen",
    "bayern": "bayern-munchen",
    "borussia monchengladbach": "borussia-monchengladbach",
    "monchengladbach": "borussia-monchengladbach",
    "fc cologne": "koln",
    "cologne": "koln",
    "hamburger sv": "hamburger-sv",
    "hamburg": "hamburger-sv",
    "mainz 05": "mainz-05",
    "mainz": "mainz-05",
    "vfl wolfsburg": "wolfsburg",
    "wolfsburg": "wolfsburg",
    "paris saint germain": "psg",
    "paris sg": "psg",
    "psg": "psg",
    "olympique marseille": "marseille",
    "marseille": "marseille",
    "as monaco": "as-monaco",
    "monaco": "as-monaco",
    "olympique lyonnais": "lyon",
    "lyon": "lyon",
    "rc lens": "rc-lens",
    "lens": "rc-lens",
    "rc strasbourg": "rc-strasbourg-alsace",
    "strasbourg": "rc-strasbourg-alsace",
    "paris fc": "paris-fc",
    "fc porto": "fc-porto",
    "porto": "fc-porto",
    "sporting cp": "sporting-cp",
    "sporting lisbon": "sporting-cp",
    "copenhagen": "copenhagen",
    "fc copenhagen": "copenhagen",
    "union saint gilloise": "union-saint-gilloise",
    "union sg": "union-saint-gilloise",
    "slavia prague": "slavia-praha",
    "slavia praga": "slavia-praha",
    "bodo glimt": "bodo-glimt",
    "bodoe glimt": "bodo-glimt",
    "qarabag": "qarabag",
    "fenerbahce": "fenerbahce",
    "galatasaray": "galatasaray",
    "kairat almaty": "kairat",
}


def norm(text: str) -> str:
    text = unicodedata.normalize("NFKD", str(text or ""))
    text = "".join(c for c in text if not unicodedata.combining(c))
    text = text.lower()
    text = re.sub(r"[^a-z0-9 ]+", " ", text)
    text = re.sub(r"\b(fc|cf|afc|sc|ac|as|club|de|del|the)\b", " ", text)
    return re.sub(r"\s+", " ", text).strip()


# Abreviaturas habituales de Flashscore ("Atl. Madrid", "Dep. A Coruna").
ABBR = {
    "atl": "atletico", "ath": "athletic", "dep": "deportivo",
    "depor": "deportivo", "utd": "united", "st": "saint",
}
PHRASES = ((re.compile(r"\ba coruna\b"), "la coruna"),)


def key_of(text: str) -> str:
    key = norm(text)
    for rx, rep in PHRASES:
        key = rx.sub(rep, key)
    return " ".join(ABBR.get(w, w) for w in key.split())


NAME_INDEX = {}
for _t in OVERLAY_TEAMS:
    for _n in (_t["name"], _t["short"], _t["id"].replace("-", " ")):
        NAME_INDEX.setdefault(key_of(_n), _t["id"])
for _alias, _id in TEAM_ALIASES.items():
    NAME_INDEX[key_of(_alias)] = _id


def map_team(name: str, short: str = "") -> str | None:
    """Devuelve el id del overlay o None si el club no está en el proyecto."""
    for raw in (name, short):
        key = key_of(raw)
        if not key:
            continue
        if key in NAME_INDEX:
            return NAME_INDEX[key]
        # quita sufijos habituales de Flashscore
        for suffix in (" fc", " cf", " sc", " ac", " club"):
            if key.endswith(suffix) and key[: -len(suffix)] in NAME_INDEX:
                return NAME_INDEX[key[: -len(suffix)]]
    # último recurso: contención de tokens
    key = key_of(name)
    best = None
    best_score = 0.0
    for known, tid in NAME_INDEX.items():
        if not known:
            continue
        a, b = set(key.split()), set(known.split())
        if not a or not b:
            continue
        score = len(a & b) / len(a | b)
        if score > best_score:
            best, best_score = tid, score
    return best if best_score >= 0.72 else None


def slugify(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", norm(text)).strip("-") or "equipo"


# (país, nombre exacto normalizado) -> competición del overlay
COMP_COUNTRY = {
    ("spain", "laliga"): "laliga",
    ("spain", "la liga"): "laliga",
    ("spain", "laliga ea sports"): "laliga",
    ("spain", "primera division"): "laliga",
    ("england", "premier league"): "premier",
    ("italy", "serie a"): "seriea",
    ("germany", "bundesliga"): "bundesliga",
    ("france", "ligue 1"): "ligue1",
    ("france", "ligue 1 uber eats"): "ligue1",
}
COMP_WORLD = {
    "champions league": "champions",
    "uefa champions league": "champions",
    "europa league": "europa",
    "uefa europa league": "europa",
    "conference league": "conference",
    "uefa conference league": "conference",
}


def _real_madrid_or_barca(name: str) -> bool:
    key = norm(name)
    return key in ("real madrid", "barcelona")


def is_priority_comp(comp: dict, home_name: str = "", away_name: str = "") -> bool:
    """Solo interesan Champions, LaLiga, Premier, Supercopa y Copa del Rey
    (esta última únicamente con Real Madrid o Barcelona)."""
    raw = str(comp.get("name") or comp.get("display_name") or "").strip()
    base = re.split(r"\s+[-–]\s+", raw)[0].strip() or raw
    key = norm(base)
    country = norm((comp.get("country") or {}).get("name"))
    if country == "spain":
        if key in ("laliga", "la liga", "laliga ea sports"):
            return True
        if key == "copa del rey":
            return _real_madrid_or_barca(home_name) or _real_madrid_or_barca(away_name)
        if key.startswith("supercopa"):
            return True
    if country == "england" and key == "premier league":
        return True
    if country == "europe" and key in ("champions league", "uefa champions league"):
        return True
    return False


def map_comp(name: str, display: str = "", country: str = "") -> tuple[str, str]:
    raw = str(name or display or "").strip()
    # El feed pega la fase al nombre ("MLS - Play Offs"); la fase va aparte.
    base = re.split(r"\s+[-–]\s+", raw)[0].strip() or raw
    clean_name = norm(raw)
    clean_base = norm(base)
    clean_country = norm(country)
    world = COMP_WORLD.get(clean_name) or COMP_WORLD.get(clean_base)
    if world:
        return world, base
    cid = (COMP_COUNTRY.get((clean_country, clean_name))
           or COMP_COUNTRY.get((clean_country, clean_base)))
    if cid:
        return cid, base
    return "otros", base


# --------------------------------------------------------------------------- #
# Estado compartido
# --------------------------------------------------------------------------- #

LOCK = threading.Lock()
STATE: dict = {
    "matches": [],
    "selected": None,
    "auto": True,
    "paused": False,
    "patch": None,
    "updated": 0,
    "error": None,
}
SUBSCRIBERS: list[queue.Queue] = []
SUB_LOCK = threading.Lock()


def broadcast(payload: dict) -> None:
    dead = []
    with SUB_LOCK:
        for q in SUBSCRIBERS:
            try:
                q.put_nowait(payload)
            except Exception:
                dead.append(q)
        for q in dead:
            try:
                SUBSCRIBERS.remove(q)
            except ValueError:
                pass


def crest_url(url: str | None) -> str | None:
    if not url:
        return None
    url = str(url).strip()
    if url.startswith("//"):
        url = "https:" + url
    if url.startswith("http://") or url.startswith("https://"):
        host = (urllib.parse.urlparse(url).hostname or "").lower()
        if host == "flashscore.com" or host.endswith(".flashscore.com"):
            return "/api/crest?u=" + urllib.parse.quote(url, safe="")
        return url
    return url


def team_payload(side: dict | None) -> dict | None:
    if not side:
        return None
    name = side.get("name") or side.get("short_name") or "Equipo"
    short = side.get("short_name") or ""
    return {
        "name": name,
        "short": short,
        "logo": crest_url(side.get("logo")),
        "flashscore_id": side.get("id"),
    }


def iso_to_dt(value: str | None) -> datetime | None:
    if not value:
        return None
    try:
        return datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None


def round_number(row: dict) -> int | None:
    raw = row.get("round") or ""
    m = re.search(r"(\d+)", str(raw))
    return int(m.group(1)) if m else None


def stage_kind(stage_id: int | None, status: str) -> str:
    if status == "finished":
        if stage_id in (11,):
            return "PEN"
        return "FT"
    if status == "scheduled":
        return "PRE"
    if stage_id in (38, 46):
        return "HT"
    if stage_id == 7:
        return "PEN"
    if stage_id in (6, 10):
        return "ET"
    return "LIVE"


def live_clock(row: dict, now_ts: float) -> tuple[int, int, str]:
    """(minuto, añadido, tramo). Reloj de pared menos descansos."""
    start = iso_to_dt(row.get("start_time"))
    stage = row.get("stage_id")
    status = row.get("status")
    if not start:
        return 0, 0, "1H"
    secs = now_ts - start.timestamp()
    elapsed = max(0.0, secs / 60.0)
    if status == "finished":
        return (90, 0, "FT") if stage not in (6, 10, 11) else (120, 0, "FT")
    if stage == 38:
        return 45, 0, "HT"
    if stage == 46:  # pausa larga: descanso o intermedio antes de la prórroga
        return (90, 0, "HT") if elapsed >= 100 else (45, 0, "HT")
    if stage == 7:
        return 120, 0, "PEN"
    if stage in (6, 10):
        m = elapsed - 20  # descanso + pausa previa a la prórroga
        if m > 120:
            return 120, min(10, int(m - 120)), "ET"
        return max(90, int(m)), 0, "ET"
    if stage == 13:
        m = elapsed - 15
        if m > 90:
            return 90, min(10, int(m - 90)), "2H"
        return max(45, int(m)), 0, "2H"
    # 1ª parte (o etapa desconocida)
    if elapsed > 45:
        return 45, min(10, int(elapsed - 45)), "1H"
    return int(elapsed), 0, "1H"


def fmt_date(dt: datetime | None) -> str:
    if not dt:
        return ""
    months = ["ENE", "FEB", "MAR", "ABR", "MAY", "JUN", "JUL", "AGO", "SEP", "OCT", "NOV", "DIC"]
    local = dt.astimezone(TZ)
    return f"{local.day:02d} {months[local.month - 1]} {local.year}"


EVENT_MAP = {
    "goal": "goal",
    "penalty": "pen",
    "penalty goal": "pen",
    "penalty scored": "pen",
    "penalty missed": "pen_miss",
    "penalty saved": "pen_miss",
    "own goal": "own",
    "yellow card": "yellow",
    "red card": "red",
    "yellow red card": "red",
    "second yellow card": "red",
    "var": "var",
    "var decision": "var",
    "disallowed goal": "disallowed",
    "goal disallowed": "disallowed",
}

ROUND_BADGES = {
    "final": "FINAL",
    "semi finals": "SEMIS",
    "quarter finals": "CUARTOS",
    "play offs": "PLAY OFFS",
    "playoffs": "PLAY OFFS",
}


def minute_value(text) -> int:
    match = re.search(r"\d+", str(text or ""))
    return int(match.group(0)) if match else 0


def make_short(name: str) -> str:
    words = [w for w in re.split(r"[^A-Za-z0-9]+", str(name or "")) if w]
    if not words:
        return "EQP"
    if len(words) == 1:
        return words[0][:3].upper()
    return "".join(w[0] for w in words[:3]).upper()


REASON_ES = {
    "foul": "Falta",
    "tripping": "Zancadilla",
    "injury": "Lesión",
    "argument": "Protesta",
    "unsportsmanlike conduct": "Protesta",
    "bad language": "Protesta",
    "roughing": "Juego brusco",
    "diving": "Simulación",
    "time wasting": "Pérdida de tiempo",
    "holding": "Agarre",
    "pushing": "Empujón",
    "penalty": "Penalti",
    "own goal": "Propia puerta",
    "free kick": "Falta directa",
    "corner": "Córner",
    "handball": "Mano",
    "second yellow card": "2ª amarilla",
    "serious foul play": "Juego peligroso",
    "violent conduct": "Conducta violenta",
}


def reason_es(value) -> str:
    text = str(value or "").strip()
    if not text:
        return ""
    return REASON_ES.get(norm(text), text)


def name_key(name: str) -> str:
    parts = norm(name).split()
    return parts[0] if parts else ""


def map_substitutions(lineups: dict) -> list[dict]:
    """Suplencias reales: el jugador que entra y por quién sale."""
    out, seen = [], set()
    for side in ("home", "away"):
        for group in (lineups.get(side) or {}).get("groups") or []:
            for player in group.get("players") or []:
                base = player.get("player") or {}
                for inc in player.get("incidents") or []:
                    if inc.get("type") != "substitution_out":
                        continue
                    partner = inc.get("player") or {}
                    in_name = partner.get("name") or ""
                    out_name = base.get("name") or ""
                    if not in_name:
                        continue
                    minute = minute_value(inc.get("minute"))
                    key = (side, minute, out_name, in_name)
                    if key in seen:
                        continue
                    seen.add(key)
                    out.append({
                        "min": minute,
                        "type": "sub",
                        "side": side,
                        "player": in_name,
                        "out": out_name,
                        "detail": ("Entra por " + out_name) if out_name else "Entra",
                    })
    return out


def map_shootout(kicks: list[dict], pstats: dict, pens: list[int] | None) -> list[dict]:
    """Tanda de penaltis: quién tiró, quién marcó y quién falló.

    El feed de incidencias solo guarda el orden y el tirador. El resultado de
    cada tiro se cruza con las estadísticas por jugador de la tanda; si falta
    un tiro, se deduce con el marcador global (RPA/RPB).
    """
    if not kicks:
        return []
    stats_by_player: dict[str, dict] = {}
    for player in pstats.get("players") or []:
        name = (player.get("player") or {}).get("name") or ""
        if not name:
            continue
        values = {}
        for stat in player.get("statistics") or []:
            sid = stat.get("id")
            if sid in ("PENALTY_SHOOTOUT_ATTEMPTS_SCORED",
                       "PENALTY_SHOOTOUT_ATTEMPTS_NOT_CONVERTED"):
                values[sid] = stat.get("numeric_value") or 0
        if values:
            stats_by_player[norm(name)] = values

    sides = {"home": [], "away": []}
    for kick in kicks:
        sides.setdefault(kick.get("team"), []).append(kick)

    outcome: dict[int, str] = {}
    for side, side_kicks in sides.items():
        known_scored = known_missed = 0
        unknown = []
        for kick in side_kicks:
            values = stats_by_player.get(norm((kick.get("player") or {}).get("name")))
            if values and values.get("PENALTY_SHOOTOUT_ATTEMPTS_SCORED"):
                outcome[id(kick)] = "Gol"
                known_scored += 1
            elif values and values.get("PENALTY_SHOOTOUT_ATTEMPTS_NOT_CONVERTED"):
                outcome[id(kick)] = "Falló"
                known_missed += 1
            else:
                unknown.append(kick)
        total = None
        if pens:
            total = pens[0] if side == "home" else pens[1]
        if total is not None and len(unknown) == 1:
            attempts = len(side_kicks)
            missing_scored = max(0, int(total) - known_scored)
            missing_missed = max(0, (attempts - int(total)) - known_missed)
            if missing_scored + missing_missed == 1:
                outcome[id(unknown[0])] = "Gol" if missing_scored else "Falló"

    out = []
    for index, kick in enumerate(kicks, 1):
        out.append({
            "min": 120 + index,
            "pen": index,
            "type": "shootout",
            "side": kick.get("team"),
            "player": (kick.get("player") or {}).get("name") or "",
            "detail": outcome.get(id(kick), ""),
        })
    return out


def map_events(summary: dict, lineups: dict | None = None,
               pstats: dict | None = None) -> list[dict] | None:
    if not summary and not lineups and not pstats:
        return None
    events: list[dict] = []
    kicks: list[dict] = []
    subs = map_substitutions(lineups or {})
    sides_with_subs = {e["side"] for e in subs}
    last_score = [0, 0]

    def score_pair(inc: dict):
        hs, as_ = inc.get("home_score"), inc.get("away_score")
        if isinstance(hs, (int, float)) and isinstance(as_, (int, float)):
            return [int(hs), int(as_)]
        return None

    for period in summary.get("periods") or []:
        is_shootout = "penalt" in norm(period.get("period"))
        for inc in period.get("incidents") or []:
            team = inc.get("team")
            if team not in ("home", "away"):
                continue
            itype = norm(inc.get("type"))
            raw_type = str(inc.get("type") or "").strip()
            player = (inc.get("player") or {}).get("name") or ""
            minute = inc.get("minute_number")
            minute = int(minute) if isinstance(minute, (int, float)) else minute_value(inc.get("minute"))
            if is_shootout:
                if inc.get("player"):
                    kicks.append(inc)
                continue
            if itype in ("substitution out", "substitution in", "substitution",
                         "substitution - out", "substitution - in"):
                if itype in ("substitution out", "substitution - out") and player and team not in sides_with_subs:
                    events.append({
                        "min": minute,
                        "type": "sub",
                        "side": team,
                        "player": player,
                        "out": player,
                        "detail": "Sale",
                    })
                continue
            if itype == "penalty awarded":
                pair = score_pair(inc)
                scored = False
                if pair:
                    idx = 0 if team == "home" else 1
                    scored = pair[idx] > last_score[idx]
                    last_score = pair
                events.append({
                    "min": minute,
                    "type": "pen" if scored else "penalty_awarded",
                    "side": team,
                    "player": player,
                    "detail": "Penalti",
                })
                continue
            if not raw_type or itype in ("medical", "water break", "corner", "offside"):
                continue
            kind = EVENT_MAP.get(itype) or "other"
            detail = ""
            reason = reason_es(inc.get("reason"))
            if kind in ("goal", "pen", "own"):
                assist = (inc.get("assist_player") or {}).get("name")
                if assist:
                    detail = "Asist. " + assist
                if kind == "own" and not detail:
                    detail = "Propia puerta"
                if reason and norm(inc.get("reason")) not in ("regular play", ""):
                    detail = (detail + " · " if detail else "") + reason
            elif kind in ("yellow", "red", "var", "disallowed", "pen_miss"):
                detail = reason
            elif kind == "other":
                detail = raw_type + ((" · " + reason) if reason and reason != raw_type else "")
            pair = score_pair(inc)
            if pair:
                last_score = pair
            events.append({
                "min": minute,
                "type": kind,
                "side": team,
                "player": player,
                "detail": detail,
            })

    events.extend(subs)
    pens = None
    if summary.get("home_pens") is not None and summary.get("away_pens") is not None:
        pens = [summary.get("home_pens"), summary.get("away_pens")]
    events.extend(map_shootout(kicks, pstats or {}, pens))
    events.sort(key=lambda e: e["min"])
    return events


def clean_venue(value: str) -> str:
    text = re.sub(r"\s+", " ", str(value or "")).strip()
    text = re.sub(r"^(neutral location|neutral venue)\s*[-–]\s*", "", text,
                  flags=re.IGNORECASE)
    if norm(text) in ("first leg", "second leg", "leg 1", "leg 2", "1st leg", "2nd leg"):
        return ""
    return text.rstrip(".").strip()


PHASE_WORDS = {
    "play offs": "PLAY OFFS",
    "playoffs": "PLAY OFFS",
    "semi-finals": "SEMIFINALES",
    "semi finals": "SEMIFINALES",
    "quarter-finals": "CUARTOS",
    "quarter finals": "CUARTOS",
    "round of 16": "OCTAVOS",
    "final": "FINAL",
    "apertura": "APERTURA",
    "clausura": "CLAUSURA",
}


def phase_label(label: str) -> str:
    parts = [p.strip() for p in re.split(r"\s*[-–]\s*", str(label or "")) if p.strip()]
    return " · ".join(PHASE_WORDS.get(norm(p), p.upper()) for p in parts)


def phase_short(label: str) -> str:
    parts = [p.strip() for p in re.split(r"\s*[-–]\s*", str(label or "")) if p.strip()]
    if not parts:
        return ""
    return PHASE_WORDS.get(norm(parts[-1]), parts[-1].upper())[:12]


def parse_round(label: str) -> int | None:
    match = re.search(r"(?:round|jornada|matchday)\s*(\d+)", norm(label))
    if not match:
        match = re.fullmatch(r"\s*(\d+)\s*", str(label or ""))
    return int(match.group(1)) if match else None


def round_badge(label: str) -> str:
    if not label:
        return ""
    parts = [p.strip() for p in re.split(r"\s*[-–]\s*", str(label)) if p.strip()]
    for part in reversed(parts):
        key = norm(part)
        if key in ROUND_BADGES:
            return ROUND_BADGES[key]
    return (parts[-1] if parts else "").upper()[:10]


def merge_teams(base: list[dict], extra: list[dict]) -> list[dict]:
    merged = {t["id"]: dict(t) for t in base if t and t.get("id")}
    for team in extra:
        old = merged.get(team["id"])
        if not old:
            merged[team["id"]] = dict(team)
            continue
        if not old.get("src") and team.get("src"):
            old["src"] = team["src"]
        if not old.get("short") and team.get("short"):
            old["short"] = team["short"]
    return list(merged.values())


STAT_KEYS = {
    "ball possession": "possession",
    "total shots": "shots",
    "shots on target": "onTarget",
    "corner kicks": "corners",
    "fouls": "fouls",
    "expected goals xg": "xg",
}


ZONE_CODES = {
    "q1": "ucl", "q2": "uel", "q3": "uecl", "q4": "uecl",
    "p1": "ucl", "p2": "uel", "p3": "uecl",
    "r1": "rel", "r2": "rel", "r3": "rel",
}


def map_table(data: dict) -> tuple[list[dict] | None, list[dict]]:
    """Tabla real -> filas + equipos ad-hoc que haya que registrar."""
    rows = data.get("standings") or []
    if len(rows) < 4:
        return None, []
    out, extra = [], {}
    for row in rows:
        team = row.get("team") or {}
        name = team.get("name") or ""
        if not name:
            continue
        tid = map_team(name, team.get("short_name")) or slugify(name)
        colour = str(row.get("zone_colour") or "").strip().lstrip("#")
        zone_raw = str(row.get("zone") or "").strip().lower()
        zone = zone_raw if zone_raw in ("ucl", "uel", "uecl", "rel") else ZONE_CODES.get(zone_raw)
        if not zone:
            if zone_raw.startswith("q1") or zone_raw.startswith("p1"):
                zone = "ucl"
            elif zone_raw.startswith("q2"):
                zone = "uel"
            elif zone_raw.startswith("q3"):
                zone = "uecl"
            elif zone_raw.startswith("r") or zone_raw.startswith("releg"):
                zone = "rel"
            else:
                zone = ""
        out.append({
            "team": tid,
            "rank": row.get("rank") or (len(out) + 1),
            "pj": row.get("matches_played") or 0,
            "dg": row.get("goal_difference") or 0,
            "pts": row.get("points") or 0,
            "zone": zone or "",
            "zoneColor": ("#" + colour) if re.fullmatch(r"[0-9a-fA-F]{6}", colour) else "",
        })
        if tid not in TEAM_BY_ID and tid not in extra:
            extra[tid] = {
                "id": tid,
                "name": name,
                "short": team.get("short_name") or make_short(name),
                "src": crest_url(team.get("logo")),
                "leagues": [],
            }
    return (out if len(out) >= 4 else None), list(extra.values())


def map_stats(stats: dict) -> dict | None:
    periods = stats.get("periods") or []
    if not periods:
        return None
    groups = periods[0].get("groups") or []
    out = {}
    for group in groups:
        for row in group.get("statistics") or []:
            key = STAT_KEYS.get(norm(row.get("name")))
            if not key or key in out:
                continue
            hv, av = row.get("home_value"), row.get("away_value")
            if hv is None or av is None:
                continue
            out[key] = [hv, av]
    if not out:
        return None
    for key in ("possession", "shots", "onTarget", "corners", "fouls"):
        out.setdefault(key, [0, 0])
    return out


# --------------------------------------------------------------------------- #
# Tracker
# --------------------------------------------------------------------------- #

class Tracker(threading.Thread):
    daemon = True

    def __init__(self) -> None:
        super().__init__(name="flashscore-tracker")
        self.selected_id: str | None = None
        self.force_next = False
        self.manual = False
        self.last_live = 0.0
        self.last_match = 0.0
        self.last_stats = 0.0
        self.last_standings = 0.0
        self.last_details = 0.0
        self.last_lineups = 0.0
        self.last_pstats = 0.0
        self.last_comp_table = 0.0
        self.last_fallback = 0.0
        self.fallback_rows: list[dict] = []
        self.match_cache: dict[str, dict] = {}
        self.summary_cache: dict[str, dict] = {}
        self.stats_cache: dict[str, dict] = {}
        self.standings_cache: dict[str, dict] = {}
        self.details_cache: dict[str, dict] = {}
        self.lineups_cache: dict[str, dict] = {}
        self.pstats_cache: dict[str, dict] = {}
        self.comp_table_cache: dict[str, dict] = {}

    # -- descubrimiento ---------------------------------------------------- #
    def collect_priority(self, day: int, want: tuple[str, ...]) -> list[dict]:
        try:
            data = fs_matches.get_matches("football", day=day)
        except Exception:
            return []
        out = []
        for group in data.get("competitions") or []:
            comp = group.get("competition") or {}
            for row in group.get("matches") or []:
                if row.get("status") not in want:
                    continue
                home = row.get("home") or {}
                away = row.get("away") or {}
                if not is_priority_comp(comp, home.get("name"), away.get("name")):
                    continue
                out.append(self.normalize_row(row, comp))
        return out

    def refresh_live(self) -> None:
        now = time.time()
        live_rows = self.collect_priority(0, ("live",))
        if live_rows:
            self.fallback_rows = []
            rows = live_rows
        else:
            # Sin directo en las competiciones prioritarias: se usan los
            # últimos partidos reales (terminados o programados) de esas ligas.
            if now - self.last_fallback >= 300 or not self.fallback_rows:
                finished = []
                for day in range(0, -8, -1):
                    finished.extend(self.collect_priority(day, ("finished",)))
                finished.sort(key=lambda r: r.get("startTime") or "", reverse=True)
                scheduled = []
                for day in range(0, 4):
                    scheduled.extend(self.collect_priority(day, ("scheduled",)))
                scheduled.sort(key=lambda r: r.get("startTime") or "")
                seen_ids = set()
                merged = []
                for row in finished + scheduled:
                    if row["id"] in seen_ids:
                        continue
                    seen_ids.add(row["id"])
                    merged.append(row)
                self.fallback_rows = merged
                self.last_fallback = now
            rows = list(self.fallback_rows)
        # Directo primero; los terminados más recientes y luego los programados.
        live = [r for r in rows if r.get("isLive")]
        finished = [r for r in rows if not r.get("isLive") and r.get("status") in ("FT", "PEN")]
        finished.sort(key=lambda r: r.get("startTime") or "", reverse=True)
        scheduled = [r for r in rows if r.get("status") == "PRE"]
        scheduled.sort(key=lambda r: r.get("startTime") or "")
        rows = live + finished + scheduled
        with LOCK:
            STATE["matches"] = rows[:4]
            STATE["error"] = None
        self.last_live = time.time()

    def normalize_row(self, row: dict, comp: dict) -> dict:
        now = time.time()
        minute, added, half = live_clock(row, now)
        home = team_payload(row.get("home")) or {"name": "Local", "short": ""}
        away = team_payload(row.get("away")) or {"name": "Visitante", "short": ""}
        home_id = map_team(row.get("home", {}).get("name"), row.get("home", {}).get("short_name"))
        away_id = map_team(row.get("away", {}).get("name"), row.get("away", {}).get("short_name"))
        comp_id, comp_name = map_comp(comp.get("name"), comp.get("display_name"),
                                       (comp.get("country") or {}).get("name"))
        comp_raw = str(comp.get("name") or "").strip()
        comp_base = re.split(r"\s+[-–]\s+", comp_raw)[0].strip() or comp_raw
        comp_suffix = comp_raw[len(comp_base):].strip(" -–") if comp_raw != comp_base else ""
        priority = 0 if comp_id != "otros" else 1
        if home_id and away_id:
            priority = -1
        return {
            "id": row.get("id"),
            "link": row.get("link"),
            "comp": comp_id,
            "compName": comp_name,
            "compLogo": crest_url(comp.get("logo")),
            "compLink": comp.get("link"),
            "phaseRaw": comp_suffix,
            "priority": priority,
            "isLive": row.get("status") == "live",
            "home": dict(home, overlayId=home_id),
            "away": dict(away, overlayId=away_id),
            "score": [row.get("home_score") or 0, row.get("away_score") or 0],
            "minute": minute,
            "added": added,
            "half": half,
            "status": stage_kind(row.get("stage_id"), row.get("status")),
            "stage": row.get("stage"),
            "stage_id": row.get("stage_id"),
            "round": round_number(row),
            "startTime": row.get("start_time"),
            "raw": row,
        }

    # -- selección --------------------------------------------------------- #
    def pick_auto(self, rows: list[dict]) -> dict | None:
        if not rows:
            return None
        return rows[0]

    # -- patch ------------------------------------------------------------- #
    def build_patch(self, match: dict) -> dict:
        raw = match.get("raw") or {}
        home = match["home"]
        away = match["away"]
        home_id = home.get("overlayId") or slugify(home.get("name"))
        away_id = away.get("overlayId") or slugify(away.get("name"))
        comp_id = match.get("comp") or "otros"

        teams = []
        for side, tid, src in (("home", home_id, home), ("away", away_id, away)):
            if tid in TEAM_BY_ID:
                # equipo conocido: conserva su escudo local
                continue
            # Los clubes ad-hoc se registran siempre (aunque el feed no traiga
            # escudo): el overlay usará un monograma derivado del nombre.
            teams.append({
                "id": tid,
                "name": src.get("name") or tid,
                "short": src.get("short") or make_short(src.get("name") or tid),
                "src": src.get("logo"),
                "leagues": [],
            })

        now = time.time()
        clock = {
            "at": int(now * 1000),
            "minute": match.get("minute") or 0,
            "added": match.get("added") or 0,
            "half": match.get("half") or "1H",
            "running": match.get("status") == "LIVE",
        }

        mid = match.get("id")
        summary = self.summary_cache.get(mid) or {}
        details = self.details_cache.get(mid) or {}
        phase_raw = details.get("round") or match.get("phaseRaw") or ""
        round_no = parse_round(phase_raw) or match.get("round")
        phase = "" if parse_round(phase_raw) else phase_raw
        venue = clean_venue(summary.get("venue")
                            or details.get("venue") or "")
        pens = None
        if summary.get("home_pens") is not None and summary.get("away_pens") is not None:
            pens = [summary["home_pens"], summary["away_pens"]]

        patch = {
            "home": home_id,
            "away": away_id,
            "teams": teams,
            "comp": comp_id,
            "compName": match.get("compName") or "",
            "compLogo": match.get("compLogo"),
            "score": list(match.get("score") or [0, 0]),
            "minute": match.get("minute") or 0,
            "added": match.get("added") or 0,
            "status": match.get("status") or "LIVE",
            "pens": pens,
            "venue": venue,
            "phase": phase_label(phase) if phase else "",
            "phaseShort": phase_short(phase) if phase else "",
            "date": fmt_date(iso_to_dt(raw.get("start_time"))),
            "kickoff": iso_to_dt(raw.get("start_time")).astimezone(TZ).strftime("%H:%M") if raw.get("start_time") else "",
            "clock": clock,
            "live": {
                "id": match.get("id"),
                "link": match.get("link"),
                "stage": match.get("stage"),
            },
        }
        patch["round"] = round_no
        return patch

    # -- ciclo ------------------------------------------------------------- #
    def run(self) -> None:
        while True:
            try:
                now = time.time()
                if now - self.last_live >= POLL_LIVE:
                    try:
                        self.refresh_live()
                    except Exception as exc:  # red caída / bloqueo puntual
                        with LOCK:
                            STATE["error"] = f"Flashscore: {type(exc).__name__}: {exc}"
                self.step_match()
            except Exception as exc:  # nunca muere el hilo
                with LOCK:
                    STATE["error"] = f"Tracker: {type(exc).__name__}: {exc}"
            time.sleep(1.0)

    def step_match(self) -> None:
        with LOCK:
            if STATE.get("paused"):
                return
            rows = list(STATE["matches"])
            auto = STATE["auto"]
            selected = STATE["selected"]
        if auto or not selected:
            chosen = self.pick_auto(rows)
            selected = chosen["id"] if chosen else None
        else:
            chosen = next((r for r in rows if r["id"] == selected), None)
            if not chosen:
                chosen = self.pick_auto(rows)
                selected = chosen["id"] if chosen else None
        if not chosen:
            with LOCK:
                STATE["selected"] = None
                STATE["patch"] = None
            return

        now = time.time()
        changed = False
        force = self.force_next
        if force:
            self.force_next = False
            changed = True
        if selected != self.selected_id:
            self.selected_id = selected
            self.last_match = 0
            self.last_stats = 0
            self.last_standings = 0
            self.last_details = 0
            self.last_lineups = 0
            self.last_pstats = 0
            changed = True

        mid = chosen["id"]
        if now - self.last_match >= POLL_MATCH or changed:
            try:
                self.summary_cache[mid] = fs_matches.get_summary(mid)
            except Exception:
                self.summary_cache.setdefault(mid, {})
            self.last_match = now
            changed = True
        if now - self.last_details >= POLL_DETAILS or changed:
            try:
                self.details_cache[mid] = fs_matches.get_details(mid)
            except Exception:
                self.details_cache.setdefault(mid, {})
            self.last_details = now
        if now - self.last_lineups >= POLL_LINEUPS or changed:
            try:
                self.lineups_cache[mid] = fs_matches.get_lineups(mid)
            except Exception:
                self.lineups_cache.setdefault(mid, {})
            self.last_lineups = now
        if now - self.last_stats >= POLL_STATS or changed:
            try:
                self.stats_cache[mid] = fs_matches.get_statistics(mid)
            except Exception:
                self.stats_cache.setdefault(mid, {})
            self.last_stats = now

        summary = self.summary_cache.get(mid) or {}
        shootout = chosen.get("stage_id") in (7, 11) or any(
            "penalt" in norm(period.get("period"))
            for period in summary.get("periods") or [])
        if shootout and (now - self.last_pstats >= POLL_PSTATS or changed):
            try:
                self.pstats_cache[mid] = fs_matches.get_player_statistics(mid)
            except Exception:
                self.pstats_cache.setdefault(mid, {})
            self.last_pstats = now

        table_data = self.standings_cache.get(mid) or {}
        if len(table_data.get("standings") or []) < 4:
            details = self.details_cache.get(mid) or {}
            comp_link = chosen.get("compLink") or (details.get("competition") or {}).get("link")
            comp_path = urllib.parse.urlparse(comp_link or "").path
            if comp_path and comp_path != "/":
                entry = self.comp_table_cache.get(comp_path)
                if not entry or now - entry.get("at", 0) >= POLL_COMP_TABLE:
                    try:
                        entry = {"at": now,
                                 "data": fs_tournaments.get_standings({"path": comp_path})}
                    except Exception:
                        entry = entry or {"at": now, "data": {}}
                    self.comp_table_cache[comp_path] = entry
                if (entry.get("data") or {}).get("standings"):
                    table_data = entry["data"]

        patch = self.build_patch(chosen)
        events = map_events(summary, self.lineups_cache.get(mid),
                            self.pstats_cache.get(mid) if shootout else {})
        if events is not None:
            patch["events"] = events
            # El minuto mostrado nunca puede ir por detrás de la última incidencia real.
            last_min = max((e["min"] for e in events if e.get("type") != "shootout"),
                           default=0)
            if last_min > patch["minute"]:
                base = patch["clock"].get("half") or "1H"
                half = "1H" if last_min <= 45 else ("ET" if base == "ET" else "2H")
                patch["minute"] = last_min
                patch["added"] = 0
                patch["clock"] = dict(patch["clock"], minute=last_min, added=0,
                                      half=half, at=int(now * 1000))
        stats = map_stats(self.stats_cache.get(mid) or {})
        if stats:
            patch["stats"] = stats
            patch["noStats"] = False
        else:
            patch["noStats"] = True
        table, extra = map_table(table_data)
        if table:
            patch["table"] = table
            patch["noTable"] = False
            patch["teams"] = merge_teams(patch.get("teams") or [], extra)
        else:
            patch["table"] = None
            patch["noTable"] = True

        # El reloj de pared del overlay solo cambia cuando cambia el reloj real;
        # así el SSE no reenvía el mismo estado cada segundo.
        with LOCK:
            old = STATE.get("patch")
        if old and old.get("home") == patch.get("home") and old.get("away") == patch.get("away"):
            oc, nc = old.get("clock") or {}, patch.get("clock") or {}
            if all(oc.get(k) == nc.get(k) for k in ("minute", "added", "half", "running")):
                nc["at"] = oc.get("at", nc.get("at"))
        new_json = json.dumps(patch, sort_keys=True, ensure_ascii=False)
        selected_changed = selected != self.selected_id
        self.selected_id = selected
        with LOCK:
            old = STATE.get("patch")
            old_json = json.dumps(old, sort_keys=True, ensure_ascii=False) if old else ""
            STATE["selected"] = selected
            STATE["patch"] = patch
            STATE["updated"] = int(now * 1000)
        if new_json != old_json or selected_changed or force:
            broadcast({"type": "state", "state": patch, "at": int(now * 1000)})


TRACKER = Tracker()


# --------------------------------------------------------------------------- #
# HTTP
# --------------------------------------------------------------------------- #

app = bottle.Bottle()


def cors() -> None:
    bottle.response.headers["Access-Control-Allow-Origin"] = "*"
    bottle.response.headers["Access-Control-Allow-Methods"] = "GET,POST,OPTIONS"
    bottle.response.headers["Access-Control-Allow-Headers"] = "Content-Type"


@app.hook("after_request")
def _cors() -> None:
    cors()


@app.route("/api/health")
def api_health():
    with LOCK:
        return {
            "ok": True,
            "selected": STATE["selected"],
            "matches": len(STATE["matches"]),
            "updated": STATE["updated"],
            "error": STATE["error"],
        }


@app.route("/api/live")
def api_live():
    with LOCK:
        matches = []
        for row in STATE["matches"]:
            item = {k: v for k, v in row.items() if k != "raw"}
            matches.append(item)
        return {
            "matches": matches,
            "selected": STATE["selected"],
            "auto": STATE["auto"],
            "paused": STATE["paused"],
            "error": STATE["error"],
            "updated": STATE["updated"],
        }


@app.route("/api/state")
def api_state():
    with LOCK:
        if not STATE["patch"]:
            bottle.response.status = 404
            return {"error": "sin partido en directo"}
        return STATE["patch"]


@app.route("/api/select", method=["POST", "OPTIONS"])
def api_select():
    if bottle.request.method == "OPTIONS":
        return {}
    body = bottle.request.json or {}
    match_id = body.get("id")
    auto = bool(body.get("auto"))
    pause = bool(body.get("pause"))
    with LOCK:
        if pause:
            STATE["paused"] = True
            STATE["auto"] = False
        else:
            STATE["paused"] = False
            STATE["auto"] = auto
            if match_id and not auto:
                STATE["selected"] = match_id
    if not pause:
        TRACKER.force_next = True  # al reanudar, reemite el estado aunque no cambie
    if match_id and not auto:
        TRACKER.selected_id = None  # fuerza recarga de eventos
        TRACKER.last_match = 0
    broadcast({"type": "selected", "id": match_id, "auto": auto, "paused": pause})
    return {"ok": True, "selected": match_id if not auto else None, "auto": auto, "paused": pause}


@app.route("/api/crest")
def api_crest():
    url = bottle.request.query.get("u") or ""
    parsed = urllib.parse.urlparse(url)
    host = (parsed.hostname or "").lower()
    if parsed.scheme not in ("http", "https") or not (host == "flashscore.com" or host.endswith(".flashscore.com")):
        bottle.response.status = 400
        return {"error": "url no permitida"}
    if url in CREST_CACHE:
        data, ctype = CREST_CACHE[url]
    else:
        try:
            req = urllib.request.Request(url, headers={
                "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                "Referer": "https://www.flashscore.com/",
                "Accept": "image/avif,image/webp,image/png,image/svg+xml,*/*",
            })
            with urllib.request.urlopen(req, timeout=12) as res:
                data = res.read()
                ctype = res.headers.get("Content-Type", "image/png")
        except Exception as exc:
            bottle.response.status = 404
            return {"error": "escudo no disponible", "detail": type(exc).__name__}
        CREST_CACHE[url] = (data, ctype)
    bottle.response.content_type = ctype
    bottle.response.headers["Cache-Control"] = "public, max-age=86400"
    return data


@app.route("/api/stream")
def api_stream():
    q: queue.Queue = queue.Queue(maxsize=64)
    with SUB_LOCK:
        SUBSCRIBERS.append(q)
    bottle.response.content_type = "text/event-stream"
    bottle.response.headers["Cache-Control"] = "no-cache"
    bottle.response.headers["X-Accel-Buffering"] = "no"
    bottle.response.headers["Connection"] = "keep-alive"

    def gen():
        try:
            with LOCK:
                snapshot = STATE.get("patch")
                paused = bool(STATE.get("paused"))
            if paused:
                # En pausa el overlay está en control manual: nada de reenviarle
                # el último patch en directo al conectarse.
                yield "event: selected\ndata: " + json.dumps({"type": "selected", "paused": True}) + "\n\n"
            elif snapshot:
                env = {"at": int(time.time() * 1000), "state": snapshot}
                yield "event: state\ndata: " + json.dumps(env, ensure_ascii=False) + "\n\n"
            else:
                yield "event: hello\ndata: {}\n\n"
            last_beat = time.time()
            while True:
                try:
                    item = q.get(timeout=10)
                    if item.get("type") == "state":
                        env = {"at": item.get("at") or int(time.time() * 1000), "state": item["state"]}
                        yield "event: state\ndata: " + json.dumps(env, ensure_ascii=False) + "\n\n"
                    elif item.get("type") == "selected":
                        yield "event: selected\ndata: " + json.dumps(item, ensure_ascii=False) + "\n\n"
                except queue.Empty:
                    if time.time() - last_beat > 15:
                        last_beat = time.time()
                        yield ": ping\n\n"
        finally:
            with SUB_LOCK:
                try:
                    SUBSCRIBERS.remove(q)
                except ValueError:
                    pass

    return gen()


@app.route("/")
def index():
    res = bottle.static_file("panel.html", root=str(ROOT))
    res.set_header("Cache-Control", "no-cache")
    return res


@app.route("/<filename:path>")
def static_files(filename: str):
    if filename.startswith("backend/") or filename.startswith("."):
        bottle.abort(404)
    full = (ROOT / filename).resolve()
    if ROOT not in full.parents and full != ROOT:
        bottle.abort(404)
    if not full.exists() or full.is_dir():
        bottle.abort(404)
    res = bottle.static_file(str(full.relative_to(ROOT)), root=str(ROOT))
    if full.suffix in (".html", ".js", ".css"):
        res.set_header("Cache-Control", "no-cache")
    return res


if __name__ == "__main__":
    TRACKER.start()
    print(f"Orejona LIVE en http://127.0.0.1:{PORT}/panel.html")
    print(f"Overlay:  http://127.0.0.1:{PORT}/index.html?live=1")
    print(f"API:      http://127.0.0.1:{PORT}/api/live")
    server = wsgi.Server(("127.0.0.1", PORT), app, server_name="orejona-live", numthreads=32)
    try:
        server.start()
    except KeyboardInterrupt:
        server.stop()
