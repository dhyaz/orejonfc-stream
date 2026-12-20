# Orejona FC · Overlay 16:9

Overlay de transmisión **1920×1080 con fondo transparente** para OBS. Incluye
marcador, clasificación en vivo, once inicial con equipaciones reales,
estadísticas y eventos, con tipografía y relieve 3D propios de Orejona FC.

La interfaz (overlay, panel y datos) es HTML, CSS y JS estáticos sin build. El
backend en vivo está reescrito en **Rust** (`backend-rs/`) para reducir CPU y
consumo de memoria; `backend/server.py` se conserva como referencia Python.

---

## Archivos

| Archivo | Función |
|---|---|
| `index.html` | Overlay que se carga en OBS. |
| `overlay.css` | Layout, paneles, tipografía y estados. |
| `overlay.js` | Render, rotación, API, texto 3D, escudos, camisetas e iconos. |
| `fonts.css` | Fuentes Kaushan Script y Manrope (`assets/fonts/*.woff2`). |
| `panel.html` | Panel para elegir el partido que sigue el overlay. |
| `data-core.js` | Logo oficial, competiciones y datos base. |
| `data-teams-1.js` · `data-teams-2.js` | 118 equipos y la ruta de su escudo SVG. |
| `data-kits.js` | Rutas de equipaciones DLS por equipo. |
| `data-squads.js` | Plantillas, dorsales, formaciones y colores de respaldo. |
| `assets/crests/` | Escudos vectoriales SVG de los equipos (`<id>.svg`). |
| `assets/comps/` | Logos SVG de las competiciones (`<id>.svg`). |
| `assets/brand/` | Logo oficial de Orejona FC en SVG (`logo.svg`, `logo-face.svg`). |
| `assets/fonts/` | Fuentes WOFF2 locales (Kaushan Script y Manrope). |
| `backend-rs/` | Backend en vivo en **Rust** (recomendado): scraping Flashscore, API JSON, SSE, escudos y estáticos en el puerto 8124. |
| `backend/server.py` | Backend Python de referencia (misma API y comportamiento) + estáticos. |
| `backend/vendor/flashscore-scraper/` | Scraper de Flashscore incluido en el proyecto (usado por la referencia Python). |
| `iniciar-orejona.vbs` | Lanzador Windows: arranca el backend Rust si no está activo y abre el panel. |

---

## Uso rápido

1. Arranca el backend (datos en vivo incluidos). La opción recomendada es Rust:

   ```powershell
   cd backend-rs
   cargo build --release
   target\release\orejona-backend.exe
   ```

   El ejecutable sirve el proyecto en `http://127.0.0.1:8124` (busca `panel.html`
   e `index.html` en el directorio actual o sus ancestros; se puede forzar con
   `OREJONA_ROOT`). Si el enlace MSVC no está instalado, usa el toolchain GNU
   con MinGW-w64 en el `PATH`:

   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-gnu
   $env:Path = "<ruta>\mingw64\bin;$env:Path"
   $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "gcc"
   cargo +stable-x86_64-pc-windows-gnu build --release
   ```

   Alternativa Python (referencia):

   ```powershell
   backend\.venv\Scripts\python.exe backend\server.py
   ```

   La primera vez crea el entorno e instala dependencias:

   ```powershell
   py -3.14 -m venv backend\.venv
   backend\.venv\Scripts\python.exe -m pip install -r backend\vendor\flashscore-scraper\requirements.txt
   ```

   En Windows también puedes hacer doble clic en `iniciar-orejona.vbs`: arranca
   el backend si no está activo y abre el panel en el navegador.

   En Windows, Python necesita además `tzdata` para aplicar la zona
   `Europe/Madrid` (sin él cae a UTC): `backend\.venv\Scripts\python.exe -m pip install tzdata`.
   El backend Rust usa `Europe/Madrid` directamente.

   Variables de entorno opcionales (mismos valores por defecto en ambos):
   `PORT=8124`, `POLL_LIVE=12`, `POLL_MATCH=12`, `POLL_STATS=30`,
   `POLL_STANDINGS=120`, `POLL_DETAILS=300`, `POLL_LINEUPS=30`,
   `POLL_PSTATS=60`, `POLL_COMP_TABLE=600`.

2. **OBS** → *Fuente de navegador* de **1920×1080**:

   ```
   http://127.0.0.1:8124/index.html
   ```

   Sin `?bg=1`, el fondo queda transparente. La rotación de onces (120 s) está
   activa por defecto y no muestra ninguna cuenta atrás.

3. **Panel de control**:

   ```
   http://127.0.0.1:8124/panel.html
   ```

   La tarjeta **Partidos disponibles** lista los partidos disponibles y el
   overlay se enlaza solo al primero. Pulsa un partido para fijarlo en el
   overlay o usa **Automático** para volver a la selección automática.
   **Abrir overlay** abre el overlay en otra pestaña y **Copiar URL para OBS**
   copia la dirección para pegarla como fuente de navegador. El panel no edita
   el marcador ni los equipos: todos los datos vienen del backend.

### Previsualizar el recorte

```
http://127.0.0.1:8124/index.html?bg=1&fit=0
```

`bg=1` pinta un fondo verde de previsualización y descubre el área exacta de
captura. **No lo uses en OBS.**

En la previsualización puedes acercar y recorrer el lienzo: **rueda del ratón**
hace zoom hacia el puntero, **Espacio + arrastrar** (o arrastrar con el botón
central) desplaza la vista y **0** o **doble clic** restaura el encuadre. En OBS
no afecta: la captura usa siempre el lienzo completo de 1920 × 1080.

---

## Parámetros de URL

| Parámetro | Ejemplo | Descripción |
|---|---|---|
| `home` | `barcelona` | Equipo local (id de `data-teams-*.js`). |
| `away` | `real-madrid` | Equipo visitante. |
| `comp` | `laliga` | `laliga`, `premier`, `seriea`, `bundesliga`, `ligue1`, `champions`, `europa`, `conference`. |
| `round` | `14` | Jornada. |
| `date` | `06 DIC 2026` | Fecha mostrada. |
| `kickoff` | `21:00` | Hora. |
| `venue` | `SPOTIFY CAMP NOU` | Estadio (si se omite, se deduce del local). |
| `score` | `2-1` | Marcador. |
| `min` | `67` | Minuto de juego. |
| `added` | `5` | Tiempo añadido manual: se muestra como `45+5'` o `90+5'` sin sumarse al minuto. |
| `addedMax` | `20` | Tope del contador de añadido (1–30; en 1ª parte nunca supera 10). |
| `pens` | `4-3` | Tanda de penaltis. |
| `status` | `LIVE` | `LIVE`, `HT`, `FT`, `ET`, `PEN`. |
| `kitHome` / `kitAway` | `third` | `home`, `away`, `third`. El portero toma la variante GK. |
| `side` | `away` | Once visible: `home` o `away`. |
| `rotate` | `120` | Segundos entre onces; `0` desactiva. |
| `tick` | `0` | `0` congela el reloj automático. |
| `api` / `poll` | `https://…` / `15` | Sondeo opcional de un JSON de estado. |
| `live` | `0` | `0` desactiva el stream SSE del backend. |
| `backend` | `http://127.0.0.1:8124` | URL del backend en vivo (solo necesario si el overlay no lo sirve él mismo). |
| `api` | `http://127.0.0.1:8124` | Igual que `backend`, para `panel.html` abierto desde otro origen. |

### GitHub Pages

El repositorio se publica como sitio estático en **GitHub Pages**
(`https://dhyaz.github.io/orejonfc-stream/`): el overlay (en modo demostración
sin backend), el panel y todos los datos/escudos/fuentes incluidos funcionan sin
build. GitHub Pages no ejecuta el backend, así que **el modo en directo y el
panel con datos reales se usan desde el backend local** (Rust o la referencia
Python):

```powershell
backend-rs\target\release\orejona-backend.exe
```

- Panel: `http://127.0.0.1:8124/panel.html` (mismo origen que el backend).
- Overlay para OBS: `http://127.0.0.1:8124/index.html` (o el botón
  **Copiar URL para OBS** del panel).
- Si abres el panel desde Pages, buscará el backend en
  `http://127.0.0.1:8124` (se puede cambiar con `?api=…` o guardando
  `localStorage.setItem("orejona.backend", "http://…")`). Los navegadores
  modernos (Chrome/Edge con *Local Network Access*) pueden bloquear o pedir
  permiso para que una página `https://…github.io` acceda a `127.0.0.1`; en
  ese caso usa las URLs locales anteriores, sobre todo en OBS.
- La copia de Pages sin backend sirve el overlay en modo demostración con los
  escudos y fuentes locales.

Ejemplo de final con penaltis:

```
index.html?min=90&added=5&pens=4-3&status=FT&score=1-1
```

---

## API en vivo

La API está disponible en `window.OREGONA_OVERLAY`:

```js
OREGONA_OVERLAY.update({ score: [2, 2], minute: 78, added: 2, status: "LIVE" });
OREGONA_OVERLAY.rotate();       // cambia el once visible
OREGONA_OVERLAY.state();        // copia del estado actual
```

También acepta `postMessage`:

```js
overlayWindow.postMessage({ type: "orejona:update", payload: { minute: 80 } }, "*");
overlayWindow.postMessage({ type: "orejona:rotate" }, "*");
```

Campos adicionales del parche: `events`, `stats` y `table` (arrays con el mismo
formato que los datos de demostración).

### BroadcastChannel

El overlay escucha el canal **`orejona-overlay`** (útil para integraciones
externas; el panel actual ya no lo usa):

- `{ type: "orejona:update", payload: { … } }`
- `{ type: "orejona:rotate" }`
- `{ type: "orejona:ping" }` → responde `{ type: "orejona:pong", state }`

### Backend en vivo

`backend-rs` (Rust) y `backend/server.py` (referencia Python) sirven el overlay
y el panel, y además:

- Sondea `matches/live` cada ~12 s y sigue el partido elegido (o el primero).
- Pide detalle (`summary`, `statistics`) cada 12/30 s y clasificación cada 2 min.
- Publica el estado en **SSE** (`GET /api/stream`) y en JSON:
  `GET /api/live`, `GET /api/state`, `POST /api/select`
  (`{id}`, `{auto:true}` o `{pause:true}`).
- Traduce el partido a un parche del overlay: equipos, escudos, competición,
  marcador, minuto, estado, eventos, estadísticas y tabla.
- Los clubes que no están entre los 118 del proyecto se añaden al vuelo con
  nombre, siglas y escudo de Flashscore; su equipación se deriva del escudo.

Flashscore no publica el minuto en el feed en vivo: se calcula con la hora de
inicio y la fase (1ª parte, descanso, 2ª parte, prórroga, penaltis) y el overlay
lo avanza cada segundo hasta la actualización siguiente. El minuto se congela
en 45 y en 90; el añadido (`45+1' … 45+10'` y `90+1' … 90+N'`) es un contador
independiente que avanza en su tramo y se reinicia al cambiar de período.

---

## Cronómetro

- **1ª parte**: avanza de 1 a 45 y se congela en 45; el exceso se muestra como
  añadido (`45+1'` … `45+10'`).
- **2ª parte**: reanuda en 46 y se congela en 90; el exceso se muestra como
  `90+1'` … `90+N'`.
- **Prórroga**: 91–120 con su propio añadido.
- El añadido puede fijarse manualmente con `?added=5` (o
  `OREGONA_OVERLAY.update({ added: 5 })`). El tope se configura con `addedMax`
  (`?addedMax=20`, por defecto 20; en 1ª parte el máximo es 10). Si el partido
  está en juego y el contador llega a su tope, el añadido sigue avanzando solo
  minuto a minuto. En modo manual sin backend, `?tick=1` (activo por defecto)
  hace lo mismo con el reloj del navegador.

---

## Datos

- **Equipos**: añade objetos `{ id, name, short, src, leagues }` en
  `data-teams-1.js` o `data-teams-2.js`.
- **Equipaciones**: añade el equipo a `data-kits.js` con sus rutas
  `home`, `away`, `third` y variantes `*-goalkeeper`.
- **Plantillas**: `data-squads.js`; si un equipo no tiene plantilla, se dibuja
  un once genérico con la formación indicada.
- Si falta una equipación, el overlay deriva los colores del escudo. Nunca
  reutiliza la camiseta de otro equipo.

Los assets DLS se cargan desde `assets.football-logos.cc`; necesitan conexión y
un origen HTTP (no abras el overlay como `file://` si quieres las camisetas).

---

## Demo incluida

Barcelona **2–1** Real Madrid, LaLiga EA Sports J14, tabla de 20 equipos.
Incluye penalti, gol anulado, VAR y tarjeta roja. Las seis variantes de
equipación del Real Madrid están disponibles con `kitAway=home|away|third`
(cada una con su portero GK).

---

## Notas de diseño

- Texto principal en **Kaushan Script** color marfil `#f1e4bd`, con relieve 3D
  dibujado en canvas mediante el motor `render3d` (extrusión, brillo superior,
  sombra inferior y halo suave).
- UI densa en **Manrope** con cifras tabulares.
- El marcador central no tiene columnas ni líneas internas: el resultado
  respira sobre el panel.
- El logo de la cabecera es el lockup oficial completo (copa + wordmark),
  recompuesto en horizontal para la franja.
- Sin etiquetas técnicas, cuentas atrás ni adornos de cámara.

---

## Créditos y licencias

Proyecto **fan, no comercial**. Los escudos y logos de clubes y competiciones
pertenecen a sus respectivos titulares y se usan únicamente como referencia
visual:

- **Escudos de clubes y competiciones**: repositorio público
  [`FCLOGO/fclogo.top`](https://github.com/FCLOGO/fclogo.top) (licencia
  *personal use only*), complementado con archivos de
  [Wikimedia Commons](https://commons.wikimedia.org/) / Wikipedia (marcas
  registradas de sus clubes, mostradas con fines informativos).
- **Equipaciones**: [football-logos.cc](https://assets.football-logos.cc/)
  (DLS) y colores de respaldo del proyecto.
- **Fuentes**: *Kaushan Script* y *Manrope*, ambas bajo SIL Open Font License
  1.1, servidas localmente como WOFF2.
- **Datos deportivos en vivo**: scrapeo del feed público de Flashscore desde el
  backend local; no se distribuyen datos en el sitio estático.
- **Código del proyecto**: Orejona FC.
