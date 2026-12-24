/* RustFin webOS: interface minima em JavaScript ES5 conservador.
   Sem fetch, sem arrow function, sem template literal, sem let ou const.
   Pensado para o Chromium 53 do webOS 4.4 e compativel com 4.x ate 26.
   Consome somente a API local /api/* do servico Rust. Contrato em CONTRATO.md.
   Auditoria visual: abrir com ?mock=1 (dados ficticios, sem rede). */
(function () {
"use strict";

/* ---------- Idiomas: pt, en, es com as mesmas chaves ---------- */
var STRINGS = {
pt: {
  app_name: "RustFin", home: "Início", movies: "Filmes", shows: "Séries",
  search: "Busca", settings: "Ajustes", connected: "Conectado",
  disconnected: "Desconectado", continue_watching: "Continuar assistindo",
  next_up: "Próximos episódios", recently_added: "Adicionados recentemente",
  minutes_left: "Faltam {minutes} min", remaining: "faltam {minutes} min",
  items_count: "{count} itens",
  connect_title: "Conectar ao servidor",
  connect_sub: "Escolha um servidor da rede ou informe o endereço.",
  available_servers: "Servidores disponíveis",
  remembered_servers: "Servidores lembrados",
  no_servers_found: "Nenhum servidor encontrado na rede.",
  searching_servers: "Procurando servidores na rede...",
  host: "Endereço do servidor", port: "Porta", username: "Usuário",
  password: "Senha", connect: "Conectar", quick_connect: "Quick Connect",
  auto_connect: "Conectar automaticamente", on: "Ligado", off: "Desligado",
  host_hint: "192.168.0.10", username_hint: "Seu usuário",
  password_hint: "Sua senha",
  quick_connect_title: "Quick Connect",
  quick_connect_hint: "Abra o RustFin ou o painel do servidor em outro aparelho e informe este código.",
  quick_connect_waiting: "Aguardando confirmação...",
  cancel: "Cancelar", connecting: "Conectando...",
  login_failed: "Não foi possível entrar. Confira usuário e senha.",
  server_unreachable: "Servidor não respondeu. Confira endereço e porta.",
  loading: "Carregando...", error_generic: "Algo deu errado ao carregar.",
  retry: "Tentar de novo",
  empty_library: "Nada por aqui ainda. Adicione filmes ou séries no servidor e volte.",
  empty_home: "Nada para mostrar ainda. Comece por Filmes ou Séries no menu ao lado.",
  search_hint: "Digite para buscar filmes e séries.",
  search_placeholder: "Buscar...",
  no_results: "Nenhum resultado para esta busca.",
  clear: "Limpar", space: "Espaço", backspace_key: "Apagar", done: "Pronto",
  play: "Assistir", resume: "Continuar", restart: "Do início",
  favorite: "Favorito", favorited: "Favoritado",
  mark_watched: "Marcar assistido", mark_unwatched: "Marcar não assistido",
  audio: "Áudio", subtitles: "Legenda", quality: "Qualidade",
  cast: "Elenco", seasons: "Temporadas", episodes: "Episódios",
  season: "Temporada {number}", episode: "Episódio {number}",
  overview_missing: "Sem sinopse disponível.",
  minutes: "{minutes} min",
  favorite_added: "Adicionado aos favoritos.",
  favorite_removed: "Removido dos favoritos.",
  watched_marked: "Marcado como assistido.",
  unwatched_marked: "Marcado como não assistido.",
  select_audio: "Escolher áudio", select_subtitles: "Escolher legenda",
  subtitles_off: "Sem legenda", select_quality: "Escolher qualidade",
  close: "Fechar", pause: "Pausar", back: "Voltar",
  player_error: "Não foi possível tocar este vídeo na TV. Tente outra qualidade ou volte e tente de novo.",
  settings_server: "Servidor", settings_profile: "Perfil",
  switch_user: "Trocar usuário", language: "Idioma", theme: "Tema",
  theme_dark: "Escuro", theme_light: "Claro", theme_oled: "OLED",
  default_quality: "Qualidade padrão", quality_auto: "Automática",
  quality_original: "Original", check_update: "Verificar atualização",
  update_available: "Versão {version} disponível",
  update_latest: "Você já está na versão mais nova.",
  update_download_hint: "Baixe o pacote em {url} e instale pelo modo desenvolvedor ou pela loja de aplicativos da TV.",
  update_failed: "Não foi possível verificar atualização agora.",
  version: "Versão {version}", sign_out: "Sair",
  sign_out_hint: "Desconecta deste servidor e volta para a tela de conexão.",
  server_hint: "Servidor conectado agora.",
  profile_hint: "Usuário conectado agora.",
  language_hint: "Idioma da interface.",
  theme_hint: "Escuro, claro ou preto OLED.",
  quality_hint: "Qualidade usada ao começar a assistir.",
  auto_connect_hint: "Entrar sozinho ao abrir o RustFin.",
  update_hint: "Procura uma versão nova do RustFin.",
  not_connected: "Nenhum servidor conectado",
  language_pt: "Português", language_en: "English", language_es: "Español",
  signed_out: "Você saiu do servidor.",
  direct_play: "Reprodução direta", transcoding: "Transcodificação no servidor",
  your_library: "Sua biblioteca", in_library: "Na sua biblioteca",
  greeting_morning: "Bom dia", greeting_afternoon: "Boa tarde",
  greeting_evening: "Boa noite", ends_at: "termina às {time}",
  speed: "Velocidade",
  subtitle_label: "legenda em {language}"
},
en: {
  app_name: "RustFin", home: "Home", movies: "Movies", shows: "Shows",
  search: "Search", settings: "Settings", connected: "Connected",
  disconnected: "Disconnected", continue_watching: "Continue Watching",
  next_up: "Next Up", recently_added: "Recently Added",
  minutes_left: "{minutes} min left", remaining: "{minutes} min left",
  items_count: "{count} items",
  connect_title: "Connect to server",
  connect_sub: "Pick a server on your network or type its address.",
  available_servers: "Available servers",
  remembered_servers: "Remembered servers",
  no_servers_found: "No server found on the network.",
  searching_servers: "Looking for servers on the network...",
  host: "Server address", port: "Port", username: "Username",
  password: "Password", connect: "Connect", quick_connect: "Quick Connect",
  auto_connect: "Connect automatically", on: "On", off: "Off",
  host_hint: "192.168.0.10", username_hint: "Your username",
  password_hint: "Your password",
  quick_connect_title: "Quick Connect",
  quick_connect_hint: "Open RustFin or the server dashboard on another device and enter this code.",
  quick_connect_waiting: "Waiting for confirmation...",
  cancel: "Cancel", connecting: "Connecting...",
  login_failed: "Could not sign in. Check username and password.",
  server_unreachable: "The server did not answer. Check address and port.",
  loading: "Loading...", error_generic: "Something went wrong while loading.",
  retry: "Try again",
  empty_library: "Nothing here yet. Add movies or shows on the server and come back.",
  empty_home: "Nothing to show yet. Start with Movies or Shows in the side menu.",
  search_hint: "Type to search movies and shows.",
  search_placeholder: "Search...",
  no_results: "No results for this search.",
  clear: "Clear", space: "Space", backspace_key: "Delete", done: "Done",
  play: "Play", resume: "Resume", restart: "From start",
  favorite: "Favorite", favorited: "Favorited",
  mark_watched: "Mark watched", mark_unwatched: "Mark unwatched",
  audio: "Audio", subtitles: "Subtitles", quality: "Quality",
  cast: "Cast", seasons: "Seasons", episodes: "Episodes",
  season: "Season {number}", episode: "Episode {number}",
  overview_missing: "No overview available.",
  minutes: "{minutes} min",
  favorite_added: "Added to favorites.",
  favorite_removed: "Removed from favorites.",
  watched_marked: "Marked as watched.",
  unwatched_marked: "Marked as unwatched.",
  select_audio: "Choose audio", select_subtitles: "Choose subtitles",
  subtitles_off: "Subtitles off", select_quality: "Choose quality",
  close: "Close", pause: "Pause", back: "Back",
  player_error: "This video could not play on the TV. Try another quality or go back and retry.",
  settings_server: "Server", settings_profile: "Profile",
  switch_user: "Switch user", language: "Language", theme: "Theme",
  theme_dark: "Dark", theme_light: "Light", theme_oled: "OLED",
  default_quality: "Default quality", quality_auto: "Auto",
  quality_original: "Original", check_update: "Check for updates",
  update_available: "Version {version} available",
  update_latest: "You are already on the latest version.",
  update_download_hint: "Download the package from {url} and install it through developer mode or the TV app store.",
  update_failed: "Could not check for updates right now.",
  version: "Version {version}", sign_out: "Sign out",
  sign_out_hint: "Disconnects from this server and returns to the connect screen.",
  server_hint: "Server connected right now.",
  profile_hint: "User signed in right now.",
  language_hint: "Interface language.",
  theme_hint: "Dark, light or OLED black.",
  quality_hint: "Quality used when playback starts.",
  auto_connect_hint: "Sign in by itself when RustFin opens.",
  update_hint: "Looks for a new RustFin version.",
  not_connected: "No server connected",
  language_pt: "Português", language_en: "English", language_es: "Español",
  signed_out: "You signed out of the server.",
  direct_play: "Direct play", transcoding: "Transcoding on the server",
  your_library: "Your library", in_library: "In your library",
  greeting_morning: "Good morning", greeting_afternoon: "Good afternoon",
  greeting_evening: "Good evening", ends_at: "ends at {time}",
  speed: "Speed",
  subtitle_label: "subtitles in {language}"
},
es: {
  app_name: "RustFin", home: "Inicio", movies: "Películas", shows: "Series",
  search: "Buscar", settings: "Ajustes", connected: "Conectado",
  disconnected: "Desconectado", continue_watching: "Seguir viendo",
  next_up: "Siguientes episodios", recently_added: "Añadidos recientemente",
  minutes_left: "Quedan {minutes} min", remaining: "quedan {minutes} min",
  items_count: "{count} elementos",
  connect_title: "Conectar al servidor",
  connect_sub: "Elige un servidor de la red o escribe su dirección.",
  available_servers: "Servidores disponibles",
  remembered_servers: "Servidores recordados",
  no_servers_found: "Ningún servidor encontrado en la red.",
  searching_servers: "Buscando servidores en la red...",
  host: "Dirección del servidor", port: "Puerto", username: "Usuario",
  password: "Contraseña", connect: "Conectar", quick_connect: "Quick Connect",
  auto_connect: "Conectar automáticamente", on: "Activado", off: "Desactivado",
  host_hint: "192.168.0.10", username_hint: "Tu usuario",
  password_hint: "Tu contraseña",
  quick_connect_title: "Quick Connect",
  quick_connect_hint: "Abre RustFin o el panel del servidor en otro dispositivo e ingresa este código.",
  quick_connect_waiting: "Esperando confirmación...",
  cancel: "Cancelar", connecting: "Conectando...",
  login_failed: "No se pudo iniciar sesión. Revisa usuario y contraseña.",
  server_unreachable: "El servidor no respondió. Revisa dirección y puerto.",
  loading: "Cargando...", error_generic: "Algo salió mal al cargar.",
  retry: "Intentar de nuevo",
  empty_library: "Nada por aquí todavía. Agrega películas o series en el servidor y vuelve.",
  empty_home: "Nada para mostrar todavía. Empieza por Películas o Series en el menú lateral.",
  search_hint: "Escribe para buscar películas y series.",
  search_placeholder: "Buscar...",
  no_results: "Sin resultados para esta búsqueda.",
  clear: "Limpiar", space: "Espacio", backspace_key: "Borrar", done: "Listo",
  play: "Reproducir", resume: "Continuar", restart: "Desde el inicio",
  favorite: "Favorito", favorited: "En favoritos",
  mark_watched: "Marcar visto", mark_unwatched: "Marcar no visto",
  audio: "Audio", subtitles: "Subtítulos", quality: "Calidad",
  cast: "Reparto", seasons: "Temporadas", episodes: "Episodios",
  season: "Temporada {number}", episode: "Episodio {number}",
  overview_missing: "Sin sinopsis disponible.",
  minutes: "{minutes} min",
  favorite_added: "Agregado a favoritos.",
  favorite_removed: "Quitado de favoritos.",
  watched_marked: "Marcado como visto.",
  unwatched_marked: "Marcado como no visto.",
  select_audio: "Elegir audio", select_subtitles: "Elegir subtítulos",
  subtitles_off: "Sin subtítulos", select_quality: "Elegir calidad",
  close: "Cerrar", pause: "Pausar", back: "Volver",
  player_error: "Este video no se pudo reproducir en la TV. Prueba otra calidad o vuelve e inténtalo de nuevo.",
  settings_server: "Servidor", settings_profile: "Perfil",
  switch_user: "Cambiar usuario", language: "Idioma", theme: "Tema",
  theme_dark: "Oscuro", theme_light: "Claro", theme_oled: "OLED",
  default_quality: "Calidad predeterminada", quality_auto: "Automática",
  quality_original: "Original", check_update: "Buscar actualización",
  update_available: "Versión {version} disponible",
  update_latest: "Ya estás en la versión más nueva.",
  update_download_hint: "Descarga el paquete en {url} e instálalo por el modo desarrollador o la tienda de aplicaciones de la TV.",
  update_failed: "No se pudo buscar actualización ahora.",
  version: "Versión {version}", sign_out: "Salir",
  sign_out_hint: "Se desconecta de este servidor y vuelve a la pantalla de conexión.",
  server_hint: "Servidor conectado ahora.",
  profile_hint: "Usuario conectado ahora.",
  language_hint: "Idioma de la interfaz.",
  theme_hint: "Oscuro, claro o negro OLED.",
  quality_hint: "Calidad usada al empezar a reproducir.",
  auto_connect_hint: "Entrar solo al abrir RustFin.",
  update_hint: "Busca una versión nueva de RustFin.",
  not_connected: "Ningún servidor conectado",
  language_pt: "Português", language_en: "English", language_es: "Español",
  signed_out: "Saliste del servidor.",
  direct_play: "Reproducción directa", transcoding: "Transcodificación en el servidor",
  your_library: "Tu biblioteca", in_library: "En tu biblioteca",
  greeting_morning: "Buenos días", greeting_afternoon: "Buenas tardes",
  greeting_evening: "Buenas noches", ends_at: "termina a las {time}",
  speed: "Velocidad",
  subtitle_label: "subtítulos en {language}"
}
};

/* ---------- Utilidades ---------- */
function esc(s) {
  if (s === null || s === undefined) { return ""; }
  return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;")
    .replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}
function queryParam(name) {
  var q = window.location.search || "";
  var parts = q.replace(/^\?/, "").split("&");
  var i, kv;
  for (i = 0; i < parts.length; i++) {
    kv = parts[i].split("=");
    if (decodeURIComponent(kv[0] || "") === name) {
      return decodeURIComponent(kv[1] || "");
    }
  }
  return null;
}
function fmtTime(seconds) {
  if (!seconds || seconds < 0) { seconds = 0; }
  seconds = Math.floor(seconds);
  var h = Math.floor(seconds / 3600);
  var m = Math.floor((seconds % 3600) / 60);
  var s = seconds % 60;
  var mm = (m < 10 && h > 0) ? "0" + m : "" + m;
  var ss = s < 10 ? "0" + s : "" + s;
  return h > 0 ? h + ":" + mm + ":" + ss : mm + ":" + ss;
}
function storageGet(key) {
  try { return window.localStorage.getItem(key); } catch (e) { return null; }
}
function storageSet(key, value) {
  try { window.localStorage.setItem(key, value); } catch (e) { }
}

/* ---------- Estado global ---------- */
var MOCK = queryParam("mock") === "1";
var state = {
  lang: "pt",
  theme: "dark",
  quality: 0,
  profiles: [],
  knownServers: [],
  autoConnect: true,
  session: null,
  version: "1.0.6",
  stack: [],
  panel: null,
  focusId: null,
  scrollY: 0,
  toastTimer: null
};
function t(key, vars) {
  var table = STRINGS[state.lang] || STRINGS.pt;
  var text = table[key] || STRINGS.pt[key] || key;
  if (vars) {
    var k;
    for (k in vars) {
      if (vars.hasOwnProperty(k)) {
        text = text.split("{" + k + "}").join(String(vars[k]));
      }
    }
  }
  return text;
}
function currentScreen() {
  return state.stack.length ? state.stack[state.stack.length - 1] : null;
}
function toast(message) {
  var el = document.getElementById("toast");
  el.innerHTML = esc(message);
  el.style.display = "block";
  if (state.toastTimer) { clearTimeout(state.toastTimer); }
  state.toastTimer = setTimeout(function () { el.style.display = "none"; }, 3600);
}

/* ---------- Dados ficticios para auditoria (?mock=1) ---------- */
function mockArt(title, c1, c2, wide) {
  var w = wide ? 640 : 360;
  var h = wide ? 360 : 540;
  var svg = "<svg xmlns='http://www.w3.org/2000/svg' width='" + w + "' height='" + h + "'>" +
    "<defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'>" +
    "<stop offset='0' stop-color='" + c1 + "'/><stop offset='1' stop-color='" + c2 + "'/>" +
    "</linearGradient></defs><rect width='" + w + "' height='" + h + "' fill='url(#g)'/>" +
    "<circle cx='" + (w * 0.82) + "' cy='" + (h * 0.2) + "' r='" + (h * 0.34) + "' fill='rgba(255,255,255,0.16)'/>" +
    "<polygon points='0," + h + " " + (w * 0.42) + "," + (h * 0.42) + " " + (w * 0.72) + "," + h + "' fill='rgba(0,0,0,0.28)'/>" +
    "<polygon points='" + (w * 0.4) + "," + h + " " + (w * 0.72) + "," + (h * 0.55) + " " + w + "," + h + "' fill='rgba(0,0,0,0.2)'/>" +
    "</svg>";
  return "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
}
var MOCK_TITLES = [
  ["Maré Alta", "#062a4a", "#1b9bd8"], ["Noite Sem Lua", "#241243", "#8b5cc7"],
  ["Terra Quente", "#5a3205", "#e8a81c"], ["O Último Trem", "#04504a", "#17b8a6"],
  ["Rio de Vidro", "#0d3f8f", "#4aa3e8"], ["Céu de Papel", "#3d1a78", "#9b6dd6"],
  ["A Ponte", "#0a5c46", "#3ec98f"], ["Sinal Perdido", "#2c343c", "#7d8a96"],
  ["Porto Azul", "#073b63", "#27b6d9"], ["Cidade Baixa", "#4a1030", "#c74a7d"],
  ["Vento Sul", "#14532d", "#5cb85c"], ["Areia e Sal", "#6b4a12", "#e0b45c"],
  ["Farol do Norte", "#101d42", "#3f6fd9"], ["Casa de Vidro", "#333f4e", "#93a7bb"],
  ["O Relógio", "#3a2a10", "#c99a3f"], ["Maré Baixa", "#064e63", "#22b8cf"],
  ["Estrada Real", "#4d2c0f", "#d98a4a"], ["Jardim Secreto", "#1d4a22", "#6fbf73"],
  ["Noite no Porto", "#141a33", "#5468b8"], ["Terra Nova", "#5c3a21", "#d9a05b"],
  ["O Carteiro", "#40301a", "#b8894a"], ["Linha do Horizonte", "#0b3954", "#5aa9c9"],
  ["Vozes do Rio", "#173f35", "#4fae94"], ["Último Farol", "#2b2140", "#7d6bb8"]
];
function mockItem(i, type) {
  var row = MOCK_TITLES[i % MOCK_TITLES.length];
  var isShow = type === "series";
  return {
    id: "mock-" + type + "-" + i, name: row[0], type: isShow ? "Series" : "Movie",
    year: 2019 + (i % 7), run_time_ticks: (5400 + i * 137) * 10000000,
    playback_position_ticks: (i < 3 ? 2400 + i * 900 : 0) * 10000000,
    progress: i < 3 ? 0.45 + i * 0.17 : 0,
    image: mockArt(row[0], row[1], row[2], false),
    backdrop: mockArt(row[0], row[1], row[2], true),
    rating: 7.1 + (i % 20) / 10, genres: ["Drama", "Aventura"],
    overview: "Uma história sobre voltar para casa quando a maré muda, com personagens que precisam decidir o que fica e o que parte. Filmado entre o porto, a estrada e a cidade baixa, o longa mistura memória, família e um segredo guardado por anos.",
    is_favorite: i === 0, played: false, unplayed_item_count: isShow ? 12 : 0,
    series_name: isShow ? row[0] : null, parent_index_number: 1, index_number: i + 1,
    people: [], media_sources: [{ id: "src" + i, container: "mkv",
      video_summary: i === 1 ? "4K · HEVC" : "1080p · HEVC", streams: [] }]
  };
}
function mockList(type, count, start) {
  var out = [], i;
  for (i = 0; i < count; i++) { out.push(mockItem((start || 0) + i, type)); }
  return out;
}
function mockState() {
  return { version: "1.0.6", platform: "webos", authenticated: true,
    session: { server_url: "http://192.168.0.10:8096", server_name: "Servidor da casa",
      server_id: "mock", user_id: "u1", user_name: "Convidado", lang: state.lang },
    prefs: { auto_connect: true, lang: state.lang,
      theme: state.theme === "light" ? 1 : state.theme === "oled" ? 2 : 0,
      quality: state.quality, speed: 1, audio_lang: "", subtitle_lang: "" },
    known_servers: [{ id: "r1", name: "Servidor da casa", url: "http://192.168.0.10:8096" }],
    profiles: [{ server_url: "http://192.168.0.10:8096", server_name: "Servidor da casa",
      server_id: "mock", user_id: "u1", user_name: "Convidado", lang: state.lang }] };
}
function mockApi(method, path, body, cb) {
  setTimeout(function () {
    var clean = path.split("?")[0];
    var params = {};
    var qs = path.split("?")[1] || "";
    var parts = qs.split("&"), i, kv;
    for (i = 0; i < parts.length; i++) {
      kv = parts[i].split("=");
      if (kv[0]) { params[decodeURIComponent(kv[0])] = decodeURIComponent(kv[1] || ""); }
    }
    if (clean === "/api/state" || clean === "/api/connect" ||
        clean === "/api/profiles/switch") {
      return cb(null, mockState());
    }
    if (clean === "/api/connect/auto") {
      return cb(null, { connected: true, state: mockState() });
    }
    if (clean === "/api/servers/discover" || clean === "/api/servers") {
      return cb(null, {
        known_servers: [{ id: "r1", name: "Servidor da casa", url: "http://192.168.0.10:8096" }],
        discovered_servers: [
          { id: "d1", name: "Servidor da casa", url: "http://192.168.0.10:8096" },
          { id: "d2", name: "Servidor do escritório", url: "http://192.168.0.22:8096" }
        ] });
    }
    if (clean === "/api/quick-connect/start") { return cb(null, { code: "482913" }); }
    if (clean === "/api/quick-connect/poll") {
      return cb(null, { authenticated: true, state: mockState() });
    }
    if (clean === "/api/home") {
      var resume = mockList("movie", 3, 0);
      resume[1].backdrop = null;
      resume[1].thumb = null;
      return cb(null, {
        views: [], resume: resume,
        next_up: (function () {
          var eps = mockList("episode", 3, 6), j;
          for (j = 0; j < eps.length; j++) {
            eps[j].type = "Episode";
            eps[j].series_name = eps[j].name;
            eps[j].name = "Capítulo " + (j + 2);
            eps[j].playback_position_ticks = 0;
            eps[j].progress = 0;
          }
          return eps;
        })(),
        latest: mockList("movie", 6, 3), latest_rows: []
      });
    }
    if (clean === "/api/libraries") {
      return cb(null, { items: [
        { id: "lib-movies", name: "Filmes", type: "CollectionFolder", collection_type: "movies" },
        { id: "lib-shows", name: "Séries", type: "CollectionFolder", collection_type: "tvshows" }
      ], total: 2 });
    }
    if (clean === "/api/library") {
      var start = parseInt(params.start || "0", 10);
      var limit = parseInt(params.limit || "120", 10);
      var type = params.parent_id === "lib-shows" ? "series" : "movie";
      return cb(null, { items: mockList(type, Math.max(0, Math.min(limit, 96 - start)), start),
        total: 96, start: start });
    }
    if (clean === "/api/search") {
      var q = (params.q || "").toLowerCase();
      var found = [];
      for (i = 0; i < MOCK_TITLES.length; i++) {
        if (MOCK_TITLES[i][0].toLowerCase().indexOf(q) >= 0) {
          found.push(mockItem(i, "movie"));
        }
      }
      return cb(null, { items: found, total: found.length });
    }
    if (clean.indexOf("/api/items/") === 0 && clean.indexOf("/seasons") > 0) {
      return cb(null, { items: [
        { id: "s1", name: "", type: "Season", index_number: 1 },
        { id: "s2", name: "", type: "Season", index_number: 2 }
      ], total: 2 });
    }
    if (clean.indexOf("/episodes") > 0) {
      var eps = mockList("episode", 6, 0);
      for (i = 0; i < eps.length; i++) {
        eps[i].type = "Episode"; eps[i].name = "Capítulo " + (i + 1);
        eps[i].series_name = "Maré Alta";
      }
      return cb(null, { items: eps, total: eps.length });
    }
    if (clean.indexOf("/api/items/") === 0 && method === "GET") {
      var isSeries = clean.indexOf("series") > 0;
      var item = mockItem(0, isSeries ? "series" : "movie");
      item.people = [
        { id: "p1", name: "Ana Ribeiro", role: "Marina", type: "Actor", image: mockArt("AR", "#334155", "#64748b", false) },
        { id: "p2", name: "Bruno Sales", role: "Tomás", type: "Actor", image: mockArt("BS", "#3b2f4a", "#7d6bb8", false) },
        { id: "p3", name: "Clara Nunes", role: "Dona Rita", type: "Actor", image: mockArt("CN", "#4a2c14", "#c98a4a", false) },
        { id: "p4", name: "Diego Melo", role: "Capitão", type: "Actor", image: mockArt("DM", "#173f35", "#4fae94", false) }
      ];
      item.media_sources = [{ id: "src1", container: "mkv", video_summary: "1080p · HEVC",
        streams: [
          { index: 0, type: "Video", codec: "hevc", title: "1080p HEVC", is_default: true },
          { index: 1, type: "Audio", codec: "aac", language: "por", title: "Português · AAC 5.1", is_default: true },
          { index: 2, type: "Audio", codec: "ac3", language: "eng", title: "English · AC3 5.1", is_default: false },
          { index: 3, type: "Subtitle", codec: "srt", language: "por", title: "Português", is_default: true },
          { index: 4, type: "Subtitle", codec: "srt", language: "eng", title: "English", is_default: false }
        ] }];
      return cb(null, { item: item });
    }
    if (clean === "/api/playback-info") {
      return cb(null, { item_id: body.item_id, play_session_id: "mock-session",
        media_sources: [{ id: "src1", container: "mkv", run_time_ticks: 6730 * 10000000,
          supports_direct_play: true, supports_direct_stream: true,
          supports_transcoding: true, play_method: "DirectPlay", stream_url: "",
          default_audio_stream_index: 1, default_subtitle_stream_index: 3,
          video_summary: "1080p · HEVC", streams: [], subtitles: [] }] });
    }
    if (clean === "/api/update") {
      return cb(null, { current_version: "1.0.6", latest_version: "1.0.1",
        update_available: false, asset_name: "", download_url: "", release_url: "" });
    }
    return cb(null, { ok: true });
  }, 30);
}

/* ---------- API local do servico Rust ---------- */
function api(method, path, body, cb) {
  if (MOCK) { mockApi(method, path, body, cb); return; }
  var xhr = new XMLHttpRequest();
  xhr.open(method, path, true);
  xhr.timeout = 20000;
  if (body) { xhr.setRequestHeader("Content-Type", "application/json"); }
  xhr.onreadystatechange = function () {
    if (xhr.readyState !== 4) { return; }
    var data = null;
    try { data = xhr.responseText ? JSON.parse(xhr.responseText) : null; } catch (e) { data = null; }
    if (xhr.status >= 200 && xhr.status < 300) { cb(null, data || {}); return; }
    var message = data && data.error ? data.error : ("HTTP " + xhr.status);
    cb({ status: xhr.status, message: message, data: data }, null);
  };
  xhr.onerror = function () { cb({ status: 0, message: "network" }, null); };
  xhr.ontimeout = function () { cb({ status: 0, message: "timeout" }, null); };
  xhr.send(body ? JSON.stringify(body) : null);
}
function normalizeItem(raw) {
  if (!raw) { return raw; }
  var source = raw.media_sources && raw.media_sources.length ? raw.media_sources[0] : null;
  var audio = [], subtitles = [], i, stream;
  if (source && source.streams) {
    for (i = 0; i < source.streams.length; i++) {
      stream = source.streams[i];
      if (stream.type === "Audio") {
        audio.push({ index: stream.index, label: stream.title || stream.language || "",
          language: stream.language, isDefault: !!stream.is_default });
      } else if (stream.type === "Subtitle") {
        subtitles.push({ index: stream.index, label: stream.title || stream.language || "",
          language: stream.language, isDefault: !!stream.is_default,
          codec: (stream.codec || "").toLowerCase() });
      }
    }
  }
  var cast = [];
  if (raw.people) {
    for (i = 0; i < raw.people.length; i++) {
      cast.push({ id: raw.people[i].id, name: raw.people[i].name,
        role: raw.people[i].role, imageUrl: raw.people[i].image });
    }
  }
  return {
    id: raw.id, title: raw.name || "", type: raw.type,
    collectionType: raw.collection_type, year: raw.year,
    durationSeconds: raw.run_time_ticks ? raw.run_time_ticks / 10000000 : 0,
    resumeSeconds: raw.playback_position_ticks ? raw.playback_position_ticks / 10000000 : 0,
    progress: raw.progress || 0,
    posterUrl: raw.image, backdropUrl: raw.backdrop,
    thumbUrl: raw.thumb || raw.backdrop || raw.image,
    rating: raw.rating, genres: raw.genres || [], overview: raw.overview,
    isFavorite: !!raw.is_favorite, isWatched: !!raw.played,
    unplayedCount: raw.unplayed_item_count || 0,
    seriesName: raw.series_name, seasonNumber: raw.parent_index_number,
    episodeNumber: raw.index_number,
    cast: cast, audioTracks: audio, subtitleTracks: subtitles,
    videoSummary: source ? source.video_summary : "",
    mediaSourceId: source ? source.id : null
  };
}
function normalizeList(list) {
  var out = [], i;
  for (i = 0; i < (list || []).length; i++) { out.push(normalizeItem(list[i])); }
  return out;
}
var THEME_BY_INDEX = ["dark", "light", "oled"];
function applyPrefs(prefs) {
  if (!prefs) { return; }
  if (prefs.lang) { state.lang = prefs.lang; }
  if (typeof prefs.theme === "number") {
    state.theme = THEME_BY_INDEX[prefs.theme] || "dark";
  } else if (prefs.theme) { state.theme = prefs.theme; }
  if (typeof prefs.quality === "number") { state.quality = prefs.quality; }
  if (typeof prefs.auto_connect === "boolean") { state.autoConnect = prefs.auto_connect; }
  document.body.className = state.theme === "dark" ? "" : "theme-" + state.theme;
}
function savePrefs() {
  storageSet("rustfin.lang", state.lang);
  storageSet("rustfin.theme", state.theme);
  storageSet("rustfin.quality", String(state.quality));
  storageSet("rustfin.autoConnect", state.autoConnect ? "1" : "0");
  api("POST", "/api/prefs", {
    lang: state.lang,
    theme: THEME_BY_INDEX.indexOf(state.theme),
    quality: state.quality,
    auto_connect: state.autoConnect
  }, function () { });
}
function applyState(data) {
  if (!data) { return; }
  if (data.version) { state.version = data.version; }
  if (data.prefs) { applyPrefs(data.prefs); }
  state.profiles = data.profiles || [];
  state.knownServers = data.known_servers || [];
  if (data.authenticated && data.session) {
    state.session = {
      server: { name: data.session.server_name, address: data.session.server_url,
        id: data.session.server_id },
      user: { id: data.session.user_id, name: data.session.user_name }
    };
  } else {
    state.session = null;
  }
}
function parseServerUrl(url) {
  var match = /^(?:https?:\/\/)?([^\/:]+)(?::([0-9]+))?/.exec(url || "");
  if (!match) { return { host: url || "", port: "8096" }; }
  return { host: match[1], port: match[2] || "8096" };
}

/* ---------- Foco do controle: espacial, sempre visivel ---------- */
function focusables(root) {
  var nodes = (root || document).querySelectorAll(".focusable");
  var out = [], i, r;
  for (i = 0; i < nodes.length; i++) {
    r = nodes[i].getBoundingClientRect();
    if (r.width > 0 && r.height > 0) { out.push(nodes[i]); }
  }
  return out;
}
function setFocus(el) {
  if (!el) { return; }
  /* So os dois cartoes envolvidos mudam de classe. Reescrever a
     classe de todos a cada tecla forcava recalculo de estilo da
     tela inteira no Chromium 53 e piscava ao navegar. */
  var prev = focusedEl();
  if (prev && prev !== el && prev.classList) { prev.classList.remove("focused"); }
  if (el.classList) { el.classList.add("focused"); }
  else if (el.className.indexOf("focused") < 0) { el.className += " focused"; }
  state.focusId = el.getAttribute("data-focus-id");
  /* Campo de texto real focado no navegador: e nele que o teclado do
     Remo insere texto pelo IME da TV (insertText, deleteCharacters,
     sendEnterKey). Sem input focado, o texto nao chega ao app. */
  try {
    if (el.tagName === "INPUT") {
      if (document.activeElement !== el) { el.focus(); }
      var end = el.value ? el.value.length : 0;
      if (el.setSelectionRange) { el.setSelectionRange(end, end); }
    } else if (document.activeElement &&
               document.activeElement.tagName === "INPUT") {
      document.activeElement.blur();
    }
  } catch (e) { }
  ensureVisible(el);
}
function focusedEl() {
  return document.querySelector(".focusable.focused");
}
function ensureVisible(el) {
  var row = el;
  while (row && row.className && String(row.className).indexOf("hrow") < 0 &&
         String(row.className).indexOf("season-row") < 0) { row = row.parentNode; }
  if (row && row !== document) {
    var target = el.offsetLeft - 24;
    if (target < 0) { target = 0; }
    if ((el.offsetLeft + el.offsetWidth > row.scrollLeft + row.clientWidth ||
         el.offsetLeft < row.scrollLeft) && row.scrollLeft !== target) {
      row.scrollLeft = target;
    }
  }
  var panelList = el;
  while (panelList && panelList.className &&
         String(panelList.className).indexOf("panel-options") < 0) {
    panelList = panelList.parentNode;
  }
  if (panelList && panelList !== document) {
    var pr = el.getBoundingClientRect();
    var cr2 = panelList.getBoundingClientRect();
    if (pr.bottom > cr2.bottom - 6) {
      panelList.scrollTop += pr.bottom - (cr2.bottom - 6);
    } else if (pr.top < cr2.top + 6) {
      panelList.scrollTop -= (cr2.top + 6) - pr.top;
      if (panelList.scrollTop < 0) { panelList.scrollTop = 0; }
    }
  }
  var inner = document.getElementById("scroll-inner");
  if (inner && inner.contains(el)) {
    var rect = el.getBoundingClientRect();
    var viewH = window.innerHeight || 1080;
    if (rect.bottom > viewH - 36) {
      state.scrollY += rect.bottom - (viewH - 36);
    } else if (rect.top < 36 && state.scrollY > 0) {
      state.scrollY -= 36 - rect.top;
      if (state.scrollY < 0) { state.scrollY = 0; }
    }
    var transform = "translateY(" + (-state.scrollY) + "px)";
    if (inner.style.transform !== transform) {
      inner.style.webkitTransform = transform;
      inner.style.transform = transform;
    }
  }
}
function moveFocus(dir) {
  var root = state.panel ? document.getElementById("panel-root") : document;
  var list = focusables(root);
  if (!list.length) { return; }
  var cur = focusedEl();
  if (!cur || list.indexOf(cur) < 0) { setFocus(list[0]); return; }
  var cr = cur.getBoundingClientRect();
  var cx = cr.left + cr.width / 2;
  var cy = cr.top + cr.height / 2;
  var best = null, bestScore = null, i, r, x, y, dx, dy, score;
  for (i = 0; i < list.length; i++) {
    if (list[i] === cur) { continue; }
    r = list[i].getBoundingClientRect();
    x = r.left + r.width / 2; y = r.top + r.height / 2;
    dx = x - cx; dy = y - cy;
    if (dir === "left" && dx > -8) { continue; }
    if (dir === "right" && dx < 8) { continue; }
    if (dir === "up" && dy > -8) { continue; }
    if (dir === "down" && dy < 8) { continue; }
    if (dir === "left" || dir === "right") {
      score = Math.abs(dx) + Math.abs(dy) * 3;
    } else {
      score = Math.abs(dy) + Math.abs(dx) * 3;
    }
    if (bestScore === null || score < bestScore) { bestScore = score; best = list[i]; }
  }
  if (best) { setFocus(best); }
}
function restoreFocus(preferredId) {
  var list = focusables(state.panel ? document.getElementById("panel-root") : document);
  if (!list.length) { return; }
  var wanted = preferredId || state.focusId;
  var i;
  if (wanted) {
    for (i = 0; i < list.length; i++) {
      if (list[i].getAttribute("data-focus-id") === wanted) { setFocus(list[i]); return; }
    }
  }
  for (i = 0; i < list.length; i++) {
    if (list[i].getAttribute("data-autofocus") === "1") { setFocus(list[i]); return; }
  }
  setFocus(list[0]);
}

/* ---------- Renderizacao e pilha de telas ---------- */
var renderToken = 0;
function render(preferredFocusId) {
  renderToken++;
  var screen = currentScreen();
  if (!screen) { return; }
  state.scrollY = screen.scrollY || 0;
  /* Player: ver renderOverlay em playerScreen. */
  /* No player, redesenho troca so o overlay. Tirar o <video> do
     DOM e reinserir, mesmo sendo o mesmo elemento, derruba o
     pipeline de midia do webOS e a reproducao morre. O elemento
     de video nasce uma vez e ninguem toca nele no redesenho. */
  var overlay = screen.name === "player" ?
    document.getElementById("player-overlay") : null;
  if (overlay && document.getElementById("player-video")) {
    overlay.innerHTML = screen.renderOverlay(screen);
  } else {
    document.getElementById("app").innerHTML = screen.render(screen);
  }
  renderPanel();
  restoreFocus(preferredFocusId);
}
function rerenderKeepingFocus() {
  var screen = currentScreen();
  if (screen) { screen.scrollY = state.scrollY; }
  render(state.focusId);
}
function pushScreen(screen) {
  var cur = currentScreen();
  if (cur) { cur.scrollY = state.scrollY; cur.savedFocusId = state.focusId; }
  state.stack.push(screen);
  state.focusId = null;
  render();
  if (screen.onEnter) { screen.onEnter(screen); }
}
function replaceStack(screen) {
  teardownScreen(currentScreen());
  state.stack = [screen];
  state.focusId = null;
  render();
  if (screen.onEnter) { screen.onEnter(screen); }
}
function teardownScreen(screen) {
  if (screen && screen.onLeave) { screen.onLeave(screen); }
}
function goBack() {
  if (state.panel) { closePanel(); return; }
  if (state.stack.length > 1) {
    teardownScreen(state.stack.pop());
    var screen = currentScreen();
    state.focusId = screen.savedFocusId || null;
    render(screen.savedFocusId);
    if (screen.onResume) { screen.onResume(screen); }
    return;
  }
  exitApp();
}
function exitApp() {
  try {
    if (window.PalmSystem && window.PalmSystem.platformBack) {
      window.PalmSystem.platformBack();
      return;
    }
  } catch (e) { }
  try { window.close(); } catch (e2) { }
}
function stillCurrent(screen, token) {
  return currentScreen() === screen && (token === undefined || token === renderToken || true);
}

/* ---------- Pecas visuais compartilhadas ---------- */
var RAIL_ITEMS = [
  { id: "home", key: "home" }, { id: "movies", key: "movies" },
  { id: "shows", key: "shows" }, { id: "search", key: "search" },
  { id: "settings", key: "settings" }
];
var RAIL_ICONS = {
  home: "<path d='M5 20 L20 6 L35 20 M10 17 V34 H30 V17' fill='none' stroke='currentColor' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/>",
  movies: "<rect x='4' y='8' width='32' height='24' rx='4' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M13 8 V32 M27 8 V32' stroke='currentColor' stroke-width='3'/>",
  shows: "<rect x='4' y='12' width='32' height='22' rx='4' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M12 3 L20 12 L28 3' fill='none' stroke='currentColor' stroke-width='3' stroke-linecap='round'/>",
  search: "<circle cx='17' cy='17' r='11' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M25 25 L35 35' stroke='currentColor' stroke-width='3.4' stroke-linecap='round'/>",
  settings: "<circle cx='20' cy='20' r='6' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M20 4 V11 M20 29 V36 M4 20 H11 M29 20 H36 M9 9 L14 14 M26 26 L31 31 M31 9 L26 14 M14 26 L9 31' stroke='currentColor' stroke-width='3.4' stroke-linecap='round'/>"
};
function logoHtml() {
  return "<span class='logo-mark'><svg width='52' height='52' viewBox='0 0 52 52'>" +
    "<defs><linearGradient id='rf-grad' x1='0' y1='0' x2='0' y2='1'>" +
    "<stop offset='0' stop-color='#00a4dc'/><stop offset='1' stop-color='#aa5cc3'/>" +
    "</linearGradient></defs><circle cx='26' cy='26' r='26' fill='url(#rf-grad)'/>" +
    "<polygon points='19,15 19,37 39,26' fill='#ffffff'/></svg></span>" +
    "<span class='logo-name'>" + esc(t("app_name")) + "</span>" +
    "<span class='logo-sub'>" + esc(t("your_library")).toUpperCase() + "</span>";
}
function railHtml(activeId) {
  var html = "<div class='rail'><div class='logo'>" + logoHtml() + "</div>";
  var i;
  for (i = 0; i < RAIL_ITEMS.length; i++) {
    html += "<button type='button' class='rail-item focusable" +
      (RAIL_ITEMS[i].id === activeId ? " active" : "") +
      "' data-focus-id='rail-" + RAIL_ITEMS[i].id +
      "' data-action='rail' data-section='" + RAIL_ITEMS[i].id + "'>" +
      "<span class='rail-icon'><svg width='40' height='40' viewBox='0 0 40 40'>" +
      RAIL_ICONS[RAIL_ITEMS[i].id] + "</svg></span>" +
      esc(t(RAIL_ITEMS[i].key)) + "</button>";
  }
  var server = state.session && state.session.server ? state.session.server : null;
  html += "<div class='rail-foot'><span class='server-dot" + (server ? "" : " off") +
    "'></span><div class='server-name'>" +
    esc(server ? server.name : t("not_connected")) + "</div>" +
    "<div class='server-state'>" +
    esc(server ? t("connected") : t("disconnected")) + "</div></div></div>";
  return html;
}
function itemSub(item) {
  if (item.type === "Episode") {
    var parts = [];
    if (item.seriesName && item.seriesName !== item.title) { parts.push(item.seriesName); }
    if (item.seasonNumber) {
      parts.push("S" + item.seasonNumber + "E" + (item.episodeNumber || ""));
    }
    return parts.join(" · ");
  }
  var out = [];
  if (item.year) { out.push(String(item.year)); }
  if (item.type === "Series" && item.unplayedCount) {
    out.push(t("items_count", { count: item.unplayedCount }));
  }
  return out.join(" · ");
}
function cardHtml(item, kind, focusId, autofocus) {
  var wide = kind === "wide";
  var art = wide ? (item.thumbUrl || item.backdropUrl || item.posterUrl)
                 : (item.posterUrl || item.thumbUrl);
  var html = "<button type='button' class='card " + (wide ? "card-wide" : "card-poster") +
    " focusable' data-focus-id='" + esc(focusId) + "'" +
    (autofocus ? " data-autofocus='1'" : "") +
    " data-action='open-item' data-item-id='" + esc(item.id) + "'>";
  html += "<div class='art'>";
  if (art) {
    html += "<img src='" + esc(art) + "' alt=''>";
  } else {
    html += "<div class='fallback-title'>" + esc(item.title) + "</div>";
  }
  if (wide) {
    var qual = qualityBadge(item);
    if (qual) { html += "<div class='quality-badge'>" + esc(qual) + "</div>"; }
    html += "<div class='play-badge'><span class='tri'></span></div>";
  }
  if (item.progress && item.progress > 0) {
    html += "<div class='progress'><div class='progress-fill' style='width:" +
      Math.round(Math.min(1, item.progress) * 100) + "%'></div></div>";
  }
  html += "</div><div class='card-title'>" + esc(item.title) + "</div>";
  var sub = itemSub(item);
  if (wide && item.durationSeconds && item.resumeSeconds) {
    var left = Math.max(1, Math.round((item.durationSeconds - item.resumeSeconds) / 60));
    sub = t("minutes_left", { minutes: left });
  }
  if (sub) { html += "<div class='card-sub'>" + esc(sub) + "</div>"; }
  html += "</button>";
  return html;
}
function qualityBadge(item) {
  var summary = item.videoSummary || "";
  if (/2160|4K/i.test(summary)) { return "4K"; }
  var match = /(1080|720|480|360)p/i.exec(summary);
  return match ? match[1] + "p" : "";
}
function rowHtml(titleKey, items, kind, prefix, first, autofocusFirst) {
  if (!items || !items.length) { return ""; }
  var html = "<div class='row-title" + (first ? " first" : "") + "'>" +
    esc(t(titleKey)) + "</div><div class='hrow'>";
  var i;
  for (i = 0; i < items.length; i++) {
    html += cardHtml(items[i], kind, prefix + "-" + i, autofocusFirst && i === 0);
  }
  return html + "</div>";
}
function errorHtml(screen) {
  if (!screen.error) { return ""; }
  return "<div class='error-box'>" + esc(screen.error) + "</div>" +
    "<button type='button' class='btn focusable' data-focus-id='retry' " +
    "data-autofocus='1' data-action='retry'>" + esc(t("retry")) + "</button>";
}

/* ---------- Painel sobreposto, sempre com X ---------- */
function openPanel(panel) {
  panel.savedFocusId = state.focusId;
  state.panel = panel;
  renderPanel();
  restoreFocus(panel.autofocusId || null);
}
function closePanel() {
  var panel = state.panel;
  state.panel = null;
  if (panel && panel.onClose) { panel.onClose(); }
  renderPanel();
  if (panel && panel.savedFocusId) { restoreFocus(panel.savedFocusId); }
}
function renderPanel() {
  var root = document.getElementById("panel-root");
  var panel = state.panel;
  if (!panel) { root.innerHTML = ""; return; }
  var html = "<div class='panel-overlay'><div class='panel'>";
  html += "<button type='button' class='panel-close focusable' data-focus-id='panel-close' " +
    "data-action='panel-close' aria-label='" + esc(t("close")) + "'>&#10005;</button>";
  html += "<div class='panel-title'>" + esc(panel.title) + "</div>";
  html += panel.bodyHtml ? panel.bodyHtml() : "";
  html += "</div></div>";
  root.innerHTML = html;
}
function optionsPanel(title, options, selectedId, onPick) {
  openPanel({
    title: title,
    autofocusId: "panel-opt-" + selectedId,
    bodyHtml: function () {
      var html = "<div class='panel-options'>", i;
      for (i = 0; i < options.length; i++) {
        html += "<button type='button' class='panel-option focusable" +
          (String(options[i].id) === String(selectedId) ? " selected" : "") +
          "' data-focus-id='panel-opt-" + esc(options[i].id) +
          "' data-action='panel-option' data-option-index='" + i + "'>" +
          esc(options[i].label) + "</button>";
      }
      return html + "</div>";
    },
    onOption: function (index) {
      var picked = options[index];
      closePanel();
      if (picked && onPick) { onPick(picked); }
    }
  });
}

/* ---------- Teclado na tela ---------- */
var KEY_ROWS = [
  "1234567890",
  "qwertyuiop",
  "asdfghjkl",
  "zxcvbnm.-_"
];
function keyboardHtml(prefix) {
  var html = "<div class='keyboard'>";
  var r, c, ch;
  for (r = 0; r < KEY_ROWS.length; r++) {
    for (c = 0; c < KEY_ROWS[r].length; c++) {
      ch = KEY_ROWS[r].charAt(c);
      html += "<button type='button' class='key focusable' data-focus-id='" +
        prefix + "-key-" + esc(ch) + "'" +
        "" +
        " data-action='key' data-char='" + esc(ch) + "'>" +
        esc(ch) + "</button>";
    }
    html += "<br>";
  }
  html += "<button type='button' class='key wide focusable' data-focus-id='" + prefix +
    "-key-at' data-action='key' data-char='@'>@</button>";
  html += "<button type='button' class='key wide focusable' data-focus-id='" + prefix +
    "-key-space' data-action='key' data-char=' '>" + esc(t("space")) + "</button>";
  html += "<button type='button' class='key wide focusable' data-focus-id='" + prefix +
    "-key-back' data-action='key-back'>" + esc(t("backspace_key")) + "</button>";
  html += "<button type='button' class='key wide focusable' data-focus-id='" + prefix +
    "-key-clear' data-action='key-clear'>" + esc(t("clear")) + "</button>";
  html += "</div>";
  return html;
}
function keyboardPanel(title, initial, masked, onDone) {
  var value = initial || "";
  function syncInput() {
    var el = document.getElementById("kb-display");
    if (el && el.value !== value) { el.value = value; }
  }
  function display() {
    if (!value) { return "<span class='muted'>" + esc(title) + "</span>"; }
    if (masked) {
      var dots = "", i;
      for (i = 0; i < value.length; i++) { dots += "•"; }
      return esc(dots);
    }
    return esc(value);
  }
  openPanel({
    title: title,
    autofocusId: "kb-input",
    bodyHtml: function () {
      return "<input class='panel-input focusable' id='kb-display' type='" +
        (masked ? "password" : "text") + "' data-focus-id='kb-input' " +
        "data-action='kb-input' autocomplete='off' placeholder='" +
        esc(title) + "' value='" + esc(value) + "'>" +
        keyboardHtml("kb") +
        "<button type='button' class='btn primary focusable' data-focus-id='kb-done' " +
        "data-action='kb-done' style='margin-top:18px'>" + esc(t("done")) + "</button>";
    },
    onKey: function (ch) {
      value += ch;
      syncInput();
    },
    onText: function (text) { value = text; },
    onKeyBack: function () {
      value = value.substring(0, Math.max(0, value.length - 1));
      syncInput();
    },
    onKeyClear: function () {
      value = "";
      syncInput();
    },
    onDone: function () {
      var result = value;
      closePanel();
      if (onDone) { onDone(result); }
    }
  });
}

/* ---------- Tela de conexao ---------- */
function fieldHtml(id, labelKey, value, hintKey, masked) {
  /* Input real, nao botao: o teclado do Remo e o teclado virtual da TV
     inserem texto no campo focado pelo IME. Enter avanca, clicar abre
     o teclado na tela para o controle comum. */
  return "<div class='field'><label>" + esc(t(labelKey)) + "</label>" +
    "<input class='field-box focusable' data-focus-id='field-" + id +
    "' data-action='edit-field' data-field='" + id + "' type='" +
    (masked ? "password" : "text") + "' autocomplete='off' placeholder='" +
    esc(t(hintKey)) + "' value='" + esc(value || "") + "'></div>";
}
function connectScreen(prefill) {
  var screen = {
    name: "connect",
    discovered: null, remembered: null, error: null, busy: false,
    form: {
      host: (prefill && prefill.host) || "",
      port: (prefill && prefill.port) || "8096",
      username: (prefill && prefill.username) || "",
      password: ""
    },
    render: function (s) {
      var html = "<div class='content full'><div class='connect-wrap' id='scroll-inner'>";
      html += "<div class='logo' style='margin-bottom:26px'>" + logoHtml() + "</div>";
      html += "<div class='screen-title'>" + esc(t("connect_title")) + "</div>";
      html += "<div class='muted' style='font-size:27px;margin:-14px 0 30px 0'>" +
        esc(t("connect_sub")) + "</div>";
      if (s.error) { html += "<div class='error-box'>" + esc(s.error) + "</div>"; }
      html += "<div class='connect-cols'><div class='connect-left'>";
      html += "<div class='row-title first' style='font-size:31px'>" +
        esc(t("available_servers")) + "</div>";
      if (s.discovered === null) {
        html += "<div class='muted' style='font-size:26px;margin-bottom:20px'>" +
          esc(t("searching_servers")) + "</div>";
      } else if (!s.discovered.length) {
        html += "<div class='muted' style='font-size:26px;margin-bottom:20px'>" +
          esc(t("no_servers_found")) + "</div>";
      } else {
        var i;
        for (i = 0; i < s.discovered.length; i++) {
          html += serverCardHtml(s.discovered[i], "discovered", i);
        }
      }
      if (s.remembered && s.remembered.length) {
        html += "<div class='row-title' style='font-size:31px'>" +
          esc(t("remembered_servers")) + "</div>";
        var j;
        for (j = 0; j < s.remembered.length; j++) {
          html += serverCardHtml(s.remembered[j], "remembered", j);
        }
      }
      html += "</div><div class='connect-right'>";
      html += "<div class='host-port'><div class='field-host'>" +
        fieldHtml("host", "host", s.form.host, "host_hint", false) + "</div>" +
        "<div class='field-port'>" +
        fieldHtml("port", "port", s.form.port, "port", false) + "</div></div>";
      html += fieldHtml("username", "username", s.form.username, "username_hint", false);
      html += fieldHtml("password", "password", s.form.password, "password_hint", true);
      html += "<button type='button' class='toggle-row focusable' data-focus-id='auto-connect' " +
        "data-action='toggle-auto'>" + esc(t("auto_connect")) +
        "<span class='row-value'>" + esc(t(state.autoConnect ? "on" : "off")) + "</span></button>";
      html += "<button type='button' class='btn primary focusable' data-focus-id='connect-btn' " +
        "data-autofocus='1' data-action='do-connect'>" +
        esc(s.busy ? t("connecting") : t("connect")) + "</button>";
      html += "<button type='button' class='btn focusable' data-focus-id='quick-btn' " +
        "data-action='quick-connect'>" + esc(t("quick_connect")) + "</button>";
      html += "</div></div></div></div>";
      return html;
    },
    onEnter: function (s) {
      api("GET", "/api/servers/discover", null, function (err, data) {
        function toCard(server) {
          var parsed = parseServerUrl(server.url);
          return { id: server.id, name: server.name,
            host: parsed.host, port: parsed.port };
        }
        s.discovered = err ? [] : (data.discovered_servers || []).map(toCard);
        s.remembered = err ? [] : (data.known_servers || []).map(toCard);
        if (currentScreen() === s) { rerenderKeepingFocus(); }
      });
    }
  };
  return screen;
}
function serverCardHtml(server, kind, index) {
  return "<button type='button' class='server-card focusable' data-focus-id='server-" +
    kind + "-" + index + "' data-action='pick-server' data-kind='" + kind +
    "' data-index='" + index + "'><div class='server-card-name'>" + esc(server.name) +
    "</div><div class='server-card-sub'>" + esc(server.host) + ":" + esc(server.port) +
    (server.username ? " · " + esc(server.username) : "") + "</div></button>";
}
function doConnect(screen) {
  if (screen.busy) { return; }
  screen.busy = true; screen.error = null;
  rerenderKeepingFocus();
  api("POST", "/api/connect", {
    host: screen.form.host, port: parseInt(screen.form.port, 10) || 8096,
    username: screen.form.username, password: screen.form.password
  }, function (err, data) {
    screen.busy = false;
    if (err) {
      screen.error = err.status === 401 ? t("login_failed") : t("server_unreachable");
      if (currentScreen() === screen) { rerenderKeepingFocus(); }
      return;
    }
    applyState(data);
    savePrefs();
    replaceStack(homeScreen());
  });
}
function doQuickConnect(screen) {
  if (!screen.form.host) {
    screen.error = t("server_unreachable");
    rerenderKeepingFocus();
    return;
  }
  api("POST", "/api/quick-connect/start", {
    host: screen.form.host, port: parseInt(screen.form.port, 10) || 8096
  }, function (err, data) {
    if (err || !data.code) {
      screen.error = t("server_unreachable");
      rerenderKeepingFocus();
      return;
    }
    var stopped = false;
    var timer = null;
    function poll() {
      if (stopped) { return; }
      api("POST", "/api/quick-connect/poll", {}, function (err2, status) {
          if (stopped) { return; }
          if (!err2 && status && status.authenticated) {
            stopped = true;
            applyState(status.state);
            state.panel = null;
            renderPanel();
            replaceStack(homeScreen());
            return;
          }
          timer = setTimeout(poll, 2500);
        });
    }
    openPanel({
      title: t("quick_connect_title"),
      autofocusId: "panel-close",
      bodyHtml: function () {
        return "<div style='font-size:28px;line-height:1.45'>" +
          esc(t("quick_connect_hint")) + "</div>" +
          "<div class='quick-code'>" + esc(data.code) + "</div>" +
          "<div class='muted' style='text-align:center;font-size:26px'>" +
          esc(t("quick_connect_waiting")) + "</div>";
      },
      onClose: function () {
        stopped = true;
        if (timer) { clearTimeout(timer); }
        api("POST", "/api/quick-connect/cancel", {}, function () { });
      }
    });
    poll();
  });
}

/* ---------- Inicio: fileiras curtas ---------- */
var WEEKDAYS = {
  pt: ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"],
  en: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
  es: ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"]
};
var MONTHS = {
  pt: ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."],
  en: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
  es: ["ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sep.", "oct.", "nov.", "dic."]
};
function clockHtml() {
  var now = new Date();
  var hh = now.getHours(), mm = now.getMinutes();
  var time = (hh < 10 ? "0" : "") + hh + ":" + (mm < 10 ? "0" : "") + mm;
  var date = WEEKDAYS[state.lang][now.getDay()] + ", " + now.getDate() +
    (state.lang === "en" ? " " : " de ") + MONTHS[state.lang][now.getMonth()];
  return "<div class='home-clock'><div class='clock-time'>" + time +
    "</div><div class='clock-date'>" + esc(date) + "</div></div>";
}
function greetingKey() {
  var hour = new Date().getHours();
  if (hour < 12) { return "greeting_morning"; }
  if (hour < 18) { return "greeting_afternoon"; }
  return "greeting_evening";
}
function homeRow(eyebrowKey, titleKey, items, kind, prefix, autofocusFirst, withClock) {
  if (!items || !items.length) { return ""; }
  var html = "<div class='home-head'><div class='eyebrow'>" + esc(t(eyebrowKey)) +
    "</div><div class='row-title'>" + esc(t(titleKey)) + "</div>" +
    (withClock ? clockHtml() : "") + "</div><div class='hrow'>";
  var i;
  for (i = 0; i < items.length; i++) {
    html += cardHtml(items[i], kind, prefix + "-" + i, autofocusFirst && i === 0);
  }
  return html + "</div>";
}
function homeScreen() {
  var screen = {
    name: "home", data: null, error: null,
    render: function (s) {
      var html = railHtml("home") + "<div class='content'><div id='scroll-inner'>";
      if (s.error) { html += errorHtml(s); }
      else if (!s.data) { html += "<div class='loading'>" + esc(t("loading")) + "</div>"; }
      else {
        var any = (s.data.continueWatching || []).length ||
          (s.data.nextUp || []).length ||
          (s.data.recentMovies || []).length ||
          (s.data.recentShows || []).length;
        if (!any) {
          html += "<div class='empty'>" + esc(t("empty_home")) + "</div>";
        } else {
          var first = true;
          if ((s.data.continueWatching || []).length) {
            html += homeRow(greetingKey(), "continue_watching",
              s.data.continueWatching, "wide", "home-continue", true, true);
            first = false;
          }
          if ((s.data.recentMovies || []).length) {
            html += (first ? "" : "<div class='row-block'>") +
              homeRow(first ? greetingKey() : "in_library", "recently_added",
                s.data.recentMovies, "poster", "home-recent-movies", first, first) +
              (first ? "" : "</div>");
            first = false;
          }
          if ((s.data.nextUp || []).length) {
            html += "<div class='row-block'>" +
              homeRow("in_library", "next_up", s.data.nextUp, "wide",
                "home-next", false, false) + "</div>";
          }
          if ((s.data.recentShows || []).length) {
            html += "<div class='row-block'>" +
              homeRow("in_library", "recently_added", s.data.recentShows,
                "poster", "home-recent-shows", false, false) + "</div>";
          }
        }
      }
      return html + "</div></div>";
    },
    onEnter: function (s) { loadHome(s); },
    onResume: function (s) { loadHome(s); }
  };
  return screen;
}
function loadHome(screen) {
  var firstLoad = !screen.data;
  api("GET", "/api/home?limit=12", null, function (err, data) {
    if (err) { screen.error = t("error_generic"); }
    else {
      screen.error = null;
      screen.data = {
        continueWatching: normalizeList(data.resume),
        nextUp: normalizeList(data.next_up),
        recentMovies: normalizeList(data.latest),
        recentShows: []
      };
    }
    if (currentScreen() === screen) {
      if (firstLoad && !err) { state.focusId = null; render(); }
      else { rerenderKeepingFocus(); }
    }
  });
}

/* ---------- Filmes e series: grade com janela virtualizada ---------- */
var GRID_COLS = 6;
var GRID_CARD_W = 224;
var GRID_GAP = 26;
var GRID_ROW_H = 452;
function libraryScreen(kind) {
  var screen = {
    name: kind === "series" ? "shows" : "movies",
    kind: kind, items: [], total: null, loading: false, error: null,
    focusIndex: 0,
    render: function (s) {
      var html = railHtml(s.name) + "<div class='content'><div id='scroll-inner'>";
      html += "<div class='screen-title'>" + esc(t(s.kind === "series" ? "shows" : "movies")) +
        (s.total !== null ? " <span class='muted' style='font-size:28px'>" +
          esc(t("items_count", { count: s.total })) + "</span>" : "") + "</div>";
      if (s.error) { html += errorHtml(s); }
      else if (s.total === null) { html += "<div class='loading'>" + esc(t("loading")) + "</div>"; }
      else if (!s.items.length) { html += "<div class='empty'>" + esc(t("empty_library")) + "</div>"; }
      else { html += "<div class='grid-viewport' id='grid-viewport'>" + gridWindowHtml(s) + "</div>"; }
      return html + "</div></div>";
    },
    onEnter: function (s) { loadLibraryPage(s, 0); }
  };
  return screen;
}
function gridWindowHtml(screen) {
  var rows = Math.ceil(screen.items.length / GRID_COLS);
  var focusRow = Math.floor(screen.focusIndex / GRID_COLS);
  var viewRows = 3;
  var startRow = Math.max(0, Math.min(focusRow - 1, Math.max(0, rows - viewRows)));
  var endRow = Math.min(rows, startRow + viewRows + 1);
  var html = "<div class='grid-spacer' style='height:" + (rows * GRID_ROW_H) +
    "px;top:" + (-startRow * GRID_ROW_H) + "px'>";
  var r, c, index, item, x, y;
  for (r = startRow; r < endRow; r++) {
    for (c = 0; c < GRID_COLS; c++) {
      index = r * GRID_COLS + c;
      if (index >= screen.items.length) { break; }
      item = screen.items[index];
      x = c * (GRID_CARD_W + GRID_GAP);
      y = r * GRID_ROW_H;
      html += "<button type='button' class='grid-card focusable' style='left:" + x +
        "px;top:" + y + "px;width:" + GRID_CARD_W + "px' data-focus-id='grid-" + index +
        "'" + (index === screen.focusIndex ? " data-autofocus='1'" : "") +
        " data-action='open-item' data-item-id='" + esc(item.id) +
        "' data-grid-index='" + index + "'>" +
        "<div class='art' style='width:" + GRID_CARD_W + "px;height:336px'>" +
        (item.posterUrl ? "<img src='" + esc(item.posterUrl) + "' alt=''>" :
          "<div class='fallback-title'>" + esc(item.title) + "</div>") +
        "</div><div class='card-title'>" + esc(item.title) + "</div>" +
        "<div class='card-sub'>" + esc(itemSub(item)) + "</div></button>";
    }
  }
  return html + "</div>";
}
function refreshGridWindow(screen) {
  var viewport = document.getElementById("grid-viewport");
  if (!viewport) { restoreFocus("grid-" + screen.focusIndex); return; }
  /* Reaproveita os cartoes ja na tela pelo indice: recriar a janela
     inteira a cada tecla recriava todas as capas e a interface
     piscava ao passar de um filme para outro, relato dele na TV. */
  var existing = {}, nodes = viewport.querySelectorAll(".grid-card"), i;
  for (i = 0; i < nodes.length; i++) {
    existing[nodes[i].getAttribute("data-grid-index")] = nodes[i];
  }
  var holder = document.createElement("div");
  holder.innerHTML = gridWindowHtml(screen);
  var freshSpacer = holder.firstChild;
  var freshCards = freshSpacer.querySelectorAll(".grid-card");
  var wanted = {};
  for (i = 0; i < freshCards.length; i++) {
    var index = freshCards[i].getAttribute("data-grid-index");
    wanted[index] = true;
    if (existing[index]) {
      existing[index].style.left = freshCards[i].style.left;
      existing[index].style.top = freshCards[i].style.top;
      freshSpacer.replaceChild(existing[index], freshCards[i]);
    }
  }
  viewport.innerHTML = "";
  viewport.appendChild(freshSpacer);
  restoreFocus("grid-" + screen.focusIndex);
}
function loadLibraryPage(screen, start) {
  if (screen.loading) { return; }
  if (!screen.parentId) {
    screen.loading = true;
    api("GET", "/api/libraries", null, function (err, data) {
      screen.loading = false;
      if (err) {
        screen.error = t("error_generic");
        if (currentScreen() === screen) { rerenderKeepingFocus(); }
        return;
      }
      var wanted = screen.kind === "series" ? "tvshows" : "movies";
      var views = data.items || [], i;
      for (i = 0; i < views.length; i++) {
        if (views[i].collection_type === wanted) {
          screen.parentId = views[i].id;
          break;
        }
      }
      if (!screen.parentId) {
        screen.total = 0;
        if (currentScreen() === screen) { rerenderKeepingFocus(); }
        return;
      }
      loadLibraryPage(screen, start);
    });
    return;
  }
  screen.loading = true;
  api("GET", "/api/library?parent_id=" + encodeURIComponent(screen.parentId) +
    "&start=" + start + "&limit=120",
    null, function (err, data) {
      screen.loading = false;
      if (err) {
        screen.error = t("error_generic");
      } else {
        screen.error = null;
        screen.total = data.total;
        var items = normalizeList(data.items), i;
        for (i = 0; i < items.length; i++) {
          screen.items[start + i] = items[i];
        }
        screen.items.length = Math.min(screen.items.length, data.total);
      }
      if (currentScreen() === screen) {
        if (start === 0 && !err) { state.focusId = null; render(); }
        else { rerenderKeepingFocus(); }
      }
    });
}
function gridMove(screen, dir) {
  var index = screen.focusIndex;
  var col = index % GRID_COLS;
  var target = index;
  if (dir === "left") {
    if (col === 0) { return false; }
    target = index - 1;
  } else if (dir === "right") {
    target = Math.min(screen.items.length - 1, index + 1);
  } else if (dir === "up") {
    if (index < GRID_COLS) { return false; }
    target = index - GRID_COLS;
  } else if (dir === "down") {
    target = Math.min(screen.items.length - 1, index + GRID_COLS);
  }
  if (target === index) { return true; }
  screen.focusIndex = target;
  if (target > screen.items.length - GRID_COLS * 4 &&
      screen.total !== null && screen.items.length < screen.total) {
    loadLibraryPage(screen, screen.items.length);
  }
  var el = document.querySelector(
    "[data-focus-id='grid-" + target + "']");
  if (el) { setFocus(el); return true; }
  refreshGridWindow(screen);
  return true;
}

/* ---------- Busca com teclado na tela ---------- */
function searchScreen() {
  var screen = {
    name: "search", query: "", results: null, error: null, timer: null, seq: 0,
    render: function (s) {
      var html = railHtml("search") + "<div class='content'><div id='scroll-inner'>";
      html += "<div class='search-wrap'><div class='search-left'>";
      html += "<div class='screen-title'>" + esc(t("search")) + "</div>";
      html += "<input class='search-query focusable' id='search-query' type='text' " +
        "data-focus-id='search-input' data-autofocus='1' data-action='search-input' autocomplete='off' " +
        "placeholder='" + esc(t("search_placeholder")) + "' value='" +
        esc(s.query) + "'>";
      html += keyboardHtml("search");
      html += "</div><div class='search-right'>";
      html += "<div class='muted' style='font-size:26px;margin-bottom:18px'>" +
        esc(t("search_hint")) + "</div>";
      html += "<div class='search-results' id='search-results'>" +
        searchResultsHtml(s) + "</div>";
      html += "</div></div></div></div>";
      return html;
    },
    onKey: function (s, ch) { s.query += ch; scheduleSearch(s); },
    onText: function (s, text) { s.query = text; scheduleSearch(s); },
    onKeyBack: function (s) {
      s.query = s.query.substring(0, Math.max(0, s.query.length - 1));
      scheduleSearch(s);
    },
    onKeyClear: function (s) { s.query = ""; scheduleSearch(s); }
  };
  return screen;
}
function searchResultsHtml(screen) {
  if (!screen.query) { return ""; }
  if (screen.results === null) {
    return "<div class='loading'>" + esc(t("loading")) + "</div>";
  }
  if (!screen.results.length) {
    return "<div class='empty'>" + esc(t("no_results")) + "</div>";
  }
  var html = "", i, item;
  for (i = 0; i < screen.results.length; i++) {
    item = screen.results[i];
    html += "<button type='button' class='search-result focusable' data-focus-id='search-result-" +
      i + "' data-action='open-item' data-item-id='" + esc(item.id) + "'>" +
      (item.posterUrl ? "<img src='" + esc(item.posterUrl) + "' alt=''>" : "") +
      "<div class='sr-text'><div class='sr-title'>" + esc(item.title) + "</div>" +
      "<div class='sr-sub'>" + esc(itemSub(item)) + "</div></div></button>";
  }
  return html;
}
function scheduleSearch(screen) {
  var queryEl = document.getElementById("search-query");
  if (queryEl && queryEl.value !== screen.query) {
    queryEl.value = screen.query;
  }
  if (screen.timer) { clearTimeout(screen.timer); }
  if (!screen.query) {
    screen.results = null;
    var box = document.getElementById("search-results");
    if (box) { box.innerHTML = ""; }
    return;
  }
  screen.timer = setTimeout(function () {
    var seq = ++screen.seq;
    api("GET", "/api/search?q=" + encodeURIComponent(screen.query), null,
      function (err, data) {
        if (seq !== screen.seq || currentScreen() !== screen) { return; }
        screen.results = err ? [] : normalizeList(data.items);
        var resultsBox = document.getElementById("search-results");
        if (resultsBox) { resultsBox.innerHTML = searchResultsHtml(screen); }
      });
  }, 350);
}

/* ---------- Detalhes ---------- */
function detailsScreen(itemId) {
  var screen = {
    name: "details", itemId: itemId, item: null, error: null,
    seasons: null, seasonId: null, episodes: null,
    audioIndex: null, subtitleIndex: null,
    render: function (s) {
      var html = railHtml("");
      if (s.error) {
        return html + "<div class='content'><div id='scroll-inner'>" +
          errorHtml(s) + "</div></div>";
      }
      if (!s.item) {
        return html + "<div class='content'><div id='scroll-inner'>" +
          "<div class='loading'>" + esc(t("loading")) + "</div></div></div>";
      }
      var item = s.item;
      if (item.backdropUrl) {
        html += "<div class='details-backdrop'><img src='" + esc(item.backdropUrl) +
          "' alt=''><div class='shade'></div></div>";
      }
      html += "<div class='content'><div id='scroll-inner'>";
      html += "<div class='details-body'><div class='details-poster'>" +
        (item.posterUrl ? "<img src='" + esc(item.posterUrl) + "' alt=''>" : "") +
        "</div><div class='details-main'>";
      html += "<div class='details-title'>" + esc(item.title) + "</div>";
      html += "<div class='details-meta'>" + esc(detailsMeta(item)) + "</div>";
      html += "<div>";
      if (item.type !== "Series") {
        if (item.resumeSeconds && item.resumeSeconds > 30) {
          html += "<button type='button' class='btn primary focusable' data-focus-id='details-play' " +
            "data-autofocus='1' data-action='play' data-start='resume'>&#9654; " +
            esc(t("resume")) + "</button>";
          html += "<button type='button' class='btn focusable' data-focus-id='details-restart' " +
            "data-action='play' data-start='0'>" + esc(t("restart")) + "</button>";
        } else {
          html += "<button type='button' class='btn primary focusable' data-focus-id='details-play' " +
            "data-autofocus='1' data-action='play' data-start='0'>&#9654; " +
            esc(t("play")) + "</button>";
        }
      }
      html += "<button type='button' class='btn focusable' data-focus-id='details-favorite' " +
        "data-action='toggle-favorite'>" + (item.isFavorite ? "&#9733; " : "&#9734; ") +
        esc(t(item.isFavorite ? "favorited" : "favorite")) + "</button>";
      html += "<button type='button' class='btn focusable' data-focus-id='details-watched' " +
        "data-action='toggle-watched'>" + (item.isWatched ? "&#10003; " : "") +
        esc(t(item.isWatched ? "mark_unwatched" : "mark_watched")) + "</button>";
      html += "</div>";
      if (item.type !== "Series") {
        html += "<div>";
        html += "<button type='button' class='btn small focusable' data-focus-id='details-audio' " +
          "data-action='pick-audio'>" + esc(t("audio")) + ": " +
          esc(trackLabel(item.audioTracks, s.audioIndex)) + "</button>";
        html += "<button type='button' class='btn small focusable' data-focus-id='details-subtitles' " +
          "data-action='pick-subtitles'>" + esc(t("subtitles")) + ": " +
          esc(s.subtitleIndex === -1 ? t("subtitles_off") :
            trackLabel(item.subtitleTracks, s.subtitleIndex)) + "</button>";
        html += "</div>";
      }
      var overview = item.overview || t("overview_missing");
      if (overview.length > 340) {
        overview = overview.substring(0, 337) + "...";
      }
      html += "<div class='details-overview'>" + esc(overview) + "</div>";
      html += "</div></div>";
      if (item.type === "Series") {
        html += "<div class='row-title'>" + esc(t("seasons")) + "</div>";
        if (s.seasons === null) {
          html += "<div class='loading'>" + esc(t("loading")) + "</div>";
        } else {
          html += "<div class='season-row'>";
          var i;
          for (i = 0; i < s.seasons.length; i++) {
            var season = s.seasons[i];
            html += "<button type='button' class='btn small focusable" +
              (season.id === s.seasonId ? " primary" : "") +
              "' data-focus-id='season-" + i + "'" +
              (i === 0 ? " data-autofocus='1'" : "") +
              " data-action='pick-season' data-season-id='" + esc(season.id) + "'>" +
              esc(season.name || t("season", { number: season.index })) + "</button>";
          }
          html += "</div>";
          if (s.episodes === null) {
            html += "<div class='loading'>" + esc(t("loading")) + "</div>";
          } else {
            var j, ep;
            for (j = 0; j < s.episodes.length; j++) {
              ep = s.episodes[j];
              html += "<button type='button' class='episode-row focusable' data-focus-id='episode-" +
                j + "' data-action='open-item' data-item-id='" + esc(ep.id) + "'>" +
                (ep.thumbUrl ? "<img src='" + esc(ep.thumbUrl) + "' alt=''>" : "") +
                "<div class='ep-text'><div class='ep-title'>" +
                esc(t("episode", { number: ep.episodeNumber || (j + 1) })) + " · " +
                esc(ep.title) + "</div><div class='ep-sub'>" +
                esc(episodeSub(ep)) + "</div></div></button>";
            }
          }
        }
      }
      if (item.cast && item.cast.length) {
        html += "<div class='details-cast'><div class='row-title'>" +
          esc(t("cast")) + "</div><div class='hrow'>";
        var k;
        for (k = 0; k < item.cast.length; k++) {
          html += "<div class='cast-card'>" +
            (item.cast[k].imageUrl ? "<img src='" + esc(item.cast[k].imageUrl) + "' alt=''>" :
              "<div class='cast-empty'></div>") +
            "<div class='cast-name'>" + esc(item.cast[k].name) + "</div>" +
            "<div class='cast-role'>" + esc(item.cast[k].role || "") + "</div></div>";
        }
        html += "</div></div>";
      }
      return html + "</div></div>";
    },
    onEnter: function (s) { loadDetails(s); }
  };
  return screen;
}
function detailsMeta(item) {
  var parts = [];
  if (item.seriesName && item.seriesName !== item.title) { parts.push(item.seriesName); }
  if (item.year) { parts.push(String(item.year)); }
  if (item.durationSeconds) {
    parts.push(t("minutes", { minutes: Math.round(item.durationSeconds / 60) }));
  }
  if (item.rating) { parts.push("★ " + Number(item.rating).toFixed(1)); }
  if (item.genres && item.genres.length) { parts.push(item.genres.join(", ")); }
  if (item.videoSummary) { parts.push(item.videoSummary); }
  return parts.join(" · ");
}
function episodeSub(ep) {
  var parts = [];
  if (ep.durationSeconds) {
    parts.push(t("minutes", { minutes: Math.round(ep.durationSeconds / 60) }));
  }
  if (ep.resumeSeconds && ep.durationSeconds) {
    var left = Math.max(1, Math.round((ep.durationSeconds - ep.resumeSeconds) / 60));
    parts.push(t("minutes_left", { minutes: left }));
  }
  if (ep.overview) { parts.push(ep.overview); }
  return parts.join(" · ");
}
function trackLabel(tracks, index) {
  if (!tracks || !tracks.length) { return "-"; }
  var i;
  for (i = 0; i < tracks.length; i++) {
    if (tracks[i].index === index) { return tracks[i].label; }
  }
  for (i = 0; i < tracks.length; i++) {
    if (tracks[i].isDefault) { return tracks[i].label; }
  }
  return tracks[0].label;
}
function isTextSubtitle(track) {
  var c = track.codec || "";
  return c === "subrip" || c === "srt" || c === "vtt" || c === "webvtt" ||
    c === "ass" || c === "ssa" || c === "mov_text" || c === "text";
}
function defaultSubtitleIndex(tracks) {
  /* Legenda de imagem, PGS e VobSub, forca transcode com queima no
     servidor. Por padrao so legenda de texto entra, que vai externa
     em VTT e mantem o direct play. Escolha manual continua livre. */
  if (!tracks || !tracks.length) { return -1; }
  var i, firstText = null;
  for (i = 0; i < tracks.length; i++) {
    if (!isTextSubtitle(tracks[i])) { continue; }
    if (firstText === null) { firstText = tracks[i].index; }
    if (tracks[i].language === "por" || tracks[i].language === "pt" ||
        tracks[i].language === "pob") { return tracks[i].index; }
    if (tracks[i].isDefault) { return tracks[i].index; }
  }
  return firstText === null ? -1 : firstText;
}
function defaultTrackIndex(tracks) {
  if (!tracks || !tracks.length) { return null; }
  var i;
  for (i = 0; i < tracks.length; i++) {
    if (tracks[i].isDefault) { return tracks[i].index; }
  }
  return tracks[0].index;
}
function loadDetails(screen) {
  api("GET", "/api/items/" + encodeURIComponent(screen.itemId), null,
    function (err, data) {
      if (err) { screen.error = t("error_generic"); }
      else {
        screen.error = null;
        screen.item = normalizeItem(data.item || data);
        data = screen.item;
        if (screen.audioIndex === null) {
          screen.audioIndex = defaultTrackIndex(data.audioTracks);
        }
        if (screen.subtitleIndex === null) {
          screen.subtitleIndex = defaultSubtitleIndex(data.subtitleTracks);
        }
        if (data.type === "Series" && screen.seasons === null) {
          loadSeasons(screen);
        }
      }
      if (currentScreen() === screen) {
        if (!err && !screen.focusedOnce) {
          screen.focusedOnce = true;
          state.focusId = null;
          render();
        } else { rerenderKeepingFocus(); }
      }
    });
}
function loadSeasons(screen) {
  api("GET", "/api/items/" + encodeURIComponent(screen.itemId) + "/seasons", null,
    function (err, data) {
      screen.seasons = err ? [] : (data.items || []).map(function (season) {
        return { id: season.id, name: season.name, index: season.index_number };
      });
      if (screen.seasons.length && !screen.seasonId) {
        screen.seasonId = screen.seasons[0].id;
        loadEpisodes(screen);
      }
      if (currentScreen() === screen) {
        if (state.focusId && state.focusId.indexOf("rail-") === 0) {
          state.focusId = null;
          render();
        } else { rerenderKeepingFocus(); }
      }
    });
}
function loadEpisodes(screen) {
  screen.episodes = null;
  api("GET", "/api/items/" + encodeURIComponent(screen.itemId) +
    "/episodes?season_id=" + encodeURIComponent(screen.seasonId), null,
    function (err, data) {
      screen.episodes = err ? [] : normalizeList(data.items);
      if (currentScreen() === screen) { rerenderKeepingFocus(); }
    });
}
function pickTrack(screen, kind) {
  var item = screen.item;
  var tracks = kind === "audio" ? item.audioTracks : item.subtitleTracks;
  var options = [], i;
  if (kind === "subtitles") {
    options.push({ id: -1, label: t("subtitles_off") });
  }
  for (i = 0; i < (tracks || []).length; i++) {
    options.push({ id: tracks[i].index, label: tracks[i].label });
  }
  optionsPanel(
    t(kind === "audio" ? "select_audio" : "select_subtitles"),
    options,
    kind === "audio" ? screen.audioIndex : screen.subtitleIndex,
    function (picked) {
      if (kind === "audio") { screen.audioIndex = picked.id; }
      else { screen.subtitleIndex = picked.id; }
      rerenderKeepingFocus();
    });
}

/* ---------- Player HTML5 ---------- */
function playerScreen(item, startSeconds, audioIndex, subtitleIndex) {
  var screen = {
    name: "player", item: item,
    startSeconds: startSeconds || 0,
    audioIndex: audioIndex, subtitleIndex: subtitleIndex,
    quality: state.quality,
    stream: null, error: null, paused: true,
    position: startSeconds || 0,
    duration: item.durationSeconds || 0,
    overlayVisible: true, hideTimer: null, reportTimer: null,
    render: function (s) {
      return "<div class='player-root'>" +
        "<video id='player-video' preload='auto'" +
        (item.backdropUrl ? " poster='" + esc(item.backdropUrl) + "'" : "") +
        "></video><div id='player-overlay'>" + s.renderOverlay(s) +
        "</div></div>";
    },
    renderOverlay: function (s) {
      var html = "";
      if (s.error) {
        html += "<div class='player-error'>" + esc(s.error) + "</div>";
      }
      if (s.overlayVisible) {
        var leftMin = s.duration > s.position ?
          Math.max(1, Math.round((s.duration - s.position) / 60)) : 0;
        var metaParts = [];
        if (item.year) { metaParts.push(String(item.year)); }
        if (leftMin) { metaParts.push(t("remaining", { minutes: leftMin })); }
        var qual = qualityBadge(item);
        if (qual) { metaParts.push(qual); }
        var subLabel = s.subtitleIndex === -1 ? "" :
          trackLabel(item.subtitleTracks, s.subtitleIndex);
        if (subLabel && subLabel !== "-") {
          metaParts.push(t("subtitle_label", {
            language: subLabel.split("·")[0].replace(/^\s+|\s+$/g, "").toLowerCase()
          }));
        }
        var endsAt = new Date(Date.now() +
          Math.max(0, s.duration - s.position) * 1000);
        var endsText = (endsAt.getHours() < 10 ? "0" : "") + endsAt.getHours() +
          ":" + (endsAt.getMinutes() < 10 ? "0" : "") + endsAt.getMinutes();
        html += "<div class='player-top'>" +
          "<button type='button' class='player-back focusable' data-focus-id='player-back' " +
          "data-action='player-back' aria-label='" + esc(t("back")) + "'>&#8249;</button>" +
          "<div class='player-title'>" + esc(item.title) + "</div>" +
          "<div class='player-sub'>" + esc(metaParts.join(" · ")) + "</div>" +
          "<div class='player-ends'>" +
          esc(t("ends_at", { time: endsText })) + "</div></div>";
        html += "<div class='player-center'>" +
          "<button type='button' class='player-round focusable' data-focus-id='player-back10' " +
          "data-action='seek' data-delta='-10'>-10</button>" +
          "<button type='button' class='player-round main focusable' data-focus-id='player-toggle' " +
          "data-autofocus='1' data-action='toggle-play' aria-label='" +
          esc(t(s.paused ? "play" : "pause")) + "'>" +
          (s.paused ? "<span class='play-tri'></span>" :
            "<span class='pause-bars'><span></span><span></span></span>") +
          "</button>" +
          "<button type='button' class='player-round focusable' data-focus-id='player-fwd10' " +
          "data-action='seek' data-delta='10'>+10</button></div>";
        var pct = s.duration > 0 ? Math.min(100, s.position / s.duration * 100) : 0;
        html += "<div class='player-bottom'><div class='seek-row'>" +
          "<div class='seek-time' id='seek-current'>" + fmtTime(s.position) + "</div>" +
          "<div class='seek-time right' id='seek-total'>" + fmtTime(s.duration) + "</div>" +
          "<div class='seek-track'><div class='seek-buffered' id='seek-buffered' " +
          "style='width:0%'></div><div class='seek-fill' id='seek-fill' style='width:" +
          pct + "%'></div><div class='seek-knob' id='seek-knob' style='left:" + pct +
          "%'></div></div></div>";
        html += "<div class='player-actions'>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-audio' " +
          "data-action='player-audio'>" + esc(t("audio")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-subtitles' " +
          "data-action='player-subtitles'>" + esc(t("subtitles")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-quality' " +
          "data-action='player-quality'>" + esc(t("quality")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-speed' " +
          "data-action='player-speed'>" + esc(t("speed")) + "</button>" +
          "</div></div>";
      }
      return html;
    },
    onEnter: function (s) { startPlayback(s, s.startSeconds); },
    onLeave: function (s) { stopPlayback(s); }
  };
  return screen;
}
function playerVideo() { return document.getElementById("player-video"); }
function detectCaps() {
  var video = document.createElement("video");
  function can(type) {
    try { return !!(video.canPlayType && video.canPlayType(type)); }
    catch (e) { return false; }
  }
  return {
    hevc: can('video/mp4; codecs="hvc1"') || can('video/mp4; codecs="hev1"'),
    vp9: can('video/webm; codecs="vp9"'),
    ac3: can('audio/mp4; codecs="ac-3"'),
    eac3: can('audio/mp4; codecs="ec-3"'),
    max_width: 3840,
    max_height: 2160
  };
}
function startPlayback(screen, startSeconds) {
  api("POST", "/api/playback-info", {
    item_id: screen.item.id,
    audio_index: screen.audioIndex,
    subtitle_index: screen.subtitleIndex,
    quality: screen.quality,
    start_ticks: Math.floor((startSeconds || 0) * 10000000),
    caps: detectCaps()
  }, function (err, data) {
    if (currentScreen() !== screen) { return; }
    var source = data && data.media_sources && data.media_sources.length ?
      data.media_sources[0] : null;
    if (err || !source) {
      screen.error = t("player_error");
      rerenderKeepingFocus();
      return;
    }
    var subtitleUrl = null, i;
    if (source.subtitles && screen.subtitleIndex !== null && screen.subtitleIndex >= 0) {
      for (i = 0; i < source.subtitles.length; i++) {
        if (source.subtitles[i].index === screen.subtitleIndex &&
            source.subtitles[i].is_external) {
          subtitleUrl = source.subtitles[i].url;
        }
      }
    }
    data = {
      url: source.stream_url,
      playSessionId: data.play_session_id,
      mediaSourceId: source.id,
      playMethod: source.play_method || "DirectPlay",
      directPlay: source.play_method === "DirectPlay",
      durationSeconds: source.run_time_ticks ? source.run_time_ticks / 10000000 : 0,
      startSeconds: startSeconds || 0,
      positionOffsetSeconds: 0,
      seekInPlayer: source.play_method !== "Transcode",
      subtitleUrl: subtitleUrl
    };
    screen.stream = data;
    screen.error = null;
    if (data.durationSeconds) { screen.duration = data.durationSeconds; }
    screen.position = data.startSeconds;
    rerenderKeepingFocus();
    var video = playerVideo();
    if (video && data.url) {
      video.src = data.url;
      if (data.subtitleUrl) {
        var track = document.createElement("track");
        track.kind = "subtitles";
        track.src = data.subtitleUrl;
        track.default = true;
        video.appendChild(track);
        if (video.textTracks && video.textTracks[0]) {
          video.textTracks[0].mode = "showing";
        }
      }
      try { video.playbackRate = screen.speed || 1; } catch (e3) { }
      var seekTo = screen.position;
      video.addEventListener("loadedmetadata", function () {
        if (video.duration && isFinite(video.duration)) {
          screen.duration = video.duration;
        }
        if (seekTo > 5 && data.seekInPlayer) {
          try { video.currentTime = seekTo; } catch (e) { }
        }
      });
      video.addEventListener("timeupdate", function () {
        screen.position = (data.positionOffsetSeconds || 0) + video.currentTime;
        updateSeekUi(screen);
      });
      video.addEventListener("play", function () {
        screen.paused = false;
        reportProgress(screen, "progress");
        scheduleOverlayHide(screen);
        rerenderKeepingFocus();
      });
      video.addEventListener("pause", function () {
        screen.paused = true;
        reportProgress(screen, "progress");
        showOverlay(screen);
        rerenderKeepingFocus();
      });
      video.addEventListener("ended", function () {
        reportProgress(screen, "stop");
        goBack();
      });
      video.addEventListener("error", function () {
        var mediaError = video.error || {};
        api("POST", "/api/log", {
          event: "video_error", item_id: screen.item.id,
          play_method: data.playMethod, code: mediaError.code || 0,
          message: mediaError.message || "",
          ready_state: video.readyState, network_state: video.networkState
        }, function () { });
        screen.error = t("player_error");
        showOverlay(screen);
        rerenderKeepingFocus();
      }, true);
      var playPromise = null;
      try { playPromise = video.play(); } catch (e2) { }
      if (playPromise && playPromise.catch) {
        playPromise.catch(function (playError) {
          api("POST", "/api/log", {
            event: "play_rejected", item_id: screen.item.id,
            play_method: data.playMethod, code: 0,
            message: playError && playError.message ? playError.message : "",
            ready_state: video.readyState, network_state: video.networkState
          }, function () { });
          screen.paused = true;
          showOverlay(screen);
          rerenderKeepingFocus();
        });
      }
    } else {
      screen.paused = true;
    }
    reportProgress(screen, "start");
    if (screen.reportTimer) { clearInterval(screen.reportTimer); }
    screen.reportTimer = setInterval(function () {
      reportProgress(screen, "progress");
    }, 10000);
    scheduleOverlayHide(screen);
  });
}
function stopPlayback(screen) {
  if (screen.reportTimer) { clearInterval(screen.reportTimer); screen.reportTimer = null; }
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); screen.hideTimer = null; }
  reportProgress(screen, "stop");
  var video = playerVideo();
  if (video) {
    try { video.pause(); video.removeAttribute("src"); video.load(); } catch (e) { }
  }
}
function reportProgress(screen, eventName) {
  if (!screen.stream && eventName !== "stop") { return; }
  var route = eventName === "start" ? "started" :
    eventName === "stop" ? "stopped" : "progress";
  api("POST", "/api/playback/" + route, {
    item_id: screen.item.id,
    media_source_id: screen.stream ? screen.stream.mediaSourceId : "",
    play_session_id: screen.stream ? screen.stream.playSessionId : "",
    position_ticks: Math.floor((screen.position || 0) * 10000000),
    paused: screen.paused,
    play_method: screen.stream ? screen.stream.playMethod : "DirectPlay"
  }, function () { });
}
function updateSeekUi(screen) {
  var pct = screen.duration > 0 ?
    Math.min(100, screen.position / screen.duration * 100) : 0;
  var fill = document.getElementById("seek-fill");
  var knob = document.getElementById("seek-knob");
  var current = document.getElementById("seek-current");
  var buffered = document.getElementById("seek-buffered");
  var video = playerVideo();
  if (buffered && video && video.buffered && video.buffered.length &&
      screen.duration > 0) {
    var bufferedEnd = video.buffered.end(video.buffered.length - 1);
    buffered.style.width =
      Math.min(100, bufferedEnd / screen.duration * 100) + "%";
  }
  if (fill) { fill.style.width = pct + "%"; }
  if (knob) { knob.style.left = pct + "%"; }
  if (current) { current.innerHTML = fmtTime(screen.position); }
}
function showOverlay(screen) {
  screen.overlayVisible = true;
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); screen.hideTimer = null; }
}
function scheduleOverlayHide(screen) {
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); }
  screen.hideTimer = setTimeout(function () {
    if (currentScreen() === screen && !screen.paused && !state.panel) {
      screen.overlayVisible = false;
      rerenderKeepingFocus();
    }
  }, 5000);
}
function playerSeek(screen, delta) {
  var video = playerVideo();
  var target = Math.max(0, (screen.position || 0) + delta);
  if (screen.duration) { target = Math.min(target, screen.duration - 1); }
  screen.position = target;
  if (video && screen.stream && screen.stream.seekInPlayer) {
    try { video.currentTime = target - (screen.stream.positionOffsetSeconds || 0); }
    catch (e) { }
    updateSeekUi(screen);
    reportProgress(screen, "progress");
  } else {
    startPlayback(screen, target);
  }
  showOverlay(screen);
  scheduleOverlayHide(screen);
}
function playerPick(screen, kind) {
  var item = screen.item;
  var options = [], i;
  if (kind === "speed") {
    var speeds = [0.5, 0.75, 1, 1.25, 1.5, 2];
    for (i = 0; i < speeds.length; i++) {
      options.push({ id: speeds[i], label: speeds[i] + "x" });
    }
    optionsPanel(t("speed"), options, screen.speed, function (picked) {
      screen.speed = picked.id;
      var video = playerVideo();
      if (video) {
        try { video.playbackRate = screen.speed; } catch (e) { }
      }
      showOverlay(screen);
      scheduleOverlayHide(screen);
      rerenderKeepingFocus();
    });
    return;
  }
  if (kind === "quality") {
    var qualities = qualityOptions();
    for (i = 0; i < qualities.length; i++) {
      options.push({ id: qualities[i].id, label: qualities[i].label });
    }
    optionsPanel(t("select_quality"), options, screen.quality, function (picked) {
      screen.quality = picked.id;
      startPlayback(screen, screen.position);
    });
    return;
  }
  var tracks = kind === "audio" ? item.audioTracks : item.subtitleTracks;
  if (kind === "subtitles") { options.push({ id: -1, label: t("subtitles_off") }); }
  for (i = 0; i < (tracks || []).length; i++) {
    options.push({ id: tracks[i].index, label: tracks[i].label });
  }
  optionsPanel(
    t(kind === "audio" ? "select_audio" : "select_subtitles"),
    options,
    kind === "audio" ? screen.audioIndex : screen.subtitleIndex,
    function (picked) {
      if (kind === "audio") { screen.audioIndex = picked.id; }
      else { screen.subtitleIndex = picked.id; }
      startPlayback(screen, screen.position);
    });
}

/* ---------- Ajustes ---------- */
function settingRow(id, labelKey, hintKey, value, autofocus) {
  return "<button type='button' class='setting-row focusable' data-focus-id='setting-" +
    id + "'" + (autofocus ? " data-autofocus='1'" : "") +
    " data-action='setting' data-setting='" + id + "'>" +
    "<span class='row-value'>" + esc(value) + "</span>" + esc(t(labelKey)) +
    "<span class='row-hint'>" + esc(t(hintKey)) + "</span></button>";
}
function settingsScreen() {
  var screen = {
    name: "settings", updateInfo: null, updateBusy: false,
    render: function (s) {
      var server = state.session && state.session.server ? state.session.server : null;
      var user = state.session && state.session.user ? state.session.user : null;
      var html = railHtml("settings") + "<div class='content'><div id='scroll-inner'>";
      html += "<div class='settings-wrap'>";
      html += "<div class='screen-title'>" + esc(t("settings")) + "</div>";
      html += settingRow("server", "settings_server", "server_hint",
        server ? server.name : t("not_connected"), true);
      html += settingRow("profile", "settings_profile", "profile_hint",
        user ? user.name : "-", false);
      html += settingRow("switch-user", "switch_user", "profile_hint", "", false);
      html += settingRow("language", "language", "language_hint",
        t("language_" + state.lang), false);
      html += settingRow("theme", "theme", "theme_hint",
        t("theme_" + state.theme), false);
      html += settingRow("quality", "default_quality", "quality_hint",
        qualityLabel(state.quality), false);
      html += settingRow("auto-connect", "auto_connect", "auto_connect_hint",
        t(state.autoConnect ? "on" : "off"), false);
      var updateValue = s.updateBusy ? t("loading") :
        (s.updateInfo && s.updateInfo.update_available ?
          t("update_available", { version: s.updateInfo.latest_version }) : "");
      html += settingRow("update", "check_update", "update_hint", updateValue, false);
      html += settingRow("sign-out", "sign_out", "sign_out_hint", "", false);
      html += "<div class='muted' style='font-size:24px;margin-top:18px'>" +
        esc(t("version", { version: state.version })) + "</div>";
      html += "</div></div></div>";
      return html;
    }
  };
  return screen;
}
function qualityOptions() {
  /* Escada completa: Original e direct play no topo, menores caem
     para transcode no servidor pelo teto de bitrate. Indices antigos
     0 a 5 mantidos para prefs ja guardadas. */
  return [
    { id: 0, label: t("quality_auto") },
    { id: 1, label: t("quality_original") + " · " + t("direct_play") },
    { id: 6, label: "2160p · 60 Mbps" },
    { id: 7, label: "1440p · 30 Mbps" },
    { id: 2, label: "1080p · 20 Mbps" },
    { id: 3, label: "720p · 8 Mbps" },
    { id: 8, label: "576p · 4.5 Mbps" },
    { id: 4, label: "480p · 3 Mbps" },
    { id: 5, label: "360p · 1.5 Mbps" },
    { id: 9, label: "240p · 0.7 Mbps" },
    { id: 10, label: "144p · 0.4 Mbps" }
  ];
}
function qualityLabel(index) {
  var opts = qualityOptions(), i;
  for (i = 0; i < opts.length; i++) {
    if (opts[i].id === index) { return opts[i].label; }
  }
  return opts[0].label;
}
function handleSetting(screen, id) {
  if (id === "switch-user" && state.profiles && state.profiles.length > 1) {
    var options = [], i;
    for (i = 0; i < state.profiles.length; i++) {
      options.push({ id: i, label: state.profiles[i].user_name +
        " · " + state.profiles[i].server_name });
    }
    optionsPanel(t("switch_user"), options, -1, function (picked) {
      api("POST", "/api/profiles/switch", { index: picked.id },
        function (err, data) {
          if (!err) {
            applyState(data);
            replaceStack(homeScreen());
          } else { toast(t("error_generic")); }
        });
    });
    return;
  }
  if (id === "server" || id === "switch-user") {
    var server = state.session && state.session.server ? state.session.server : null;
    var prefill = {};
    if (server && server.address) {
      prefill = parseServerUrl(server.address);
    }
    pushScreen(connectScreen(prefill));
    return;
  }
  if (id === "profile") { return; }
  if (id === "language") {
    optionsPanel(t("language"), [
      { id: "pt", label: t("language_pt") },
      { id: "en", label: t("language_en") },
      { id: "es", label: t("language_es") }
    ], state.lang, function (picked) {
      state.lang = picked.id;
      savePrefs();
      rerenderKeepingFocus();
    });
    return;
  }
  if (id === "theme") {
    optionsPanel(t("theme"), [
      { id: "dark", label: t("theme_dark") },
      { id: "light", label: t("theme_light") },
      { id: "oled", label: t("theme_oled") }
    ], state.theme, function (picked) {
      state.theme = picked.id;
      applyPrefs({ theme: state.theme });
      savePrefs();
      rerenderKeepingFocus();
    });
    return;
  }
  if (id === "quality") {
    optionsPanel(t("default_quality"), qualityOptions(), state.quality, function (picked) {
      state.quality = picked.id;
      savePrefs();
      rerenderKeepingFocus();
    });
    return;
  }
  if (id === "auto-connect") {
    state.autoConnect = !state.autoConnect;
    savePrefs();
    rerenderKeepingFocus();
    return;
  }
  if (id === "update") { checkUpdate(screen); return; }
  if (id === "sign-out") {
    api("POST", "/api/logout", {}, function () {
      state.session = null;
      toast(t("signed_out"));
      replaceStack(connectScreen(null));
    });
  }
}
function checkUpdate(screen) {
  if (screen.updateBusy) { return; }
  screen.updateBusy = true;
  rerenderKeepingFocus();
  api("GET", "/api/update", null, function (err, data) {
    screen.updateBusy = false;
    if (err || !data) {
      toast(t("update_failed"));
      rerenderKeepingFocus();
      return;
    }
    screen.updateInfo = data;
    rerenderKeepingFocus();
    if (!data.update_available) {
      toast(t("update_latest"));
      return;
    }
    openPanel({
      title: t("update_available", { version: data.latest_version }),
      autofocusId: "panel-close",
      bodyHtml: function () {
        var html = "<div style='font-size:28px;line-height:1.5;margin-bottom:28px'>" +
          esc(t("update_download_hint", { url: data.download_url || data.release_url || "" })) +
          "</div>";
        if (data.asset_name) {
          html += "<div class='muted' style='font-size:25px;line-height:1.45'>" +
            esc(data.asset_name) + "</div>";
        }
        return html;
      }
    });
  });
}

/* ---------- Acoes ---------- */
function sectionScreen(section) {
  if (section === "movies") { return libraryScreen("movie"); }
  if (section === "shows") { return libraryScreen("series"); }
  if (section === "search") { return searchScreen(); }
  if (section === "settings") { return settingsScreen(); }
  return homeScreen();
}
function handleAction(el) {
  var action = el.getAttribute("data-action");
  var screen = currentScreen();
  if (!action || !screen) { return; }
  if (action === "rail") {
    var section = el.getAttribute("data-section");
    if (section !== screen.name) { replaceStack(sectionScreen(section)); }
    return;
  }
  if (action === "retry") {
    screen.error = null;
    if (screen.onEnter) { screen.onEnter(screen); }
    rerenderKeepingFocus();
    return;
  }
  if (action === "open-item") {
    pushScreen(detailsScreen(el.getAttribute("data-item-id")));
    return;
  }
  if (action === "panel-close") { closePanel(); return; }
  if (action === "panel-option") {
    if (state.panel && state.panel.onOption) {
      state.panel.onOption(parseInt(el.getAttribute("data-option-index"), 10));
    }
    return;
  }
  if (action === "key") {
    var ch = el.getAttribute("data-char");
    if (state.panel && state.panel.onKey) { state.panel.onKey(ch); }
    else if (screen.onKey) { screen.onKey(screen, ch); }
    return;
  }
  if (action === "key-back") {
    if (state.panel && state.panel.onKeyBack) { state.panel.onKeyBack(); }
    else if (screen.onKeyBack) { screen.onKeyBack(screen); }
    return;
  }
  if (action === "key-clear") {
    if (state.panel && state.panel.onKeyClear) { state.panel.onKeyClear(); }
    else if (screen.onKeyClear) { screen.onKeyClear(screen); }
    return;
  }
  if (action === "kb-done") {
    if (state.panel && state.panel.onDone) { state.panel.onDone(); }
    return;
  }
  if (screen.name === "connect") {
    if (action === "pick-server") {
      var list = el.getAttribute("data-kind") === "remembered" ?
        screen.remembered : screen.discovered;
      var server = list[parseInt(el.getAttribute("data-index"), 10)];
      if (server) {
        screen.form.host = server.host || "";
        screen.form.port = String(server.port || 8096);
        if (server.username) { screen.form.username = server.username; }
        rerenderKeepingFocus();
        restoreFocus("field-username");
      }
      return;
    }
    if (action === "edit-field") {
      var field = el.getAttribute("data-field");
      var titles = { host: "host", port: "port", username: "username", password: "password" };
      keyboardPanel(t(titles[field]), screen.form[field], field === "password",
        function (value) {
          screen.form[field] = value;
          rerenderKeepingFocus();
          restoreFocus("field-" + field);
        });
      return;
    }
    if (action === "toggle-auto") {
      state.autoConnect = !state.autoConnect;
      savePrefs();
      rerenderKeepingFocus();
      return;
    }
    if (action === "do-connect") { doConnect(screen); return; }
    if (action === "quick-connect") { doQuickConnect(screen); return; }
  }
  if (screen.name === "details") {
    if (action === "play") {
      var start = el.getAttribute("data-start") === "resume" ?
        (screen.item.resumeSeconds || 0) : 0;
      pushScreen(playerScreen(screen.item, start,
        screen.audioIndex, screen.subtitleIndex));
      return;
    }
    if (action === "toggle-favorite") {
      var nextFav = !screen.item.isFavorite;
      api("POST", "/api/items/" + encodeURIComponent(screen.item.id) + "/favorite",
        { favorite: nextFav }, function (err) {
          if (!err) {
            screen.item.isFavorite = nextFav;
            toast(t(nextFav ? "favorite_added" : "favorite_removed"));
            rerenderKeepingFocus();
          } else { toast(t("error_generic")); }
        });
      return;
    }
    if (action === "toggle-watched") {
      var nextWatched = !screen.item.isWatched;
      api("POST", "/api/items/" + encodeURIComponent(screen.item.id) + "/played",
        { played: nextWatched }, function (err) {
          if (!err) {
            screen.item.isWatched = nextWatched;
            if (nextWatched) { screen.item.resumeSeconds = 0; screen.item.progress = 0; }
            toast(t(nextWatched ? "watched_marked" : "unwatched_marked"));
            rerenderKeepingFocus();
          } else { toast(t("error_generic")); }
        });
      return;
    }
    if (action === "pick-audio") { pickTrack(screen, "audio"); return; }
    if (action === "pick-subtitles") { pickTrack(screen, "subtitles"); return; }
    if (action === "pick-season") {
      screen.seasonId = el.getAttribute("data-season-id");
      loadEpisodes(screen);
      rerenderKeepingFocus();
      return;
    }
  }
  if (screen.name === "player") {
    if (action === "toggle-play") {
      var video = playerVideo();
      if (video && screen.stream && screen.stream.url) {
        if (video.paused) { video.play(); } else { video.pause(); }
      } else {
        screen.paused = !screen.paused;
        if (screen.paused) { showOverlay(screen); }
        else { scheduleOverlayHide(screen); }
        reportProgress(screen, "progress");
        rerenderKeepingFocus();
      }
      return;
    }
    if (action === "seek") {
      playerSeek(screen, parseInt(el.getAttribute("data-delta"), 10));
      return;
    }
    if (action === "player-back") { goBack(); return; }
    if (action === "player-speed") { playerPick(screen, "speed"); return; }
    if (action === "player-audio") { playerPick(screen, "audio"); return; }
    if (action === "player-subtitles") { playerPick(screen, "subtitles"); return; }
    if (action === "player-quality") { playerPick(screen, "quality"); return; }
  }
  if (screen.name === "settings" && action === "setting") {
    handleSetting(screen, el.getAttribute("data-setting"));
  }
}

/* ---------- Controle remoto e teclado ---------- */
function onKeyDown(event) {
  var code = event.keyCode || event.which;
  var screen = currentScreen();
  var dir = null;
  if (code === 37) { dir = "left"; }
  else if (code === 38) { dir = "up"; }
  else if (code === 39) { dir = "right"; }
  else if (code === 40) { dir = "down"; }
  if (dir) {
    event.preventDefault();
    if (screen && screen.name === "player" && !screen.overlayVisible && !state.panel) {
      showOverlay(screen);
      rerenderKeepingFocus();
      restoreFocus("player-toggle");
      scheduleOverlayHide(screen);
      return;
    }
    var focused = focusedEl();
    if (!state.panel && screen &&
        (screen.name === "movies" || screen.name === "shows") &&
        focused && focused.getAttribute("data-grid-index") !== null) {
      if (gridMove(screen, dir)) { return; }
    }
    moveFocus(dir);
    if (screen && screen.name === "player") { scheduleOverlayHide(screen); }
    return;
  }
  if (code === 13) {
    event.preventDefault();
    var active = document.activeElement;
    if (active && active.tagName === "INPUT" && !state.panel) {
      /* Enter do Remo confirma o campo e avanca, sem abrir painel. */
      if (screen && screen.name === "search") {
        var first = document.querySelector("[data-focus-id='search-result-0']");
        if (first) { setFocus(first); }
      } else {
        moveFocus("down");
      }
      return;
    }
    if (active && active.tagName === "INPUT" && state.panel &&
        state.panel.onDone) {
      state.panel.onDone();
      return;
    }
    if (screen && screen.name === "player" && !screen.overlayVisible && !state.panel) {
      showOverlay(screen);
      rerenderKeepingFocus();
      restoreFocus("player-toggle");
      scheduleOverlayHide(screen);
      return;
    }
    var el = focusedEl();
    if (el) { handleAction(el); }
    return;
  }
  if (code === 461 || code === 10009 || code === 27 ||
      (code === 8 && !(document.activeElement &&
        document.activeElement.tagName === "INPUT"))) {
    /* Voltar durante o filme fecha o player e volta para detalhes,
       nunca abre o menu Home do sistema. Relato dele na TV em
       2026-12-24: a tecla chegava ao sistema e abria o Home. */
    event.preventDefault();
    if (event.stopPropagation) { event.stopPropagation(); }
    goBack();
    return;
  }
  if (code === 8) {
    /* Apagar dentro de campo real e do IME do Remo, nao e voltar. */
    return;
  }
  if (screen && screen.name === "player") {
    if (code === 415 || code === 19 || code === 32) {
      event.preventDefault();
      showOverlay(screen);
      rerenderKeepingFocus();
      handleAction({ getAttribute: function () { return "toggle-play"; } });
    } else if (code === 412) {
      event.preventDefault();
      playerSeek(screen, -10);
    } else if (code === 417) {
      event.preventDefault();
      playerSeek(screen, 10);
    }
  }
}
document.addEventListener("keydown", onKeyDown, true);
document.addEventListener("keyup", function (event) {
  var code = event.keyCode || event.which;
  if (code === 461 || code === 10009) {
    event.preventDefault();
    if (event.stopPropagation) { event.stopPropagation(); }
  }
}, true);
/* Texto digitado no Remo, no teclado virtual da TV ou num teclado
   fisico chega como input no campo focado. Sincroniza com a tela. */
document.addEventListener("input", function (event) {
  var el = event.target;
  if (!el || el.tagName !== "INPUT") { return; }
  var screen = currentScreen();
  if (state.panel && state.panel.onText && el.id === "kb-display") {
    state.panel.onText(el.value);
    return;
  }
  if (screen && screen.name === "connect" && el.getAttribute("data-field")) {
    screen.form[el.getAttribute("data-field")] = el.value;
    return;
  }
  if (screen && screen.name === "search" && screen.onText) {
    screen.onText(screen, el.value);
  }
}, false);
/* Tecla imprimivel fora de campo tambem escreve na busca e no painel,
   para teclado fisico pareado com a TV. */
document.addEventListener("keypress", function (event) {
  var active = document.activeElement;
  if (active && active.tagName === "INPUT") { return; }
  var code = event.charCode || event.keyCode || event.which;
  if (!code || code < 32) { return; }
  var ch = String.fromCharCode(code);
  var screen = currentScreen();
  if (state.panel && state.panel.onKey) {
    event.preventDefault();
    state.panel.onKey(ch);
  } else if (screen && screen.name === "search" && screen.onKey) {
    event.preventDefault();
    screen.onKey(screen, ch);
  }
}, false);
document.addEventListener("click", function (event) {
  var el = event.target;
  while (el && el !== document) {
    if (el.className && String(el.className).indexOf("focusable") >= 0) {
      setFocus(el);
      handleAction(el);
      return;
    }
    el = el.parentNode;
  }
}, false);

/* ---------- Inicio ---------- */
function boot() {
  var savedLang = storageGet("rustfin.lang");
  var navLang = (navigator.language || "pt").substring(0, 2).toLowerCase();
  state.lang = savedLang || (navLang === "es" ? "es" : navLang === "en" ? "en" : "pt");
  state.theme = storageGet("rustfin.theme") || "dark";
  state.quality = parseInt(storageGet("rustfin.quality") || "0", 10) || 0;
  state.autoConnect = storageGet("rustfin.autoConnect") !== "0";
  var langParam = queryParam("lang");
  if (langParam && STRINGS[langParam]) { state.lang = langParam; }
  var themeParam = queryParam("theme");
  if (themeParam) { state.theme = themeParam; }
  applyPrefs({ lang: state.lang, theme: state.theme,
    quality: state.quality, auto_connect: state.autoConnect });

  var screenParam = MOCK ? queryParam("screen") : null;
  api("GET", "/api/state", null, function (err, data) {
    if (!err && data) {
      var savedLang = state.lang, savedTheme = state.theme;
      applyState(data);
      if (langParam) { state.lang = savedLang; }
      if (themeParam) {
        state.theme = savedTheme;
        document.body.className = state.theme === "dark" ? "" : "theme-" + state.theme;
      }
    }
    function finishBoot() {
    if (screenParam === "connect") { replaceStack(connectScreen(null)); return; }
    if (screenParam === "movies") { replaceStack(libraryScreen("movie")); return; }
    if (screenParam === "shows") { replaceStack(libraryScreen("series")); return; }
    if (screenParam === "search") {
      var search = searchScreen();
      search.query = queryParam("q") || "mar";
      replaceStack(search);
      scheduleSearch(search);
      return;
    }
    if (screenParam === "settings") { replaceStack(settingsScreen()); return; }
    if (screenParam === "details" || screenParam === "details-series") {
      replaceStack(detailsScreen(screenParam === "details-series" ?
        "mock-series-0" : "mock-movie-0"));
      return;
    }
    if (screenParam === "player") {
      var item = normalizeItem(mockItem(0, "movie"));
      item.audioTracks = [
        { index: 1, label: "Português · AAC 5.1", isDefault: true }
      ];
      item.subtitleTracks = [
        { index: 3, label: "Português", isDefault: true }
      ];
      replaceStack(playerScreen(item, 4462, 1, 3));
      return;
    }
    if (state.session) { replaceStack(homeScreen()); }
    else { replaceStack(connectScreen(null)); }
    }
    if (!screenParam && state.autoConnect &&
        ((data && data.profiles && data.profiles.length) || state.session)) {
      api("POST", "/api/connect/auto", {}, function (err2, auto) {
        if (!err2 && auto && auto.state) {
          var keepLang = state.lang, keepTheme = state.theme;
          applyState(auto.state);
          if (langParam) { state.lang = keepLang; }
          if (themeParam) { state.theme = keepTheme; }
        }
        finishBoot();
      });
    } else {
      finishBoot();
    }
  });
}
if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", boot, false);
} else {
  boot();
}
})();
