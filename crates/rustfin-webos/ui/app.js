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
  subtitle_label: "legenda em {language}",
  libraries: "Bibliotecas", music: "Música", photos: "Fotos",
  collections: "Coleções", playlists: "Playlists", photo: "Foto",
  browse_empty: "Nada por aqui ainda nesta biblioteca.",
  load_more: "Carregar mais",
  skip_intro: "Pular abertura", skip_credits: "Pular créditos",
  skip_recap: "Pular resumo", skip_preview: "Pular prévia",
  skip_commercial: "Pular comercial",
  seek_preview: "Posição do vídeo",
  subtitle_style: "Aparência da legenda",
  subtitle_size: "Tamanho da legenda", subtitle_color: "Cor da legenda",
  subtitle_delay: "Atraso da legenda",
  subtitle_color_white: "Branca", subtitle_color_yellow: "Amarela",
  subtitle_color_cyan: "Ciano", subtitle_color_green: "Verde",
  subtitle_style_hint: "Vale para legenda externa em texto. Legenda queimada no vídeo não muda.",
  subtitle_applied: "Legenda: {label}",
  subtitle_applying: "Aplicando legenda: {label}...",
  subtitle_burnin_wait: "Legenda queimada no servidor (Encode), pode demorar: {label}",
  subtitle_burnin_loading: "Queimando legenda no servidor, o filme já começa.",
  subtitle_burnin_progress: "{ahead}s codificados à frente de 2s, esperando há {seconds}s",
  subtitle_encode_hint: "Encode, queima no servidor e demora",
  subtitle_refresh_files: "Atualizar arquivos de legenda",
  subtitle_refreshing: "Buscando legendas no servidor...",
  subtitle_refresh_found_one: "1 legenda nova encontrada.",
  subtitle_refresh_found_many: "{count} legendas novas encontradas.",
  subtitle_refresh_none: "Nenhuma legenda nova. {count} faixas de legenda.",
  subtitle_refresh_forbidden: "Nenhuma legenda nova. O servidor pede conta administradora para atualizar arquivos.",
  subtitle_refresh_failed: "Não foi possível atualizar as legendas.",
  subtitle_failed: "Não foi possível carregar a legenda: {label}",
  delay_value: "{ms} ms",
  sessions: "Sessões", syncplay: "SyncPlay",
  sessions_syncplay: "Sessões e SyncPlay",
  sessions_syncplay_hint: "Quem está assistindo e grupos para assistir junto.",
  sessions_none: "Nenhuma sessão ativa agora.",
  sessions_unavailable: "O servidor não liberou a lista de sessões para este usuário.",
  now_playing: "Tocando agora",
  syncplay_hint: "Assistir junto, sincronia básica de poucos segundos.",
  syncplay_create: "Criar grupo", syncplay_join: "Entrar no grupo",
  syncplay_leave: "Sair do grupo", syncplay_none: "Nenhum grupo aberto agora.",
  syncplay_joined: "Você entrou no grupo {name}.",
  syncplay_left: "Você saiu do grupo.",
  syncplay_in_group: "No grupo {name}",
  participants: "{count} participantes",
  autoplay_next: "Próximo episódio automático",
  autoplay_next_hint: "Ao fim de um episódio, o seguinte começa sozinho.",
  sort_by: "Ordenar por", filter: "Filtrar", favorites: "Favoritos",
  sort_name: "Nome", sort_year: "Ano", sort_rating: "Nota",
  sort_added: "Adicionados", sort_duration: "Duração",
  filter_all: "Tudo", filter_unwatched: "Não assistidos",
  similar_titles: "Títulos parecidos", next_episode: "Próximo episódio",
  playback_diagnostic: "Diagnóstico de reprodução",
  diagnostic_method: "Método", diagnostic_container: "Formato",
  diagnostic_video: "Vídeo", diagnostic_audio: "Áudio",
  diagnostic_subtitle: "Legenda", diagnostic_position: "Posição",
  diagnostic_buffer: "Buffer à frente",
  export_settings: "Exportar ajustes",
  export_settings_hint: "Sem senhas, tokens nem endereços de servidor.",
  export_done: "Ajustes exportados.",
  chromecast: "Chromecast",
  chromecast_hint: "Não se aplica na TV: ela já é o aparelho que recebe a transmissão. Para assistir junto, use o SyncPlay."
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
  subtitle_label: "subtitles in {language}",
  libraries: "Libraries", music: "Music", photos: "Photos",
  collections: "Collections", playlists: "Playlists", photo: "Photo",
  browse_empty: "Nothing here yet in this library.",
  load_more: "Load more",
  skip_intro: "Skip intro", skip_credits: "Skip credits",
  skip_recap: "Skip recap", skip_preview: "Skip preview",
  skip_commercial: "Skip commercial",
  seek_preview: "Video position",
  subtitle_style: "Subtitle appearance",
  subtitle_size: "Subtitle size", subtitle_color: "Subtitle color",
  subtitle_delay: "Subtitle delay",
  subtitle_color_white: "White", subtitle_color_yellow: "Yellow",
  subtitle_color_cyan: "Cyan", subtitle_color_green: "Green",
  subtitle_style_hint: "Applies to external text subtitles. Burned in subtitles do not change.",
  subtitle_applied: "Subtitles: {label}",
  subtitle_applying: "Applying subtitles: {label}...",
  subtitle_burnin_wait: "Burned in by the server (Encode), this can take a while: {label}",
  subtitle_burnin_loading: "Burning subtitles on the server, the movie is starting.",
  subtitle_burnin_progress: "{ahead}s encoded ahead of 2s, waiting for {seconds}s",
  subtitle_encode_hint: "Encode, burned in by the server, takes a while",
  subtitle_refresh_files: "Refresh subtitle files",
  subtitle_refreshing: "Looking for subtitles on the server...",
  subtitle_refresh_found_one: "1 new subtitle found.",
  subtitle_refresh_found_many: "{count} new subtitles found.",
  subtitle_refresh_none: "No new subtitles. {count} subtitle tracks.",
  subtitle_refresh_forbidden: "No new subtitles. The server needs an administrator account to refresh files.",
  subtitle_refresh_failed: "Could not refresh subtitles.",
  subtitle_failed: "Could not load subtitles: {label}",
  delay_value: "{ms} ms",
  sessions: "Sessions", syncplay: "SyncPlay",
  sessions_syncplay: "Sessions and SyncPlay",
  sessions_syncplay_hint: "Who is watching and groups to watch together.",
  sessions_none: "No active session right now.",
  sessions_unavailable: "The server did not allow the session list for this user.",
  now_playing: "Now playing",
  syncplay_hint: "Watch together, basic sync within a few seconds.",
  syncplay_create: "Create group", syncplay_join: "Join group",
  syncplay_leave: "Leave group", syncplay_none: "No group open right now.",
  syncplay_joined: "You joined group {name}.",
  syncplay_left: "You left the group.",
  syncplay_in_group: "In group {name}",
  participants: "{count} participants",
  autoplay_next: "Autoplay next episode",
  autoplay_next_hint: "When an episode ends, the next one starts by itself.",
  sort_by: "Sort by", filter: "Filter", favorites: "Favorites",
  sort_name: "Name", sort_year: "Year", sort_rating: "Rating",
  sort_added: "Recently added", sort_duration: "Duration",
  filter_all: "All", filter_unwatched: "Unwatched",
  similar_titles: "Similar titles", next_episode: "Next episode",
  playback_diagnostic: "Playback diagnostic",
  diagnostic_method: "Method", diagnostic_container: "Container",
  diagnostic_video: "Video", diagnostic_audio: "Audio",
  diagnostic_subtitle: "Subtitle", diagnostic_position: "Position",
  diagnostic_buffer: "Buffer ahead",
  export_settings: "Export settings",
  export_settings_hint: "No passwords, tokens or server addresses.",
  export_done: "Settings exported.",
  chromecast: "Chromecast",
  chromecast_hint: "Not applicable on the TV: it is already the device that receives the cast. To watch together, use SyncPlay."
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
  subtitle_label: "subtítulos en {language}",
  libraries: "Bibliotecas", music: "Música", photos: "Fotos",
  collections: "Colecciones", playlists: "Listas", photo: "Foto",
  browse_empty: "Nada por aquí todavía en esta biblioteca.",
  load_more: "Cargar más",
  skip_intro: "Saltar apertura", skip_credits: "Saltar créditos",
  skip_recap: "Saltar resumen", skip_preview: "Saltar avance",
  skip_commercial: "Saltar comercial",
  seek_preview: "Posición del video",
  subtitle_style: "Apariencia de los subtítulos",
  subtitle_size: "Tamaño de los subtítulos", subtitle_color: "Color de los subtítulos",
  subtitle_delay: "Retraso de los subtítulos",
  subtitle_color_white: "Blanco", subtitle_color_yellow: "Amarillo",
  subtitle_color_cyan: "Cian", subtitle_color_green: "Verde",
  subtitle_style_hint: "Vale para subtítulos externos en texto. Los subtítulos quemados en el video no cambian.",
  subtitle_applied: "Subtítulos: {label}",
  subtitle_applying: "Aplicando subtítulos: {label}...",
  subtitle_burnin_wait: "Quemados en el servidor (Encode), puede demorar: {label}",
  subtitle_burnin_loading: "Quemando subtítulos en el servidor, la película ya empieza.",
  subtitle_burnin_progress: "{ahead}s codificados por delante de 2s, esperando hace {seconds}s",
  subtitle_encode_hint: "Encode, se quema en el servidor y demora",
  subtitle_refresh_files: "Actualizar archivos de subtítulos",
  subtitle_refreshing: "Buscando subtítulos en el servidor...",
  subtitle_refresh_found_one: "1 subtítulo nuevo encontrado.",
  subtitle_refresh_found_many: "{count} subtítulos nuevos encontrados.",
  subtitle_refresh_none: "Ningún subtítulo nuevo. {count} pistas de subtítulos.",
  subtitle_refresh_forbidden: "Ningún subtítulo nuevo. El servidor pide una cuenta administradora para actualizar archivos.",
  subtitle_refresh_failed: "No se pudieron actualizar los subtítulos.",
  subtitle_failed: "No se pudieron cargar los subtítulos: {label}",
  delay_value: "{ms} ms",
  sessions: "Sesiones", syncplay: "SyncPlay",
  sessions_syncplay: "Sesiones y SyncPlay",
  sessions_syncplay_hint: "Quién está viendo y grupos para ver juntos.",
  sessions_none: "Ninguna sesión activa ahora.",
  sessions_unavailable: "El servidor no permitió la lista de sesiones para este usuario.",
  now_playing: "Reproduciendo ahora",
  syncplay_hint: "Ver juntos, sincronía básica de pocos segundos.",
  syncplay_create: "Crear grupo", syncplay_join: "Unirse al grupo",
  syncplay_leave: "Salir del grupo", syncplay_none: "Ningún grupo abierto ahora.",
  syncplay_joined: "Te uniste al grupo {name}.",
  syncplay_left: "Saliste del grupo.",
  syncplay_in_group: "En el grupo {name}",
  participants: "{count} participantes",
  autoplay_next: "Siguiente episodio automático",
  autoplay_next_hint: "Al terminar un episodio, el siguiente empieza solo.",
  sort_by: "Ordenar por", filter: "Filtrar", favorites: "Favoritos",
  sort_name: "Nombre", sort_year: "Año", sort_rating: "Nota",
  sort_added: "Añadidos", sort_duration: "Duración",
  filter_all: "Todo", filter_unwatched: "No vistos",
  similar_titles: "Títulos parecidos", next_episode: "Siguiente episodio",
  playback_diagnostic: "Diagnóstico de reproducción",
  diagnostic_method: "Método", diagnostic_container: "Formato",
  diagnostic_video: "Vídeo", diagnostic_audio: "Audio",
  diagnostic_subtitle: "Subtítulo", diagnostic_position: "Posición",
  diagnostic_buffer: "Búfer por delante",
  export_settings: "Exportar ajustes",
  export_settings_hint: "Sin contraseñas, tokens ni direcciones de servidor.",
  export_done: "Ajustes exportados.",
  chromecast: "Chromecast",
  chromecast_hint: "No se aplica en la TV: ella ya es el aparato que recibe la transmisión. Para ver juntos, usa SyncPlay."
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
  autoplayNext: true,
  librarySort: 0,
  libraryFilter: 0,
  session: null,
  subtitlePrefs: { size_percent: 100, color: "white", delay_ms: 0 },
  syncPlay: null,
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
    is_favorite: i % 6 === 0, played: i % 5 === 4,
    unplayed_item_count: isShow ? 12 : 0,
    date_created: "2026-" + (i % 12 + 1 < 10 ? "0" : "") + (i % 12 + 1) +
      "-15T00:00:00.0000000Z",
    series_id: isShow ? "mock-series-0" : null,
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
      quality: state.quality, speed: 1, audio_lang: "", subtitle_lang: "",
      autoplay_next: state.autoplayNext, library_sort: state.librarySort,
      library_filter: state.libraryFilter },
    subtitle_prefs: state.subtitlePrefs,
    capabilities: { chromecast: { available: false, reason_code: "tv_is_receiver" } },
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
        { id: "lib-shows", name: "Séries", type: "CollectionFolder", collection_type: "tvshows" },
        { id: "lib-music", name: "Música", type: "CollectionFolder", collection_type: "music" },
        { id: "lib-photos", name: "Fotos", type: "CollectionFolder", collection_type: "photos" },
        { id: "lib-boxsets", name: "Coleções", type: "CollectionFolder", collection_type: "boxsets" },
        { id: "lib-playlists", name: "Playlists", type: "CollectionFolder", collection_type: "playlists" }
      ], total: 6 });
    }
    if (clean === "/api/browse") {
      var kinds = { music: "MusicAlbum", photos: "PhotoAlbum",
        collections: "BoxSet", playlists: "Playlist" };
      var btype = params.parent_id ? (params.kind === "music" ? "Audio" :
        params.kind === "photos" ? "Photo" : "Movie") : kinds[params.kind];
      var browsed = mockList("movie", 8, 0);
      for (i = 0; i < browsed.length; i++) {
        browsed[i].type = btype || "Movie";
        browsed[i].id = "mock-" + (btype || "movie").toLowerCase() + "-" + i;
        browsed[i].album = "Disco de exemplo";
        browsed[i].artists = ["Artista de exemplo"];
        browsed[i].child_count = 12;
      }
      return cb(null, { items: browsed, total: browsed.length, start: 0,
        kind: params.kind });
    }
    if (clean.indexOf("/segments") > 0) {
      return cb(null, { available: true, segments: [
        { type: "intro", start_seconds: 4460, end_seconds: 4520,
          start_ticks: 44600000000, end_ticks: 45200000000 },
        { type: "outro", start_seconds: 6600, end_seconds: 6730,
          start_ticks: 66000000000, end_ticks: 67300000000 }
      ] });
    }
    if (clean.indexOf("/trickplay") > 0) {
      return cb(null, { available: true, width: 320, height: 180,
        tile_width: 10, tile_height: 10, thumbnail_count: 673,
        interval_ms: 10000,
        tile_url_template: mockArt("preview", "#241243", "#8b5cc7", true) });
    }
    if (clean === "/api/sessions") {
      return cb(null, { available: true, sessions: [
        { id: "s1", user_name: "Convidado", client: "RustFin",
          device_name: "TV", is_active: true,
          now_playing: { id: "m1", name: "Maré Alta", type: "Movie" },
          is_paused: false, position_ticks: 44620000000 }
      ] });
    }
    if (clean === "/api/syncplay/groups") {
      return cb(null, { available: true, mode: "basic_polling", groups: [
        { group_id: "g1", group_name: "Sala", state: "Playing",
          participants: ["Convidado"], playing_item_id: "mock-movie-0",
          position_ticks: 44620000000 }
      ] });
    }
    if (clean === "/api/syncplay/new") {
      return cb(null, { ok: true, group: { group_id: "g2",
        group_name: body.group_name || "RustFin", state: "Idle",
        participants: ["Convidado"], playing_item_id: null,
        position_ticks: 0 } });
    }
    if (clean === "/api/subtitle-prefs") {
      if (method === "POST") { state.subtitlePrefs = body; }
      return cb(null, { subtitle_prefs: state.subtitlePrefs });
    }
    if (clean === "/api/capabilities") {
      return cb(null, { chromecast: { available: false,
        reason_code: "tv_is_receiver" } });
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
    if (clean === "/api/prefs/export") {
      return cb(null, { app: "RustFin", export_version: 1,
        auto_connect: state.autoConnect, autoplay_next: state.autoplayNext,
        lang: state.lang, theme: 0, quality: state.quality,
        audio_lang: "", subtitle_lang: "",
        library_sort: state.librarySort, library_filter: state.libraryFilter });
    }
    if (clean.indexOf("/similar") > 0) {
      var similar = mockList("movie", 6, 3);
      return cb(null, { items: similar, total: similar.length });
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
        eps[i].series_id = "mock-series-0";
        eps[i].parent_index_number = 1;
        eps[i].index_number = i + 1;
      }
      return cb(null, { items: eps, total: eps.length });
    }
    if (clean.indexOf("/api/items/") === 0 && method === "GET") {
      var isSeries = clean.indexOf("series") > 0;
      var item = mockItem(0, isSeries ? "series" : "movie");
      if (clean.indexOf("audio") > 0) { item.type = "Audio"; }
      if (clean.indexOf("photo") > 0) { item.type = "Photo"; }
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
          { index: 3, type: "Subtitle", codec: "srt", language: "por", title: "Português", is_default: true, delivery_method: "External" },
          { index: 4, type: "Subtitle", codec: "srt", language: "eng", title: "English", is_default: false, delivery_method: "External" },
          { index: 5, type: "Subtitle", codec: "pgssub", language: "por", title: "Português · PGSSUB", is_default: false, delivery_method: "Embed" }
        ] }];
      return cb(null, { item: item });
    }
    if (clean.indexOf("/subtitles/refresh") > 0) {
      return cb(null, { ok: true, refresh: "queued", subtitles: [
        { index: 3, codec: "srt", language: "por", title: "Português",
          is_external: true, is_default: true, delivery_method: "External",
          url: "data:text/vtt;charset=utf-8,WEBVTT" },
        { index: 4, codec: "srt", language: "eng", title: "English",
          is_external: true, is_default: false, delivery_method: "External",
          url: "data:text/vtt;charset=utf-8,WEBVTT" },
        { index: 5, codec: "pgssub", language: "por",
          title: "Português · PGSSUB", is_external: false,
          is_default: false, delivery_method: "Embed", url: "" },
        { index: 8, codec: "srt", language: "spa", title: "Español",
          is_external: true, is_default: false, delivery_method: "External",
          url: "data:text/vtt;charset=utf-8,WEBVTT" }
      ] });
    }
    if (clean === "/api/playback-info") {
      return cb(null, { item_id: body.item_id, play_session_id: "mock-session",
        media_sources: [{ id: "src1", container: "mkv", run_time_ticks: 6730 * 10000000,
          supports_direct_play: true, supports_direct_stream: true,
          supports_transcoding: true, play_method: "DirectPlay",
          stream_url: "mock-filme.mkv",
          default_audio_stream_index: 1, default_subtitle_stream_index: 3,
          video_summary: "1080p · HEVC", streams: [],
          subtitles: [
            { index: 3, codec: "srt", language: "por", title: "Português",
              is_external: true, delivery_method: "External",
              url: "data:text/vtt;charset=utf-8,WEBVTT" },
            { index: 4, codec: "srt", language: "eng", title: "English",
              is_external: true, delivery_method: "External",
              url: "data:text/vtt;charset=utf-8,WEBVTT" },
            { index: 5, codec: "pgssub", language: "por",
              title: "Português · PGSSUB", is_external: false,
              delivery_method: "Embed", url: "" }
          ] }] });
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
          codec: (stream.codec || "").toLowerCase(),
          isExternal: !!stream.is_external,
          deliveryMethod: stream.delivery_method || null });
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
    seriesId: raw.series_id || null, seasonId: raw.season_id || null,
    dateCreated: raw.date_created || "",
    container: source ? source.container || "" : "",
    album: raw.album, artists: raw.artists || [],
    childCount: raw.child_count,
    cast: cast, audioTracks: audio, subtitleTracks: subtitles,
    videoSummary: source ? source.video_summary : "",
    mediaSourceId: source ? source.id : null
  };
}
/* Progresso do cartão: fração de 0 a 1, com reserva pela posição
   sobre a duração quando o servidor não manda a fração. */
function progressFraction(item) {
  var value = item ? item.progress : 0;
  if ((!value || value <= 0) && item && item.durationSeconds > 0 &&
      item.resumeSeconds > 0) {
    value = item.resumeSeconds / item.durationSeconds;
  }
  if (!value || value < 0) { return 0; }
  return Math.min(1, value);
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
  if (typeof prefs.autoplay_next === "boolean") { state.autoplayNext = prefs.autoplay_next; }
  if (typeof prefs.library_sort === "number") {
    state.librarySort = prefs.library_sort >= 0 && prefs.library_sort <= 4 ?
      prefs.library_sort : 0;
  }
  if (typeof prefs.library_filter === "number") {
    state.libraryFilter = prefs.library_filter >= 0 && prefs.library_filter <= 4 ?
      prefs.library_filter : 0;
  }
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
    auto_connect: state.autoConnect,
    autoplay_next: state.autoplayNext,
    library_sort: state.librarySort,
    library_filter: state.libraryFilter
  }, function () { });
}
var SUBTITLE_COLORS = { white: "#ffffff", yellow: "#ffe14d",
  cyan: "#4dd8ff", green: "#7dff8a" };
function applySubtitleStyle() {
  var prefs = state.subtitlePrefs || {};
  var size = Math.round(34 * (prefs.size_percent || 100) / 100);
  var color = SUBTITLE_COLORS[prefs.color] || "#ffffff";
  var el = document.getElementById("subtitle-style");
  if (!el) {
    el = document.createElement("style");
    el.id = "subtitle-style";
    document.getElementsByTagName("head")[0].appendChild(el);
  }
  el.innerHTML = ".player-root video::cue { font-size: " + size +
    "px; color: " + color + "; }";
}
function saveSubtitlePrefs() {
  storageSet("rustfin.subtitlePrefs", JSON.stringify(state.subtitlePrefs));
  applySubtitleStyle();
  api("POST", "/api/subtitle-prefs", state.subtitlePrefs, function () { });
}
function applyState(data) {
  if (!data) { return; }
  if (data.version) { state.version = data.version; }
  if (data.prefs) { applyPrefs(data.prefs); }
  if (data.subtitle_prefs) {
    state.subtitlePrefs = data.subtitle_prefs;
    applySubtitleStyle();
  }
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
/* Grafo de foco explícito do player, sem navegação espacial: o
   centro desce para a barra, a barra sobe para o centro e desce
   para as ações, as ações sobem para a barra. Era a penalidade
   horizontal da navegação espacial que fazia descer de voltar ou
   avançar 10 pular a barra e cair nas ações. */
var PLAYER_CENTER = ["player-back10", "player-toggle", "player-fwd10"];
var PLAYER_ACTIONS = ["player-audio", "player-subtitles",
  "player-quality", "player-speed", "player-subtitle-style",
  "player-syncplay", "player-diagnostic"];
function playerFocusTarget(focusId, dir) {
  var center = PLAYER_CENTER.indexOf(focusId);
  var action = PLAYER_ACTIONS.indexOf(focusId);
  if (focusId === "player-back") {
    if (dir === "down") { return "player-back10"; }
    if (dir === "right") { return "player-toggle"; }
    return focusId;
  }
  if (center >= 0) {
    if (dir === "down") { return "player-seek"; }
    if (dir === "up") { return "player-back"; }
    if (dir === "left") {
      return PLAYER_CENTER[Math.max(0, center - 1)];
    }
    return PLAYER_CENTER[Math.min(PLAYER_CENTER.length - 1, center + 1)];
  }
  if (focusId === "player-seek") {
    if (dir === "up") { return "player-toggle"; }
    if (dir === "down") { return PLAYER_ACTIONS[0]; }
    return focusId;
  }
  if (action >= 0) {
    if (dir === "up") { return "player-seek"; }
    if (dir === "left") {
      return PLAYER_ACTIONS[Math.max(0, action - 1)];
    }
    if (dir === "right") {
      return PLAYER_ACTIONS[Math.min(PLAYER_ACTIONS.length - 1, action + 1)];
    }
    return focusId;
  }
  if (focusId === "burnin-close") {
    if (dir === "down") { return "player-toggle"; }
    return focusId;
  }
  if (focusId === "player-skip-segment") {
    if (dir === "down") { return "player-seek"; }
    if (dir === "left") { return "player-toggle"; }
    return focusId;
  }
  return null;
}
/* Passo de busca: 1% da duração com piso de 10s, acelerando com a
   repetição segurada da seta, com teto de 300s. */
function seekStepSeconds(duration, repeats) {
  var base = Math.max(10, (duration || 0) / 100);
  var factor = repeats >= 20 ? 8 : repeats >= 10 ? 4 :
    repeats >= 5 ? 2 : 1;
  return Math.min(300, base * factor);
}
function moveFocus(dir) {
  var screen = currentScreen();
  if (!state.panel && screen && screen.name === "player" &&
      screen.overlayVisible) {
    var target = playerFocusTarget(state.focusId, dir);
    if (target) {
      if (state.focusId === "player-seek" && target !== "player-seek") {
        screen.seekPreview = null;
        screen.seekRepeats = 0;
      }
      rerenderKeepingFocus();
      restoreFocus(target);
      scheduleOverlayHide(screen);
      return;
    }
  }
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
/* Tecla voltar do controle, em pilha. No player: painel aberto fecha
   so o painel, overlay visivel esconde so o overlay e o filme segue
   como estava, pausado inclusive. So com o overlay ja escondido a
   tecla sai do player. O botao de voltar na tela e o fim do filme
   chamam goBack direto, porque ali sair e o pedido explicito. */
function backKey() {
  if (state.panel) { closePanel(); return; }
  var screen = currentScreen();
  if (screen && screen.name === "player" &&
      screen.seekPreview !== null && screen.seekPreview !== undefined) {
    /* Voltar cancela a prévia de busca sem sair nem esconder. */
    screen.seekPreview = null;
    screen.seekRepeats = 0;
    showOverlay(screen);
    rerenderKeepingFocus();
    restoreFocus("player-seek");
    scheduleOverlayHide(screen);
    return;
  }
  if (screen && screen.name === "player" && screen.burnInLoading) {
    /* Aviso de queima nunca prende o usuário: voltar sai do
       player na hora, sem esconder overlay antes. */
    clearBurnInWait(screen);
    goBack();
    return;
  }
  if (screen && screen.name === "player" && screen.overlayVisible) {
    hideOverlay(screen);
    return;
  }
  goBack();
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
  { id: "shows", key: "shows" }, { id: "libraries", key: "libraries" },
  { id: "search", key: "search" }, { id: "settings", key: "settings" }
];
var RAIL_ICONS = {
  home: "<path d='M5 20 L20 6 L35 20 M10 17 V34 H30 V17' fill='none' stroke='currentColor' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/>",
  movies: "<rect x='4' y='8' width='32' height='24' rx='4' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M13 8 V32 M27 8 V32' stroke='currentColor' stroke-width='3'/>",
  shows: "<rect x='4' y='12' width='32' height='22' rx='4' fill='none' stroke='currentColor' stroke-width='3.4'/><path d='M12 3 L20 12 L28 3' fill='none' stroke='currentColor' stroke-width='3' stroke-linecap='round'/>",
  libraries: "<rect x='6' y='6' width='12' height='28' rx='3' fill='none' stroke='currentColor' stroke-width='3.4'/><rect x='22' y='6' width='12' height='28' rx='3' fill='none' stroke='currentColor' stroke-width='3.4'/>",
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
  if (item.type === "Audio") {
    var audioParts = [];
    if (item.artists && item.artists.length) { audioParts.push(item.artists.join(", ")); }
    if (item.album) { audioParts.push(item.album); }
    if (item.durationSeconds) {
      audioParts.push(fmtTime(item.durationSeconds));
    }
    return audioParts.join(" · ");
  }
  if (item.childCount) {
    return t("items_count", { count: item.childCount });
  }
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
    " data-action='open-item' data-item-id='" + esc(item.id) +
    "' data-item-type='" + esc(item.type || "") + "'>";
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
  var fraction = progressFraction(item);
  if (fraction > 0) {
    html += "<div class='progress'><div class='progress-fill' style='width:" +
      Math.round(fraction * 100) + "%'></div></div>";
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
/* Ordem e filtro da biblioteca: mesmos números das prefs e mesma
   regra de library_view do núcleo. 0 nome, 1 ano, 2 nota,
   3 adicionados, 4 duração. Filtro: 0 tudo, 1 filmes, 2 séries,
   3 não assistidos, 4 favoritos. */
var LIBRARY_SORT_KEYS = ["sort_name", "sort_year", "sort_rating",
  "sort_added", "sort_duration"];
var LIBRARY_FILTER_KEYS = ["filter_all", "movies", "shows",
  "filter_unwatched", "favorites"];
function libraryViewItems(items, sort, filter) {
  var view = [], i;
  for (i = 0; i < (items || []).length; i++) {
    var item = items[i];
    var accepted = filter === 1 ? item.type === "Movie" :
      filter === 2 ? item.type === "Series" :
      filter === 3 ? !item.isWatched :
      filter === 4 ? !!item.isFavorite : true;
    if (accepted) { view.push(i); }
  }
  function nameKey(index) {
    return String(items[index].title || "").toLowerCase();
  }
  view.sort(function (a, b) {
    var x = items[a], y = items[b], primary = 0;
    if (sort === 1) { primary = (y.year || 0) - (x.year || 0); }
    else if (sort === 2) { primary = (y.rating || 0) - (x.rating || 0); }
    else if (sort === 3) {
      primary = String(y.dateCreated || "") < String(x.dateCreated || "") ? -1 :
        String(y.dateCreated || "") > String(x.dateCreated || "") ? 1 : 0;
    }
    else if (sort === 4) {
      primary = (y.durationSeconds || 0) - (x.durationSeconds || 0);
    }
    if (primary !== 0) { return primary; }
    return nameKey(a) < nameKey(b) ? -1 : nameKey(a) > nameKey(b) ? 1 : 0;
  });
  var out = [];
  for (i = 0; i < view.length; i++) { out.push(items[view[i]]); }
  return out;
}
function applyLibraryView(screen) {
  screen.items = libraryViewItems(screen.allItems || [],
    state.librarySort, state.libraryFilter);
  if (screen.focusIndex >= screen.items.length) {
    screen.focusIndex = Math.max(0, screen.items.length - 1);
  }
}
function libraryToolbarHtml(screen) {
  var empty = screen.total !== null && !screen.items.length;
  return "<div class='library-toolbar'>" +
    "<button type='button' class='btn small focusable' " +
    "data-focus-id='library-sort'" + (empty ? " data-autofocus='1'" : "") +
    " data-action='library-sort'>" + esc(t("sort_by")) + ": " +
    esc(t(LIBRARY_SORT_KEYS[state.librarySort])) + "</button>" +
    "<button type='button' class='btn small focusable' " +
    "data-focus-id='library-filter' data-action='library-filter'>" +
    esc(t("filter")) + ": " +
    esc(t(LIBRARY_FILTER_KEYS[state.libraryFilter])) + "</button></div>";
}
function libraryScreen(kind) {
  var screen = {
    name: kind === "series" ? "shows" : "movies",
    kind: kind, items: [], allItems: [], total: null, loading: false,
    error: null, focusIndex: 0,
    render: function (s) {
      var html = railHtml(s.name) + "<div class='content'><div id='scroll-inner'>";
      html += "<div class='screen-title'>" + esc(t(s.kind === "series" ? "shows" : "movies")) +
        (s.total !== null ? " <span class='muted' style='font-size:28px'>" +
          esc(t("items_count", { count: s.items.length })) + "</span>" : "") + "</div>";
      html += libraryToolbarHtml(s);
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
        "' data-item-type='" + esc(item.type || "") +
        "' data-grid-index='" + index + "'>" +
        "<div class='art' style='width:" + GRID_CARD_W + "px;height:336px'>" +
        (item.posterUrl ? "<img src='" + esc(item.posterUrl) + "' alt=''>" :
          "<div class='fallback-title'>" + esc(item.title) + "</div>") +
        (progressFraction(item) > 0 ?
          "<div class='progress'><div class='progress-fill' style='width:" +
          Math.round(progressFraction(item) * 100) + "%'></div></div>" : "") +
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
  /* Biblioteca inteira numa resposta: ordenar e filtrar no cliente
     só é verdade com a lista completa, página parcial ordenaria
     só o pedaço carregado. Capas seguem virtualizadas na grade. */
  api("GET", "/api/library?parent_id=" + encodeURIComponent(screen.parentId) +
    "&start=0&limit=2000",
    null, function (err, data) {
      screen.loading = false;
      if (err) {
        screen.error = t("error_generic");
      } else {
        screen.error = null;
        screen.total = data.total;
        screen.allItems = normalizeList(data.items);
        screen.focusIndex = 0;
        applyLibraryView(screen);
      }
      if (currentScreen() === screen) {
        if (!err && state.focusId !== "library-sort" &&
            state.focusId !== "library-filter") {
          state.focusId = null;
          render();
        } else { rerenderKeepingFocus(); }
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
      i + "' data-action='open-item' data-item-id='" + esc(item.id) +
      "' data-item-type='" + esc(item.type || "") + "'>" +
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


/* ---------- Bibliotecas extras: musica, fotos, colecoes, playlists ---------- */
var BROWSE_KINDS = [
  { kind: "music", key: "music", collectionType: "music" },
  { kind: "photos", key: "photos", collectionType: "photos" },
  { kind: "collections", key: "collections", collectionType: "boxsets" },
  { kind: "playlists", key: "playlists", collectionType: "playlists" }
];
function browseKindForType(type) {
  if (type === "MusicAlbum" || type === "MusicArtist" || type === "Audio") {
    return "music";
  }
  if (type === "PhotoAlbum" || type === "Photo") { return "photos"; }
  if (type === "BoxSet") { return "collections"; }
  if (type === "Playlist") { return "playlists"; }
  return null;
}
function isFolderType(type) {
  return type === "MusicAlbum" || type === "MusicArtist" ||
    type === "PhotoAlbum" || type === "BoxSet" || type === "Playlist" ||
    type === "Folder" || type === "CollectionFolder";
}
function openItem(item) {
  if (!item) { return; }
  if (item.type === "Audio") {
    pushScreen(playerScreen(item, item.resumeSeconds || 0, null, -1));
    return;
  }
  if (item.type === "Photo") { pushScreen(photoScreen(item)); return; }
  if (isFolderType(item.type)) {
    pushScreen(browseScreen(browseKindForType(item.type) || "collections",
      item.id, item.title));
    return;
  }
  pushScreen(detailsScreen(item.id));
}
function openItemById(id, type) {
  if (type === "Audio" || type === "Photo" || isFolderType(type)) {
    api("GET", "/api/items/" + encodeURIComponent(id), null,
      function (err, data) {
        if (err || !data) { toast(t("error_generic")); return; }
        var item = normalizeItem(data.item || data);
        if (!item.type) { item.type = type; }
        openItem(item);
      });
    return;
  }
  pushScreen(detailsScreen(id));
}
function librariesScreen() {
  var screen = {
    name: "libraries", views: null, error: null,
    render: function (s) {
      var html = railHtml("libraries") +
        "<div class='content'><div id='scroll-inner'>";
      html += "<div class='screen-title'>" + esc(t("libraries")) + "</div>";
      if (s.error) { html += errorHtml(s); }
      else if (!s.views) {
        html += "<div class='loading'>" + esc(t("loading")) + "</div>";
      } else {
        var shown = 0, i, j, exists;
        for (i = 0; i < BROWSE_KINDS.length; i++) {
          exists = false;
          for (j = 0; j < s.views.length; j++) {
            if (s.views[j].collection_type ===
                BROWSE_KINDS[i].collectionType) { exists = true; }
          }
          /* Colecao e playlist podem existir sem biblioteca propria. */
          if (BROWSE_KINDS[i].kind === "collections" ||
              BROWSE_KINDS[i].kind === "playlists") { exists = true; }
          if (!exists) { continue; }
          html += "<button type='button' class='setting-row focusable' " +
            "data-focus-id='browse-" + BROWSE_KINDS[i].kind + "'" +
            (shown === 0 ? " data-autofocus='1'" : "") +
            " data-action='open-browse' data-kind='" + BROWSE_KINDS[i].kind +
            "'>" + esc(t(BROWSE_KINDS[i].key)) + "</button>";
          shown++;
        }
        if (!shown) {
          html += "<div class='empty'>" + esc(t("browse_empty")) + "</div>";
        }
      }
      return html + "</div></div>";
    },
    onEnter: function (s) {
      api("GET", "/api/libraries", null, function (err, data) {
        if (err) { s.error = t("error_generic"); }
        else { s.views = data.items || []; }
        if (currentScreen() === s) { rerenderKeepingFocus(); }
      });
    }
  };
  return screen;
}
function browseScreen(kind, parentId, title) {
  var screen = {
    name: "browse", kind: kind, parentId: parentId || null,
    title: title || "", items: null, total: 0, error: null, loading: false,
    render: function (s) {
      var kindKey = s.kind;
      var i;
      for (i = 0; i < BROWSE_KINDS.length; i++) {
        if (BROWSE_KINDS[i].kind === s.kind) { kindKey = BROWSE_KINDS[i].key; }
      }
      var html = railHtml("libraries") +
        "<div class='content'><div id='scroll-inner'>";
      html += "<div class='screen-title'>" +
        esc(s.title || t(kindKey)) + "</div>";
      if (s.error) { html += errorHtml(s); }
      else if (!s.items) {
        html += "<div class='loading'>" + esc(t("loading")) + "</div>";
      } else if (!s.items.length) {
        html += "<div class='empty'>" + esc(t("browse_empty")) + "</div>";
      } else {
        for (i = 0; i < s.items.length; i++) {
          var item = s.items[i];
          html += "<button type='button' class='search-result focusable' " +
            "data-focus-id='browse-item-" + i + "'" +
            (i === 0 ? " data-autofocus='1'" : "") +
            " data-action='browse-open' data-index='" + i + "'>" +
            (item.posterUrl || item.thumbUrl ?
              "<img src='" + esc(item.posterUrl || item.thumbUrl) +
              "' alt=''>" : "") +
            "<div class='sr-text'><div class='sr-title'>" +
            esc(item.title) + "</div><div class='sr-sub'>" +
            esc(itemSub(item)) + "</div></div></button>";
        }
        if (s.items.length < s.total) {
          html += "<button type='button' class='btn focusable' " +
            "data-focus-id='browse-more' data-action='browse-more'>" +
            esc(t("load_more")) + "</button>";
        }
      }
      return html + "</div></div>";
    },
    onEnter: function (s) { loadBrowse(s, 0); }
  };
  return screen;
}
function loadBrowse(screen, start) {
  if (screen.loading) { return; }
  screen.loading = true;
  var path = "/api/browse?kind=" + encodeURIComponent(screen.kind) +
    "&start=" + start + "&limit=60" +
    (screen.parentId ? "&parent_id=" + encodeURIComponent(screen.parentId) : "");
  api("GET", path, null, function (err, data) {
    screen.loading = false;
    if (err) { screen.error = t("error_generic"); }
    else {
      screen.error = null;
      screen.total = data.total || 0;
      var items = normalizeList(data.items);
      if (!screen.items || start === 0) { screen.items = items; }
      else { screen.items = screen.items.concat(items); }
    }
    if (currentScreen() === screen) { rerenderKeepingFocus(); }
  });
}
function photoScreen(item) {
  var screen = {
    name: "photo", item: item,
    render: function (s) {
      var src = "/img/" + encodeURIComponent(s.item.id) +
        "/Primary?w=1920&h=1080";
      if (MOCK) { src = s.item.backdropUrl || s.item.posterUrl || ""; }
      return "<div class='photo-root'>" +
        "<button type='button' class='player-back focusable photo-back' " +
        "data-focus-id='photo-back' data-autofocus='1' " +
        "data-action='photo-back' aria-label='" + esc(t("back")) +
        "'>&#8249;</button>" +
        (src ? "<img class='photo-img' src='" + esc(src) + "' alt=''>" : "") +
        "<div class='photo-title'>" + esc(s.item.title) + "</div></div>";
    }
  };
  return screen;
}

/* ---------- Sessoes e SyncPlay ---------- */
function sessionsScreen() {
  var screen = {
    name: "sessions", sessions: null, sessionsAvailable: true,
    groups: null, error: null,
    render: function (s) {
      var html = railHtml("settings") +
        "<div class='content'><div id='scroll-inner'>";
      html += "<div class='screen-title'>" +
        esc(t("sessions_syncplay")) + "</div>";
      if (s.error) { html += errorHtml(s); }
      html += "<div class='row-title'>" + esc(t("sessions")) + "</div>";
      if (!s.sessions) {
        html += "<div class='loading'>" + esc(t("loading")) + "</div>";
      } else if (!s.sessionsAvailable) {
        html += "<div class='empty'>" +
          esc(t("sessions_unavailable")) + "</div>";
      } else if (!s.sessions.length) {
        html += "<div class='empty'>" + esc(t("sessions_none")) + "</div>";
      } else {
        var i;
        for (i = 0; i < s.sessions.length; i++) {
          var session = s.sessions[i];
          var sub = [session.client, session.device_name].join(" · ");
          if (session.now_playing) {
            sub += " · " + t("now_playing") + ": " +
              session.now_playing.name;
          }
          html += "<div class='setting-row'><span class='row-value'>" +
            esc(session.user_name || "") + "</span>" +
            esc(session.device_name || session.client || "") +
            "<span class='row-hint'>" + esc(sub) + "</span></div>";
        }
      }
      html += "<div class='row-title' style='margin-top:34px'>" +
        esc(t("syncplay")) + "</div>";
      html += "<div class='muted' style='font-size:25px;margin-bottom:18px'>" +
        esc(t("syncplay_hint")) + "</div>";
      if (state.syncPlay) {
        html += "<button type='button' class='btn focusable' " +
          "data-focus-id='syncplay-leave' data-autofocus='1' " +
          "data-action='syncplay-leave'>" +
          esc(t("syncplay_leave")) + " · " +
          esc(state.syncPlay.groupName || "") + "</button>";
      } else {
        html += "<button type='button' class='btn primary focusable' " +
          "data-focus-id='syncplay-create' data-autofocus='1' " +
          "data-action='syncplay-create'>" +
          esc(t("syncplay_create")) + "</button>";
      }
      if (s.groups && s.groups.length) {
        var j;
        for (j = 0; j < s.groups.length; j++) {
          var group = s.groups[j];
          html += "<button type='button' class='setting-row focusable' " +
            "data-focus-id='syncplay-group-" + j + "' " +
            "data-action='syncplay-join' data-index='" + j + "'>" +
            "<span class='row-value'>" +
            esc(t("participants", {
              count: (group.participants || []).length
            })) + "</span>" + esc(group.group_name || t("syncplay")) +
            "<span class='row-hint'>" + esc(group.state || "") +
            "</span></button>";
        }
      } else if (s.groups) {
        html += "<div class='empty'>" + esc(t("syncplay_none")) + "</div>";
      }
      return html + "</div></div>";
    },
    onEnter: function (s) { loadSessions(s); }
  };
  return screen;
}
function loadSessions(screen) {
  api("GET", "/api/sessions", null, function (err, data) {
    screen.sessions = err ? [] : (data.sessions || []);
    screen.sessionsAvailable = !err && data.available !== false;
    if (currentScreen() === screen) { rerenderKeepingFocus(); }
  });
  api("GET", "/api/syncplay/groups", null, function (err, data) {
    screen.groups = err ? [] : (data.groups || []);
    if (currentScreen() === screen) { rerenderKeepingFocus(); }
  });
}
function syncPlaySet(group) {
  state.syncPlay = group ? {
    groupId: group.group_id, groupName: group.group_name || ""
  } : null;
  storageSet("rustfin.syncPlay",
    state.syncPlay ? JSON.stringify(state.syncPlay) : "");
}
function syncPlayCreate(item, positionSeconds, done) {
  var name = state.session && state.session.user ?
    state.session.user.name : "RustFin";
  api("POST", "/api/syncplay/new", { group_name: name },
    function (err, data) {
      if (err || !data || !data.group) {
        toast(t("error_generic"));
        if (done) { done(false); }
        return;
      }
      syncPlaySet(data.group);
      toast(t("syncplay_joined", { name: data.group.group_name || name }));
      if (item) {
        api("POST", "/api/syncplay/set-new-queue", {
          item_ids: [item.id],
          playing_item_position: 0,
          start_position_ticks: Math.floor((positionSeconds || 0) * 10000000)
        }, function () { });
      }
      if (done) { done(true); }
    });
}
function syncPlayJoin(group, done) {
  api("POST", "/api/syncplay/join", { group_id: group.group_id },
    function (err) {
      if (err) {
        toast(t("error_generic"));
        if (done) { done(false); }
        return;
      }
      syncPlaySet(group);
      toast(t("syncplay_joined", { name: group.group_name || "" }));
      if (done) { done(true); }
    });
}
function syncPlayLeave(done) {
  api("POST", "/api/syncplay/leave", {}, function () {
    syncPlaySet(null);
    toast(t("syncplay_left"));
    if (done) { done(); }
  });
}

/* ---------- Detalhes ---------- */
function detailsScreen(itemId) {
  var screen = {
    name: "details", itemId: itemId, item: null, error: null,
    seasons: null, seasonId: null, episodes: null, similar: null,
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
      if (s.similar && s.similar.length) {
        html += "<div class='details-similar'>" +
          rowHtml("similar_titles", s.similar, "poster", "similar",
            false, false) + "</div>";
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
function isImageSubtitle(track) {
  var c = track && track.codec ? String(track.codec).toLowerCase() : "";
  return c === "pgssub" || c === "pgs" || c === "hdmv_pgs_subtitle" ||
    c === "dvdsub" || c === "vobsub" || c === "dvd_subtitle" || c === "xsub";
}
function subtitleTrackByIndex(item, index) {
  var tracks = item ? item.subtitleTracks : null, i;
  if (!tracks) { return null; }
  for (i = 0; i < tracks.length; i++) {
    if (tracks[i].index === index) { return tracks[i]; }
  }
  return null;
}
function streamSubtitleInfo(screen, index) {
  var list = screen && screen.stream ? screen.stream.subtitles : null, i;
  if (!list) { return null; }
  for (i = 0; i < list.length; i++) {
    if (list[i].index === index) { return list[i]; }
  }
  return null;
}
/* Entrega decidida pelo servidor no playback-info: External vira
   track no video, Embed ja vem dentro do arquivo em direct play e
   Encode e queima no servidor. Sem playback-info ainda, vale o que
   a tela de detalhes souber da faixa. */
function subtitleDeliveryOf(screen, index) {
  if (index === null || index === undefined || index < 0) { return null; }
  var info = streamSubtitleInfo(screen, index);
  if (info && info.delivery_method) { return info.delivery_method; }
  var track = subtitleTrackByIndex(screen ? screen.item : null, index);
  if (track && track.deliveryMethod) { return track.deliveryMethod; }
  if (info && info.is_external) { return "External"; }
  if (track && track.isExternal) { return "External"; }
  return null;
}
function normalizeSubtitleLang(lang) {
  var c = String(lang || "").toLowerCase().split("-")[0];
  if (c === "por" || c === "pob") { return "pt"; }
  if (c === "eng") { return "en"; }
  if (c === "spa") { return "es"; }
  if (c === "fra" || c === "fre") { return "fr"; }
  if (c === "deu" || c === "ger") { return "de"; }
  if (c === "ita") { return "it"; }
  if (c === "jpn") { return "ja"; }
  if (c === "kor") { return "ko"; }
  if (c === "zho" || c === "chi") { return "zh"; }
  return c;
}
function externalTrackElement(video) {
  if (!video || !video.getElementsByTagName) { return null; }
  var els = video.getElementsByTagName("track");
  return els && els.length ? els[0] : null;
}
function disableAllTextTracks(video) {
  if (!video || !video.textTracks) { return; }
  var i;
  for (i = 0; i < video.textTracks.length; i++) {
    try { video.textTracks[i].mode = "disabled"; } catch (e) { }
  }
}
/* Faixa embutida que o pipeline da TV expoe em textTracks, casando
   idioma e, se houver mais de uma no mesmo idioma, o rotulo. Sem
   casamento unico nao arrisca mostrar a faixa errada: quem chama
   reinicia pelo playback-info, ainda em Embed e direct play. */
function embeddedSubtitleTrack(video, track) {
  if (!video || !video.textTracks || !track) { return null; }
  var externalEl = externalTrackElement(video);
  var externalTrack = externalEl ? externalEl.track : null;
  var wantedLang = normalizeSubtitleLang(track.language);
  var wantedLabel = String(track.label || "").toLowerCase();
  var matches = [], i, candidate, label;
  for (i = 0; i < video.textTracks.length; i++) {
    candidate = video.textTracks[i];
    if (candidate === externalTrack) { continue; }
    if (candidate.kind && candidate.kind !== "subtitles" &&
        candidate.kind !== "captions") { continue; }
    label = String(candidate.label || "").toLowerCase();
    if (wantedLang &&
        normalizeSubtitleLang(candidate.language) === wantedLang) {
      matches.push(candidate);
    } else if (wantedLabel && label &&
        (label === wantedLabel || label.indexOf(wantedLabel) >= 0 ||
         wantedLabel.indexOf(label) >= 0)) {
      matches.push(candidate);
    }
  }
  if (matches.length === 1) { return matches[0]; }
  if (matches.length > 1 && wantedLabel) {
    for (i = 0; i < matches.length; i++) {
      label = String(matches[i].label || "").toLowerCase();
      if (label && (label === wantedLabel ||
          label.indexOf(wantedLabel) >= 0)) { return matches[i]; }
    }
    var reverse = null, reverseCount = 0;
    for (i = 0; i < matches.length; i++) {
      label = String(matches[i].label || "").toLowerCase();
      if (label && wantedLabel.indexOf(label) >= 0) {
        reverse = matches[i];
        reverseCount++;
      }
    }
    if (reverseCount === 1) { return reverse; }
  }
  return null;
}
function selectEmbeddedSubtitle(screen, video) {
  var track = subtitleTrackByIndex(screen.item, screen.subtitleIndex);
  var embedded = embeddedSubtitleTrack(video, track);
  if (!embedded) { return false; }
  disableAllTextTracks(video);
  try { embedded.mode = "showing"; } catch (e) { return false; }
  return embedded.mode === "showing";
}
function externalSubtitleReady(video) {
  var el = externalTrackElement(video);
  return !!(el && el.track && el.track.cues && el.track.cues.length);
}
/* Legenda externa sempre com elemento track novo: reutilizar o
   elemento trocando só o src fazia o Chromium da TV manter a faixa
   velha ou nenhuma, sem erro. Ouve load e error, confere cues e só
   então chama onDone(true). Sem load em 8s conta como falha. */
function attachExternalSubtitle(screen, video, url, track, onDone) {
  if (!video || !url) {
    if (onDone) { onDone(false); }
    return false;
  }
  disableAllTextTracks(video);
  var old = externalTrackElement(video);
  if (old && video.removeChild) {
    try { video.removeChild(old); } catch (e) { }
  }
  var el = document.createElement("track");
  el.id = "player-subtitle-track";
  el.kind = "subtitles";
  if (track && track.language) {
    el.srclang = normalizeSubtitleLang(track.language);
  }
  if (track && track.label) { el.label = track.label; }
  el.default = true;
  screen.subtitleDelayApplied = 0;
  var done = false;
  function finish(ok) {
    if (done) { return; }
    done = true;
    if (ok) {
      disableAllTextTracks(video);
      if (el.track) {
        try { el.track.mode = "showing"; } catch (e) { }
      }
      applySubtitleDelay(screen, video);
    }
    if (onDone) { onDone(ok); }
  }
  if (el.addEventListener) {
    el.addEventListener("load", function () {
      finish(!!(el.track && el.track.cues && el.track.cues.length));
    });
    el.addEventListener("error", function () { finish(false); });
  }
  video.appendChild(el);
  el.src = url;
  if (el.track) {
    try { el.track.mode = "showing"; } catch (e2) { }
  }
  setTimeout(function () {
    if (!done) { finish(externalSubtitleReady(video)); }
  }, 8000);
  return true;
}
/* Aplica legenda externa com retomada automática: falhou, recria o
   track uma vez; falhou de novo, renegocia a reprodução na mesma
   posição. Sucesso só é anunciado com cues conferidas. */
function applyExternalSubtitle(screen, video, url, track, label, renegotiate) {
  toast(t("subtitle_applying", { label: label }));
  attachExternalSubtitle(screen, video, url, track, function (ok) {
    if (currentScreen() !== screen) { return; }
    if (ok) {
      toast(t("subtitle_applied", { label: label }));
      scheduleOverlayHide(screen);
      rerenderKeepingFocus();
      return;
    }
    attachExternalSubtitle(screen, video, url, track, function (ok2) {
      if (currentScreen() !== screen) { return; }
      if (ok2) {
        toast(t("subtitle_applied", { label: label }));
        scheduleOverlayHide(screen);
        rerenderKeepingFocus();
        return;
      }
      toast(t("subtitle_failed", { label: label }));
      if (renegotiate) {
        startPlayback(screen, screen.position);
      }
      scheduleOverlayHide(screen);
      rerenderKeepingFocus();
    });
  });
}
/* Troca de legenda no player com retorno imediato na tela. External
   troca so o track e Embed troca so a faixa embutida quando o
   pipeline aceita, sem reiniciar o video e mantendo o direct play.
   Encode e queima no servidor: declara a demora e reinicia na mesma
   posicao, igual a faixa embutida que o pipeline nao expoe. */
function switchSubtitle(screen, pickedId) {
  var track = subtitleTrackByIndex(screen.item, pickedId);
  var label = pickedId === -1 ? t("subtitles_off") :
    trackLabel(screen.item.subtitleTracks, pickedId);
  var currentId = screen.subtitleIndex;
  var currentDelivery = subtitleDeliveryOf(screen, currentId);
  var nextDelivery = subtitleDeliveryOf(screen, pickedId);
  var video = playerVideo();
  screen.subtitleIndex = pickedId;
  showOverlay(screen);
  if (pickedId === currentId && currentDelivery !== "Encode" &&
      !isImageSubtitle(track)) {
    if (nextDelivery === "External" && video &&
        !externalSubtitleReady(video)) {
      var sameInfo = streamSubtitleInfo(screen, pickedId);
      if (sameInfo && sameInfo.url) {
        applyExternalSubtitle(screen, video, sameInfo.url, track, label, true);
        scheduleOverlayHide(screen);
        rerenderKeepingFocus();
        return;
      }
    }
    toast(t("subtitle_applied", { label: label }));
    scheduleOverlayHide(screen);
    rerenderKeepingFocus();
    return;
  }
  /* Legenda de imagem nunca tenta Embed cego: o pipeline da TV não
     expõe DVDSUB e PGS em textTracks e a falha era silenciosa.
     Renegocia com Encode, aviso de queima e teto no servidor. */
  if (pickedId >= 0 && (isImageSubtitle(track) || nextDelivery === "Encode")) {
    beginBurnInWait(screen);
    toast(t("subtitle_burnin_loading"));
    scheduleOverlayHide(screen);
    rerenderKeepingFocus();
    startPlayback(screen, screen.position);
    return;
  }
  if (screen.stream && video && currentDelivery !== "Encode") {
    if (pickedId === -1) {
      disableAllTextTracks(video);
      toast(t("subtitle_applied", { label: label }));
      scheduleOverlayHide(screen);
      rerenderKeepingFocus();
      return;
    }
    if (nextDelivery === "External") {
      var info = streamSubtitleInfo(screen, pickedId);
      if (info && info.url) {
        applyExternalSubtitle(screen, video, info.url, track, label, true);
        scheduleOverlayHide(screen);
        rerenderKeepingFocus();
        return;
      }
    }
    if (nextDelivery === "Embed" && selectEmbeddedSubtitle(screen, video)) {
      toast(t("subtitle_applied", { label: label }));
      scheduleOverlayHide(screen);
      rerenderKeepingFocus();
      return;
    }
  }
  toast(t("subtitle_applying", { label: label }));
  scheduleOverlayHide(screen);
  rerenderKeepingFocus();
  startPlayback(screen, screen.position);
}
function reopenSubtitlePanel(screen) {
  if (currentScreen() === screen && !state.panel &&
      screen.overlayVisible) {
    playerPick(screen, "subtitles");
  }
}
/* Atualizar arquivos de legenda: rebusca as faixas no servidor sem
   tocar no elemento de video. Posicao, pausa e faixa atual ficam
   como estao, e o retorno na tela diz quantas faixas novas vieram.
   Se o servidor nega o refresh de arquivos por falta de conta
   administradora, a rebusca ainda vale e o retorno declara isso. */
function refreshSubtitleTracks(screen) {
  if (screen.refreshingSubtitles) {
    toast(t("subtitle_refreshing"));
    showOverlay(screen);
    rerenderKeepingFocus();
    return;
  }
  screen.refreshingSubtitles = true;
  var oldTracks = screen.item.subtitleTracks || [];
  var known = [], i;
  for (i = 0; i < oldTracks.length; i++) {
    known.push(oldTracks[i].index);
  }
  toast(t("subtitle_refreshing"));
  showOverlay(screen);
  rerenderKeepingFocus();
  api("POST",
    "/api/items/" + encodeURIComponent(screen.item.id) +
      "/subtitles/refresh",
    { known_indices: known },
    function (err, data) {
      screen.refreshingSubtitles = false;
      if (currentScreen() !== screen) { return; }
      var reopen = screen.overlayVisible;
      if (err || !data || !data.subtitles) {
        toast(t("subtitle_refresh_failed"));
        if (reopen) {
          showOverlay(screen);
          scheduleOverlayHide(screen);
        }
        rerenderKeepingFocus();
        if (reopen) { reopenSubtitlePanel(screen); }
        return;
      }
      var newTracks = [], newCount = 0, j, k, entry;
      for (j = 0; j < data.subtitles.length; j++) {
        entry = data.subtitles[j];
        newTracks.push({
          index: entry.index,
          label: entry.title || entry.language || "",
          language: entry.language,
          codec: (entry.codec || "").toLowerCase(),
          isDefault: !!entry.is_default,
          isExternal: !!entry.is_external,
          deliveryMethod: entry.delivery_method || null
        });
        if (known.indexOf(entry.index) < 0) { newCount++; }
      }
      var selectedTrack = subtitleTrackByIndex(
        screen.item, screen.subtitleIndex);
      screen.item.subtitleTracks = newTracks;
      if (selectedTrack &&
          !subtitleTrackByIndex(screen.item, screen.subtitleIndex)) {
        screen.item.subtitleTracks.push(selectedTrack);
      }
      if (screen.stream) {
        var oldInfo = screen.stream.subtitles || [];
        for (j = 0; j < data.subtitles.length; j++) {
          if (data.subtitles[j].delivery_method) { continue; }
          for (k = 0; k < oldInfo.length; k++) {
            if (oldInfo[k].index === data.subtitles[j].index &&
                oldInfo[k].delivery_method) {
              data.subtitles[j].delivery_method =
                oldInfo[k].delivery_method;
            }
          }
        }
        screen.stream.subtitles = data.subtitles;
      }
      if (newCount === 1) {
        toast(t("subtitle_refresh_found_one"));
      } else if (newCount > 1) {
        toast(t("subtitle_refresh_found_many", { count: newCount }));
      } else if (data.refresh === "forbidden") {
        toast(t("subtitle_refresh_forbidden"));
      } else {
        toast(t("subtitle_refresh_none", { count: newTracks.length }));
      }
      if (reopen) {
        showOverlay(screen);
        scheduleOverlayHide(screen);
      }
      rerenderKeepingFocus();
      if (reopen) { reopenSubtitlePanel(screen); }
    });
}
function subtitleOptionLabel(screen, track) {
  var label = track.label || "";
  if (subtitleDeliveryOf(screen, track.index) === "Encode" ||
      isImageSubtitle(track)) {
    label += " · " + t("subtitle_encode_hint");
  }
  return label;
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
        if ((data.type === "Movie" || data.type === "Series") &&
            screen.similar === null) {
          loadSimilar(screen);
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
function loadSimilar(screen) {
  api("GET", "/api/items/" + encodeURIComponent(screen.itemId) + "/similar",
    null, function (err, data) {
      screen.similar = err ? [] : normalizeList(data.items);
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
    options.push({ id: tracks[i].index,
      label: kind === "subtitles" ?
        subtitleOptionLabel(screen, tracks[i]) : tracks[i].label });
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

/* Barra: marcador e preenchimento seguem a prévia aberta. Buffer
   é camada separada, discreta, nunca progresso. Espelho de
   seek_bar_fractions e burn_in_ready do núcleo. */
function seekBarFractions(position, preview, buffered, duration) {
  if (!duration || duration <= 0 || !isFinite(duration)) {
    return { shown: 0, buffered: 0 };
  }
  var shown = preview !== null && preview !== undefined ? preview : position;
  if (!isFinite(shown)) { shown = 0; }
  if (!isFinite(buffered)) { buffered = 0; }
  var shownFraction = Math.max(0, Math.min(1, shown / duration));
  /* Buffer nunca pinta o filme inteiro: pipeline da TV pode
     declarar faixa até o fim antes de codificar. Teto honesto de
     60s à frente da posição mostrada. */
  var bufferedCap = shown + 60;
  return {
    shown: shownFraction,
    buffered: Math.max(shownFraction,
      Math.min(1, Math.min(buffered, bufferedCap) / duration))
  };
}
function burnInReady(readyState, bufferedAhead, remaining) {
  if (readyState < 3 || !isFinite(bufferedAhead)) { return false; }
  var wanted = Math.min(2, Math.max(0, remaining || 0));
  return bufferedAhead >= wanted;
}
function isBurnInSelection(screen) {
  if (!screen || screen.subtitleIndex === null ||
      screen.subtitleIndex === undefined || screen.subtitleIndex < 0) {
    return false;
  }
  var track = subtitleTrackByIndex(screen.item, screen.subtitleIndex);
  return isImageSubtitle(track) ||
    subtitleDeliveryOf(screen, screen.subtitleIndex) === "Encode";
}
/* So o intervalo continuo que contem o currentTime conta, com
   tolerancia pequena de borda. Intervalo descontiguo mais a frente
   nao e buffer do ponto atual e nao pode pintar a barra nem provar
   que a queima avancou. */
function bufferedAheadSeconds(video) {
  if (!video || !video.buffered || !video.buffered.length) { return 0; }
  var now = video.currentTime || 0;
  var i, ahead = 0;
  for (i = 0; i < video.buffered.length; i++) {
    try {
      if (video.buffered.start(i) <= now + 0.5 &&
          video.buffered.end(i) >= now - 0.5) {
        ahead = Math.max(ahead, video.buffered.end(i) - now);
      }
    } catch (e) { }
  }
  return Math.max(0, ahead);
}
/* Avanco real desde o inicio da espera da queima. currentTime maior
   que zero nao prova nada numa retomada, onde o filme ja comeca em
   21:09: so delta positivo pequeno entre observacoes conta, salto
   de busca nao conta. */
function burnInAdvancedSeconds(screen, video) {
  if (!video) { return screen.burnInAdvanced || 0; }
  var now = video.currentTime || 0;
  if (screen.burnInLastPosition === null ||
      screen.burnInLastPosition === undefined) {
    screen.burnInBasePosition = now;
    screen.burnInLastPosition = now;
    if (!screen.burnInAdvanced) { screen.burnInAdvanced = 0; }
    return screen.burnInAdvanced;
  }
  var delta = now - screen.burnInLastPosition;
  if (delta > 0 && delta < 5) {
    screen.burnInAdvanced = (screen.burnInAdvanced || 0) + delta;
  }
  screen.burnInLastPosition = now;
  return screen.burnInAdvanced;
}
function burnInAdvancing(screen, video) {
  return !!(video && !video.paused && video.readyState >= 2 &&
    burnInAdvancedSeconds(screen, video) > 0.25);
}
function clearBurnInWait(screen) {
  if (screen.burnInTimer) {
    clearInterval(screen.burnInTimer);
    screen.burnInTimer = null;
  }
  screen.burnInLoading = false;
}
/* Pedido dele em 2027-01-01: se o encode não acompanha, pausa e só
   continua com a queima pronta. Sem tocar sem legenda, sem pular
   trecho. A posição fica onde estava. */
function beginBurnInWait(screen) {
  if (!screen.burnInLoading) {
    screen.burnInWasPlaying = !screen.stream || !screen.paused;
    screen.burnInStartedAt = Date.now();
    screen.burnInBasePosition = null;
    screen.burnInLastPosition = null;
    screen.burnInAdvanced = 0;
  }
  screen.burnInLoading = true;
  /* Litefin toca de imediato e o servidor acompanha; pausar
     esperando buffer travava no pipeline da TV, que nao baixa
     pausado. Aviso com progresso fica sobre o filme. */
  showOverlay(screen);
}
function finishBurnInWait(screen, video) {
  if (!screen.burnInLoading || !video) { return; }
  var ahead = bufferedAheadSeconds(video);
  var remaining = Math.max(0, (screen.duration || 0) - (screen.position || 0));
  var playing = burnInAdvancing(screen, video);
  if (!playing &&
      !burnInReady(video ? video.readyState : 0, ahead, remaining)) {
    return;
  }
  var elapsed = screen.burnInStartedAt ?
    Math.round((Date.now() - screen.burnInStartedAt) / 1000) : 0;
  clearBurnInWait(screen);
  api("POST", "/api/log", {
    event: "burnin_ready", item_id: screen.item.id,
    play_method: screen.stream ? screen.stream.playMethod : "",
    code: elapsed, message: "buffered_ahead=" + Math.round(ahead),
    ready_state: video.readyState, network_state: video.networkState
  }, function () { });
  if (screen.burnInWasPlaying) {
    screen.paused = false;
    var promise = null;
    try { if (video.paused) { promise = video.play(); } } catch (e) { }
    if (promise && promise.catch) {
      promise.catch(function () {
        screen.paused = true;
        showOverlay(screen);
        rerenderKeepingFocus();
      });
    }
  } else {
    screen.paused = true;
    showOverlay(screen);
  }
  rerenderKeepingFocus();
  scheduleOverlayHide(screen);
}
function updateBurnInProgress(screen, video) {
  var ahead = bufferedAheadSeconds(video);
  var pct = Math.min(100, Math.round(ahead / 2 * 100));
  var elapsed = screen.burnInStartedAt ?
    Math.round((Date.now() - screen.burnInStartedAt) / 1000) : 0;
  var bar = document.getElementById("burnin-bar-fill");
  if (bar) { bar.style.width = pct + "%"; }
  var label = document.getElementById("burnin-progress");
  if (label) {
    label.innerHTML = esc(t("subtitle_burnin_progress", {
      ahead: Math.round(ahead), seconds: elapsed
    }));
  }
  var advancing = burnInAdvancing(screen, video);
  if (advancing) { finishBurnInWait(screen, video); return; }
  /* Erro so sem avanco real e sem buffer continuo a frente. */
  if (elapsed > 45 && ahead < 1 &&
      burnInAdvancedSeconds(screen, video) <= 0.25) {
    clearBurnInWait(screen);
    screen.paused = true;
    if (video) { try { video.pause(); } catch (e) { } }
    screen.error = t("subtitle_failed", {
      label: trackLabel(screen.item.subtitleTracks, screen.subtitleIndex)
    });
    showOverlay(screen);
    rerenderKeepingFocus();
  }
}
function pollBurnInReady(screen) {
  if (screen.burnInTimer) { clearInterval(screen.burnInTimer); }
  screen.burnInTimer = setInterval(function () {
    if (currentScreen() !== screen || !screen.burnInLoading) {
      clearBurnInWait(screen);
      return;
    }
    var video = playerVideo();
    updateBurnInProgress(screen, video);
    finishBurnInWait(screen, video);
  }, 500);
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
    segments: [], segmentDismissed: {}, activeSegmentType: null,
    trickplay: null, seekPreview: null, syncTimer: null,
    syncApplying: false, subtitleDelayApplied: 0,
    listenersAttached: false, seekTarget: 0, refreshingSubtitles: false,
    burnInLoading: false, burnInWasPlaying: false, burnInTimer: null,
    burnInStartedAt: 0, burnInBasePosition: null,
    burnInLastPosition: null, burnInAdvanced: 0,
    bufferedEnd: 0, hls: null, hlsRecoveries: 0,
    playbackSeq: 0, playbackLoading: false,
    mediaSourceId: item.mediaSourceId || null,
    render: function (s) {
      return "<div class='player-root'>" +
        "<video id='player-video' preload='auto'></video><div id='player-overlay'>" + s.renderOverlay(s) +
        "</div></div>";
    },
    renderOverlay: function (s) {
      /* s.item, não o item da abertura: o próximo episódio troca o
         item na mesma tela e o overlay precisa acompanhar. */
      var item = s.item;
      var html = "";
      if (s.error) {
        html += "<div class='player-error'>" + esc(s.error) + "</div>";
      }
      if (s.burnInLoading) {
        html += "<div class='burnin-loading'>" +
          "<button type='button' class='burnin-close focusable' " +
          "data-focus-id='burnin-close' data-action='burnin-close' " +
          "aria-label='" + esc(t("close")) + "'>&times;</button>" +
          esc(t("subtitle_burnin_loading")) +
          "<div class='burnin-bar'><div class='burnin-bar-fill' " +
          "id='burnin-bar-fill'></div></div>" +
          "<div class='burnin-progress' id='burnin-progress'></div></div>";
      }
      var segment = activeSegment(s);
      if (segment) {
        html += "<button type='button' class='skip-segment focusable' " +
          "data-focus-id='player-skip-segment' data-action='skip-segment'>" +
          esc(t(segmentLabelKey(segment.type))) + "</button>";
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
          "<button type='button' class='player-round back10 focusable' data-focus-id='player-back10' " +
          "data-action='seek' data-delta='-10'>-10</button>" +
          "<button type='button' class='player-round main focusable' data-focus-id='player-toggle' " +
          "data-autofocus='1' data-action='toggle-play' aria-label='" +
          esc(t(s.paused ? "play" : "pause")) + "'>" +
          (s.paused ? "<span class='play-tri'></span>" :
            "<span class='pause-bars'><span></span><span></span></span>") +
          "</button>" +
          "<button type='button' class='player-round fwd10 focusable' data-focus-id='player-fwd10' " +
          "data-action='seek' data-delta='10'>+10</button></div>";
        var preview = s.seekPreview !== null && s.seekPreview !== undefined ?
          s.seekPreview : s.position;
        var fractions = seekBarFractions(
          s.position, s.seekPreview, s.bufferedEnd || 0, s.duration);
        var pct = fractions.shown * 100;
        var previewPct = pct;
        var bufferedPct = fractions.buffered * 100;
        html += "<div class='player-bottom'>";
        if (state.focusId === "player-seek") {
          html += trickplayPreviewHtml(s, preview, previewPct);
        }
        html += "<div class='seek-row'>" +
          "<div class='seek-time' id='seek-current'>" + fmtTime(s.position) + "</div>" +
          "<div class='seek-time right' id='seek-total'>" + fmtTime(s.duration) + "</div>" +
          "<button type='button' class='seek-track focusable' " +
          "data-focus-id='player-seek' data-action='seek-track' aria-label='" +
          esc(t("seek_preview")) + "'>" +
          "<span class='seek-buffered' id='seek-buffered' " +
          "style='width:" + bufferedPct + "%'></span><span class='seek-fill' id='seek-fill' style='width:" +
          pct + "%'></span><span class='seek-knob' id='seek-knob' style='left:" + pct +
          "%'></span></button></div>";
        html += "<div class='player-actions'>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-audio' " +
          "data-action='player-audio'>" + esc(t("audio")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-subtitles' " +
          "data-action='player-subtitles'>" + esc(t("subtitles")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-quality' " +
          "data-action='player-quality'>" + esc(t("quality")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-speed' " +
          "data-action='player-speed'>" + esc(t("speed")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-subtitle-style' " +
          "data-action='player-subtitle-style'>" + esc(t("subtitle_style")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-syncplay' " +
          "data-action='player-syncplay'>" + esc(t("syncplay")) + "</button>" +
          "<button type='button' class='player-action focusable' data-focus-id='player-diagnostic' " +
          "data-action='player-diagnostic'>" + esc(t("playback_diagnostic")) + "</button>" +
          "</div></div>";
      }
      return html;
    },
    onEnter: function (s) {
      startPlayback(s, s.startSeconds);
      loadSegments(s);
      loadTrickplay(s);
      startSyncPoll(s);
    },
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

function segmentLabelKey(type) {
  if (type === "intro") { return "skip_intro"; }
  if (type === "outro") { return "skip_credits"; }
  if (type === "recap") { return "skip_recap"; }
  if (type === "preview") { return "skip_preview"; }
  return "skip_commercial";
}
function activeSegment(screen) {
  var i, segment;
  for (i = 0; i < (screen.segments || []).length; i++) {
    segment = screen.segments[i];
    if (screen.segmentDismissed[segment.type + segment.start_seconds]) {
      continue;
    }
    if (screen.position >= segment.start_seconds &&
        screen.position < segment.end_seconds - 1) {
      return segment;
    }
  }
  return null;
}
function loadSegments(screen) {
  api("GET", "/api/items/" + encodeURIComponent(screen.item.id) +
    "/segments", null, function (err, data) {
      if (err || currentScreen() !== screen) { return; }
      screen.segments = data.segments || [];
      rerenderKeepingFocus();
    });
}
function loadTrickplay(screen) {
  api("GET", "/api/items/" + encodeURIComponent(screen.item.id) +
    "/trickplay", null, function (err, data) {
      if (err || currentScreen() !== screen) { return; }
      screen.trickplay = data && data.available ? data : null;
    });
}
function trickplayPreviewHtml(screen, previewSeconds, previewPct) {
  var left = Math.min(88, Math.max(4, previewPct));
  var html = "<div class='seek-preview' style='left:" + left + "%'>";
  var info = screen.trickplay;
  if (info && info.interval_ms && info.thumbnail_count) {
    var thumb = Math.floor(previewSeconds * 1000 / info.interval_ms);
    thumb = Math.max(0, Math.min(info.thumbnail_count - 1, thumb));
    var perTile = info.tile_width * info.tile_height;
    var tile = Math.floor(thumb / perTile);
    var inTile = thumb % perTile;
    var col = inTile % info.tile_width;
    var row = Math.floor(inTile / info.tile_width);
    var displayW = 288;
    var displayH = info.width && info.height ?
      Math.round(displayW * info.height / info.width) : 162;
    var url = String(info.tile_url_template || "")
      .split("{index}").join(String(tile));
    html += "<div class='seek-thumb' style='width:" + displayW +
      "px;height:" + displayH + "px;background-image:url(" + esc(url) +
      ");background-size:" + (displayW * info.tile_width) + "px " +
      (displayH * info.tile_height) + "px;background-position:" +
      (-col * displayW) + "px " + (-row * displayH) + "px'></div>";
  }
  html += "<div class='seek-preview-time'>" + fmtTime(previewSeconds) +
    "</div></div>";
  return html;
}
function applySubtitleDelay(screen, video) {
  var wanted = (state.subtitlePrefs.delay_ms || 0) / 1000;
  var delta = wanted - (screen.subtitleDelayApplied || 0);
  if (!video || !video.textTracks || !video.textTracks.length || !delta) {
    return;
  }
  var externalEl = externalTrackElement(video);
  var track = externalEl && externalEl.track ?
    externalEl.track : video.textTracks[0];
  if (!track || !track.cues || !track.cues.length) { return; }
  var i;
  for (i = 0; i < track.cues.length; i++) {
    try {
      track.cues[i].startTime = Math.max(0, track.cues[i].startTime + delta);
      track.cues[i].endTime = Math.max(
        track.cues[i].startTime, track.cues[i].endTime + delta);
    } catch (e) { }
  }
  screen.subtitleDelayApplied = wanted;
}
function pickSubtitleStyle(kind, after) {
  var prefs = state.subtitlePrefs;
  var options = [], i, values;
  if (kind === "size") {
    values = [75, 100, 125, 150, 175, 200];
    for (i = 0; i < values.length; i++) {
      options.push({ id: values[i], label: values[i] + "%" });
    }
    optionsPanel(t("subtitle_size"), options, prefs.size_percent,
      function (picked) {
        prefs.size_percent = picked.id;
        saveSubtitlePrefs();
        if (after) { after(); }
      });
    return;
  }
  if (kind === "color") {
    values = ["white", "yellow", "cyan", "green"];
    for (i = 0; i < values.length; i++) {
      options.push({ id: values[i],
        label: t("subtitle_color_" + values[i]) });
    }
    optionsPanel(t("subtitle_color"), options, prefs.color,
      function (picked) {
        prefs.color = picked.id;
        saveSubtitlePrefs();
        if (after) { after(); }
      });
    return;
  }
  values = [-2000, -1000, -500, -250, 0, 250, 500, 1000, 2000];
  for (i = 0; i < values.length; i++) {
    options.push({ id: values[i],
      label: t("delay_value", { ms: values[i] }) });
  }
  optionsPanel(t("subtitle_delay"), options, prefs.delay_ms,
    function (picked) {
      prefs.delay_ms = picked.id;
      saveSubtitlePrefs();
      var screen = currentScreen();
      if (screen && screen.name === "player") {
        applySubtitleDelay(screen, playerVideo());
      }
      if (after) { after(); }
    });
}
function subtitleStylePanel(screen) {
  var prefs = state.subtitlePrefs;
  openPanel({
    title: t("subtitle_style"),
    autofocusId: "panel-opt-size",
    bodyHtml: function () {
      return "<div class='muted' style='font-size:25px;line-height:1.45;" +
        "margin-bottom:22px'>" + esc(t("subtitle_style_hint")) + "</div>" +
        "<div class='panel-options'>" +
        "<button type='button' class='panel-option focusable' " +
        "data-focus-id='panel-opt-size' data-action='subtitle-style-pick' " +
        "data-kind='size'>" + esc(t("subtitle_size")) + ": " +
        prefs.size_percent + "%</button>" +
        "<button type='button' class='panel-option focusable' " +
        "data-focus-id='panel-opt-color' data-action='subtitle-style-pick' " +
        "data-kind='color'>" + esc(t("subtitle_color")) + ": " +
        esc(t("subtitle_color_" + prefs.color)) + "</button>" +
        "<button type='button' class='panel-option focusable' " +
        "data-focus-id='panel-opt-delay' data-action='subtitle-style-pick' " +
        "data-kind='delay'>" + esc(t("subtitle_delay")) + ": " +
        esc(t("delay_value", { ms: prefs.delay_ms })) + "</button></div>";
    },
    onPickKind: function (kind) {
      pickSubtitleStyle(kind, function () {
        if (screen && currentScreen() === screen) {
          showOverlay(screen);
          scheduleOverlayHide(screen);
        }
        rerenderKeepingFocus();
      });
    }
  });
}
function syncNotify(screen, action) {
  if (!state.syncPlay || screen.syncApplying) { return; }
  var body = {};
  if (action === "seek") {
    body.position_ticks = Math.floor((screen.position || 0) * 10000000);
  }
  api("POST", "/api/syncplay/" + action, body, function () { });
}
function startSyncPoll(screen) {
  if (screen.syncTimer) { clearInterval(screen.syncTimer); }
  screen.syncTimer = setInterval(function () {
    if (!state.syncPlay || currentScreen() !== screen) { return; }
    api("GET", "/api/syncplay/groups", null, function (err, data) {
      if (err || !state.syncPlay || currentScreen() !== screen) { return; }
      var groups = data.groups || [], group = null, i;
      for (i = 0; i < groups.length; i++) {
        if (groups[i].group_id === state.syncPlay.groupId) {
          group = groups[i];
        }
      }
      if (!group) { return; }
      var groupPosition = (group.position_ticks || 0) / 10000000;
      if (group.playing_item_id &&
          group.playing_item_id !== screen.item.id) {
        screen.syncApplying = true;
        api("GET", "/api/items/" +
          encodeURIComponent(group.playing_item_id), null,
          function (err2, itemData) {
            screen.syncApplying = false;
            if (err2 || currentScreen() !== screen) { return; }
            screen.item = normalizeItem(itemData.item || itemData);
            screen.mediaSourceId = screen.item.mediaSourceId || null;
            screen.stream = null;
            screen.segments = [];
            screen.trickplay = null;
            screen.position = groupPosition;
            screen.duration = screen.item.durationSeconds || 0;
            startPlayback(screen, groupPosition);
            loadSegments(screen);
            loadTrickplay(screen);
            rerenderKeepingFocus();
          });
        return;
      }
      var video = playerVideo();
      screen.syncApplying = true;
      if (groupPosition > 0 &&
          Math.abs(groupPosition - screen.position) > 3) {
        playerSeek(screen, groupPosition - screen.position);
      }
      if (video && (group.state === "Paused" || group.state === "Waiting") &&
          !video.paused) {
        try { video.pause(); } catch (e) { }
      } else if (video && group.state === "Playing" && video.paused) {
        try { video.play(); } catch (e2) { }
      }
      screen.syncApplying = false;
    });
  }, 3000);
}
function syncPlayPanel(screen) {
  api("GET", "/api/syncplay/groups", null, function (err, data) {
    var groups = err ? [] : (data.groups || []);
    var options = [], i;
    if (state.syncPlay) {
      options.push({ id: "leave", label: t("syncplay_leave") + " · " +
        (state.syncPlay.groupName || "") });
    } else {
      options.push({ id: "create", label: t("syncplay_create") });
      for (i = 0; i < groups.length; i++) {
        options.push({ id: "join-" + i,
          label: t("syncplay_join") + ": " +
            (groups[i].group_name || t("syncplay")) });
      }
    }
    optionsPanel(t("syncplay"), options, options[0].id,
      function (picked) {
        if (picked.id === "create") {
          syncPlayCreate(screen.item, screen.position, function () {
            rerenderKeepingFocus();
          });
        } else if (picked.id === "leave") {
          syncPlayLeave(function () { rerenderKeepingFocus(); });
        } else {
          var index = parseInt(String(picked.id).substring(5), 10);
          syncPlayJoin(groups[index], function () {
            rerenderKeepingFocus();
          });
        }
        showOverlay(screen);
        scheduleOverlayHide(screen);
      });
  });
}
/* Reafirma a legenda escolhida quando o pipeline termina de montar
   as faixas: Embed seleciona a embutida, External mantem so o track
   externo e desligada apaga todas. Encode ja vem queimada. */
function applySelectedSubtitle(screen, video) {
  if (!video) { return; }
  if (screen.subtitleIndex === null || screen.subtitleIndex < 0) {
    disableAllTextTracks(video);
    return;
  }
  var delivery = subtitleDeliveryOf(screen, screen.subtitleIndex);
  var track = subtitleTrackByIndex(screen.item, screen.subtitleIndex);
  if (delivery === "External" ||
      (screen.stream && screen.stream.subtitleUrl)) {
    if (externalSubtitleReady(video)) {
      var el = externalTrackElement(video);
      disableAllTextTracks(video);
      try { el.track.mode = "showing"; } catch (e) { }
    } else if (screen.stream && screen.stream.subtitleUrl &&
        !screen.subtitleAttaching) {
      screen.subtitleAttaching = true;
      attachExternalSubtitle(screen, video, screen.stream.subtitleUrl,
        track, function (ok) {
          screen.subtitleAttaching = false;
          if (!ok && currentScreen() === screen) {
            toast(t("subtitle_failed", {
              label: trackLabel(screen.item.subtitleTracks,
                screen.subtitleIndex)
            }));
          }
        });
    }
    return;
  }
  if (delivery === "Embed" && !isImageSubtitle(track)) {
    selectEmbeddedSubtitle(screen, video);
  }
}
/* Ouvintes do elemento de video uma vez so por tela de player. Eles
   leem screen.stream e screen.seekTarget atuais, entao reiniciar a
   reproducao nao empilha ouvintes com posicao e metodo velhos. */
/* Episódio seguinte na lista da série inteira, mesma regra de
   next_episode do núcleo: temporada e episódio numerados ordenam,
   sem número vale a ordem da lista. Último devolve null. */
function nextEpisodeInList(current, episodes) {
  if (!current || current.type !== "Episode") { return null; }
  var ordered = [], i;
  for (i = 0; i < (episodes || []).length; i++) {
    if (episodes[i].type === "Episode") { ordered.push(episodes[i]); }
  }
  if (!ordered.length) { return null; }
  var numbered = true;
  for (i = 0; i < ordered.length; i++) {
    if (ordered[i].seasonNumber === null ||
        ordered[i].seasonNumber === undefined ||
        ordered[i].episodeNumber === null ||
        ordered[i].episodeNumber === undefined) {
      numbered = false;
    }
  }
  if (numbered) {
    ordered.sort(function (a, b) {
      if (a.seasonNumber !== b.seasonNumber) {
        return a.seasonNumber - b.seasonNumber;
      }
      return a.episodeNumber - b.episodeNumber;
    });
  }
  for (i = 0; i < ordered.length; i++) {
    if (ordered[i].id === current.id) {
      return i + 1 < ordered.length ? ordered[i + 1] : null;
    }
  }
  return null;
}
/* Faixa equivalente no episódio seguinte: mesmo idioma e mesmo
   formato primeiro, só idioma depois, padrão do episódio por fim.
   Legenda desligada continua desligada. */
function carryTrackIndex(oldTracks, oldIndex, newTracks, fallback) {
  if (oldIndex === -1) { return -1; }
  var old = null, i;
  for (i = 0; i < (oldTracks || []).length; i++) {
    if (oldTracks[i].index === oldIndex) { old = oldTracks[i]; }
  }
  if (old && old.language) {
    for (i = 0; i < (newTracks || []).length; i++) {
      if (newTracks[i].language === old.language &&
          (newTracks[i].codec || "") === (old.codec || "")) {
        return newTracks[i].index;
      }
    }
    for (i = 0; i < (newTracks || []).length; i++) {
      if (newTracks[i].language === old.language) {
        return newTracks[i].index;
      }
    }
  }
  return fallback;
}
/* Fim do episódio com autoplay ligado: busca a série inteira,
   acha o seguinte e toca do começo na mesma tela, sem voltar
   para a anterior e sem empilhar player sobre player. O elemento
   de vídeo e os ouvintes são os mesmos, só o item troca. Sem
   seguinte, com autoplay desligado ou em SyncPlay, volta como
   sempre. Queima, HLS e barra seguem pelo startPlayback normal. */
function playNextEpisodeOrBack(screen) {
  var item = screen.item;
  if (!state.autoplayNext || state.syncPlay || !item ||
      item.type !== "Episode" || !item.seriesId ||
      screen.autoplayLoading) {
    goBack();
    return;
  }
  screen.autoplayLoading = true;
  if (screen.reportTimer) {
    clearInterval(screen.reportTimer);
    screen.reportTimer = null;
  }
  showOverlay(screen);
  rerenderKeepingFocus();
  api("GET", "/api/items/" + encodeURIComponent(item.seriesId) + "/episodes",
    null, function (err, data) {
      if (currentScreen() !== screen) { return; }
      var next = err ? null :
        nextEpisodeInList(item, normalizeList(data.items));
      if (!next) {
        screen.autoplayLoading = false;
        goBack();
        return;
      }
      toast(t("next_episode") + ": " + next.title);
      api("GET", "/api/items/" + encodeURIComponent(next.id), null,
        function (err2, data2) {
          if (currentScreen() !== screen) { return; }
          screen.autoplayLoading = false;
          if (err2 || !data2) { goBack(); return; }
          var nextItem = normalizeItem(data2.item || data2);
          screen.audioIndex = carryTrackIndex(item.audioTracks,
            screen.audioIndex, nextItem.audioTracks,
            defaultTrackIndex(nextItem.audioTracks));
          screen.subtitleIndex = carryTrackIndex(item.subtitleTracks,
            screen.subtitleIndex, nextItem.subtitleTracks,
            defaultSubtitleIndex(nextItem.subtitleTracks));
          clearBurnInWait(screen);
          screen.item = nextItem;
          screen.startSeconds = 0;
          screen.position = 0;
          screen.duration = nextItem.durationSeconds || 0;
          screen.stream = null;
          screen.mediaSourceId = nextItem.mediaSourceId || null;
          screen.error = null;
          screen.paused = false;
          screen.seekPreview = null;
          screen.seekTarget = 0;
          screen.segments = [];
          screen.segmentDismissed = {};
          screen.activeSegmentType = null;
          screen.trickplay = null;
          screen.bufferedEnd = 0;
          screen.subtitleDelayApplied = 0;
          screen.refreshingSubtitles = false;
          rerenderKeepingFocus();
          startPlayback(screen, 0);
          loadSegments(screen);
          loadTrickplay(screen);
        });
    });
}
function attachPlayerListeners(screen, video) {
  if (screen.listenersAttached || !video || !video.addEventListener) {
    return;
  }
  screen.listenersAttached = true;
  video.addEventListener("loadedmetadata", function () {
    /* Transcode começa no StartTimeTicks: video.duration é o
       resto, não o filme. Sobrescrever encolhia a barra e a
       bolinha ficava presa na esquerda com o tempo avançando. */
    if (video.duration && isFinite(video.duration) &&
        screen.stream && screen.stream.seekInPlayer) {
      screen.duration = video.duration;
    }
    /* Fallback nativo de HLS e direct play: a timeline e a do
       filme inteiro, entao o alvo vale mesmo pequeno, maior que
       zero. Limpa apos aplicar para nao repetir a busca. */
    if (screen.seekTarget > 0 && screen.stream &&
        screen.stream.seekInPlayer) {
      var seekTarget = screen.seekTarget;
      screen.seekTarget = 0;
      try { video.currentTime = seekTarget; } catch (e) { }
    }
    applySelectedSubtitle(screen, video);
  });
  video.addEventListener("timeupdate", function () {
    if (screen.stream && screen.stream.url && !video.paused &&
        video.readyState >= 2) { screen.error = null; }
    var offset = screen.stream ?
      screen.stream.positionOffsetSeconds || 0 : 0;
    screen.position = offset + video.currentTime;
    updateSeekUi(screen);
    var segment = activeSegment(screen);
    var segmentType = segment ? segment.type : null;
    if (segmentType !== screen.activeSegmentType) {
      screen.activeSegmentType = segmentType;
      if (segmentType) { showOverlay(screen); }
      rerenderKeepingFocus();
      scheduleOverlayHide(screen);
    }
  });
  video.addEventListener("canplay", function () {
    finishBurnInWait(screen, video);
  });
  video.addEventListener("canplaythrough", function () {
    finishBurnInWait(screen, video);
  });
  video.addEventListener("progress", function () {
    updateSeekUi(screen);
    finishBurnInWait(screen, video);
  });
  video.addEventListener("playing", function () {
    finishBurnInWait(screen, video);
  });
  video.addEventListener("play", function () {
    if (screen.stream && screen.stream.url) { screen.error = null; }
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
    playNextEpisodeOrBack(screen);
  });
  video.addEventListener("error", function (event) {
    /* Erro de <track> de legenda externa sobe na captura e nao e
       falha do video: imagem tocando nao ganha aviso de player. */
    if (event && event.target && event.target !== video) { return; }
    var mediaError = video.error || {};
    api("POST", "/api/log", {
      event: "video_error", item_id: screen.item.id,
      play_method: screen.stream ? screen.stream.playMethod : "",
      code: mediaError.code || 0,
      message: mediaError.message || "",
      ready_state: video.readyState, network_state: video.networkState
    }, function () { });
    clearBurnInWait(screen);
    screen.error = t("player_error");
    screen.paused = true;
    showOverlay(screen);
    rerenderKeepingFocus();
  }, true);
}
/* HLS segmentado da queima e do transcode: quem pede segmento a
   segmento é o hls.js embutido, então o servidor tem consumidor
   desde o começo. MP4 progressivo foi o caminho que a TV não
   consumiu e o servidor matou sem consumidor em 2027-01-01.
   Sem hls.js ou sem MSE, cai para o src nativo da TV. */
function destroyHls(screen) {
  if (screen && screen.hls) {
    var old = screen.hls;
    screen.hls = null;
    try { old.destroy(); } catch (e) { }
  }
}
function isHlsUrl(url) {
  return !!url && String(url).indexOf(".m3u8") >= 0;
}
/* A playlist HLS do Jellyfin e do Ferrofin e a timeline do filme
   inteiro, com segmentos por runtimeTicks, e o encode comeca no
   StartTimeTicks da retomada. Por isso o hls.js precisa comecar
   no segundo da retomada: com startPosition -1 ele pedia o
   segmento 0, o video voltava ao comeco com o relogio dizendo
   retomada, e o encode na retomada morria sem consumidor. */
function attachHls(screen, video, url, startSeconds, onReady) {
  destroyHls(screen);
  screen.hlsRecoveries = 0;
  if (typeof window === "undefined" || !window.Hls ||
      !window.Hls.isSupported || !window.Hls.isSupported()) {
    video.src = url;
    try { video.load(); } catch (e) { }
    if (onReady) { onReady(); }
    return;
  }
  var hls = new window.Hls({
    enableWorker: false,
    lowLatencyMode: false,
    maxBufferLength: 30,
    maxMaxBufferLength: 60,
    backBufferLength: 30,
    startPosition: (typeof startSeconds === "number" &&
      isFinite(startSeconds) && startSeconds > 0) ? startSeconds : -1
  });
  screen.hls = hls;
  hls.on(window.Hls.Events.MANIFEST_PARSED, function () {
    if (screen.hls === hls && currentScreen() === screen && onReady) {
      onReady();
    }
  });
  hls.on(window.Hls.Events.ERROR, function (event, data) {
    if (!data || !data.fatal || screen.hls !== hls ||
        currentScreen() !== screen) { return; }
    api("POST", "/api/log", {
      event: "hls_error", item_id: screen.item.id,
      play_method: screen.stream ? screen.stream.playMethod : "",
      code: screen.hlsRecoveries,
      message: String(data.type || "") + "/" + String(data.details || ""),
      ready_state: video.readyState, network_state: video.networkState
    }, function () { });
    if (screen.hlsRecoveries >= 2) {
      clearBurnInWait(screen);
      screen.error = screen.burnInLoading || isBurnInSelection(screen) ?
        t("subtitle_failed", {
          label: trackLabel(screen.item.subtitleTracks, screen.subtitleIndex)
        }) : t("player_error");
      screen.paused = true;
      showOverlay(screen);
      rerenderKeepingFocus();
      return;
    }
    screen.hlsRecoveries++;
    if (data.type === window.Hls.ErrorTypes.NETWORK_ERROR) {
      try { hls.startLoad(); } catch (e2) { }
    } else if (data.type === window.Hls.ErrorTypes.MEDIA_ERROR) {
      try { hls.recoverMediaError(); } catch (e3) { }
    }
  });
  hls.loadSource(url);
  hls.attachMedia(video);
}
function startPlayback(screen, startSeconds) {
  /* Reinicio com o filme ja tocando, troca de faixa ou qualidade,
     respeita a pausa atual. A primeira abertura toca. */
  var burnIn = isBurnInSelection(screen);
  if (burnIn) { beginBurnInWait(screen); }
  else { clearBurnInWait(screen); }
  var keepPaused = !!(screen.stream && screen.paused && !burnIn);
  /* Sequencia anti corrida: renegociacao antiga que responde depois
     da nova e ignorada inteira, sem sobrescrever stream, posicao
     nem erro da nova. */
  screen.playbackSeq = (screen.playbackSeq || 0) + 1;
  var seq = screen.playbackSeq;
  screen.playbackLoading = true;
  var pickedTrack = subtitleTrackByIndex(screen.item, screen.subtitleIndex);
  api("POST", "/api/playback-info", {
    item_id: screen.item.id,
    /* Primeira reproducao ja manda o id do item normalizado, nao
       espera existir stream anterior. */
    media_source_id: (screen.stream && screen.stream.mediaSourceId) ||
      screen.mediaSourceId || screen.item.mediaSourceId || "",
    audio_index: screen.audioIndex,
    subtitle_index: screen.subtitleIndex,
    subtitle_codec: pickedTrack ? pickedTrack.codec || "" : "",
    quality: screen.quality,
    media_type: screen.item.type === "Audio" ? "audio" : "video",
    start_ticks: Math.floor((startSeconds || 0) * 10000000),
    caps: detectCaps()
  }, function (err, data) {
    if (currentScreen() !== screen || screen.playbackSeq !== seq) {
      return;
    }
    screen.playbackLoading = false;
    var source = data && data.media_sources && data.media_sources.length ?
      data.media_sources[0] : null;
    if (err || !source || !source.stream_url) {
      /* Falha de renegociacao ou URL nula: pausa e destroi o stream
         antigo, estado coerente e erro declarado, sem timeupdate
         do stream velho apagando o aviso. */
      clearBurnInWait(screen);
      destroyHls(screen);
      var oldVideo = playerVideo();
      if (oldVideo) { try { oldVideo.pause(); } catch (e0) { } }
      screen.stream = null;
      screen.paused = true;
      screen.error = t("player_error");
      showOverlay(screen);
      rerenderKeepingFocus();
      return;
    }
    var subtitleUrl = null, i;
    if (source.subtitles && screen.subtitleIndex !== null && screen.subtitleIndex >= 0) {
      for (i = 0; i < source.subtitles.length; i++) {
        if (source.subtitles[i].index === screen.subtitleIndex &&
            (source.subtitles[i].is_external ||
             source.subtitles[i].delivery_method === "External")) {
          subtitleUrl = source.subtitles[i].url;
        }
      }
    }
    /* HLS e timeline completa do filme, igual direct play: offset
       zero e busca dentro do player, mudando currentTime sem
       renegociar nem pedir encode novo. Transcode nao HLS, como o
       MP4 progressivo, comeca no StartTimeTicks e mantem offset e
       renegociacao na busca. */
    var hlsTimeline = isHlsUrl(source.stream_url);
    var fullTimeline = source.play_method === "DirectPlay" || hlsTimeline;
    data = {
      url: source.stream_url,
      playSessionId: data.play_session_id,
      mediaSourceId: source.id,
      playMethod: source.play_method || "DirectPlay",
      directPlay: source.play_method === "DirectPlay",
      isHls: hlsTimeline,
      durationSeconds: source.run_time_ticks ? source.run_time_ticks / 10000000 : 0,
      startSeconds: startSeconds || 0,
      burnIn: !!(source.burn_in || burnIn),
      positionOffsetSeconds: fullTimeline ? 0 : (startSeconds || 0),
      seekInPlayer: fullTimeline,
      subtitleUrl: subtitleUrl,
      subtitles: source.subtitles || []
    };
    screen.stream = data;
    screen.mediaSourceId = source.id || screen.mediaSourceId;
    screen.bufferedEnd = data.startSeconds || 0;
    screen.error = null;
    if (data.burnIn && data.playMethod === "DirectPlay") {
      /* Servidor não preparou queima: não toca sem legenda. */
      clearBurnInWait(screen);
      destroyHls(screen);
      var burnVideo = playerVideo();
      if (burnVideo) { try { burnVideo.pause(); } catch (e5) { } }
      screen.stream = null;
      screen.paused = true;
      screen.error = t("subtitle_failed", {
        label: trackLabel(screen.item.subtitleTracks, screen.subtitleIndex)
      });
      showOverlay(screen);
      rerenderKeepingFocus();
      return;
    }
    if (data.durationSeconds) { screen.duration = data.durationSeconds; }
    screen.position = data.startSeconds;
    rerenderKeepingFocus();
    screen.seekTarget = data.seekInPlayer ? screen.position : 0;
    var video = playerVideo();
    if (video && data.url) {
      var oldTracks = video.getElementsByTagName ?
        video.getElementsByTagName("track") : [];
      while (oldTracks.length) { video.removeChild(oldTracks[0]); }
      disableAllTextTracks(video);
      video.preload = "auto";
      var useHls = isHlsUrl(data.url);
      if (!useHls) {
        destroyHls(screen);
        video.src = data.url;
        if (data.burnIn) {
          try { video.load(); } catch (e4) { }
        }
      }
      if (data.subtitleUrl) {
        screen.subtitleAttaching = true;
        attachExternalSubtitle(screen, video, data.subtitleUrl,
          subtitleTrackByIndex(screen.item, screen.subtitleIndex),
          function (ok) {
            if (screen.playbackSeq !== seq) { return; }
            screen.subtitleAttaching = false;
            if (!ok && currentScreen() === screen) {
              /* Retomada automática uma vez com track novo. */
              screen.subtitleAttaching = true;
              attachExternalSubtitle(screen, video, data.subtitleUrl,
                subtitleTrackByIndex(screen.item, screen.subtitleIndex),
                function (ok2) {
                  if (screen.playbackSeq !== seq) { return; }
                  screen.subtitleAttaching = false;
                  if (!ok2 && currentScreen() === screen) {
                    toast(t("subtitle_failed", {
                      label: trackLabel(screen.item.subtitleTracks,
                        screen.subtitleIndex)
                    }));
                  }
                });
            }
          });
      }
      try { video.playbackRate = screen.speed || 1; } catch (e3) { }
      attachPlayerListeners(screen, video);
      setTimeout(function () {
        if (currentScreen() === screen && screen.playbackSeq === seq) {
          applySelectedSubtitle(screen, video);
        }
      }, 800);
      setTimeout(function () {
        if (currentScreen() === screen && screen.playbackSeq === seq) {
          applySelectedSubtitle(screen, video);
        }
      }, 2500);
      if (data.burnIn) {
        /* Stream novo, prova de avanco recomeca do ponto inicial
           desta espera, nunca do currentTime absoluto. */
        screen.burnInBasePosition = null;
        screen.burnInLastPosition = null;
        screen.burnInAdvanced = 0;
        screen.burnInStartedAt = Date.now();
        pollBurnInReady(screen);
      }
      var doPlay = function () {
        if (screen.playbackSeq !== seq || currentScreen() !== screen) {
          return;
        }
        if (keepPaused) {
          screen.paused = true;
          showOverlay(screen);
          return;
        }
        screen.paused = false;
        var playPromise = null;
        try { playPromise = video.play(); } catch (e2) { }
        if (playPromise && playPromise.catch) {
          playPromise.catch(function (playError) {
            if (screen.playbackSeq !== seq) { return; }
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
      };
      if (useHls) {
        attachHls(screen, video, data.url, data.startSeconds, doPlay);
      } else {
        doPlay();
      }
    } else {
      screen.paused = true;
      screen.error = t("player_error");
      showOverlay(screen);
      rerenderKeepingFocus();
      return;
    }
    reportProgress(screen, "start");
    if (screen.reportTimer) { clearInterval(screen.reportTimer); }
    screen.reportTimer = setInterval(function () {
      reportProgress(screen, "progress");
    }, 10000);
    if (!screen.burnInLoading) { scheduleOverlayHide(screen); }
  });
}
function stopPlayback(screen) {
  screen.playbackSeq = (screen.playbackSeq || 0) + 1;
  screen.playbackLoading = false;
  clearBurnInWait(screen);
  if (screen.syncTimer) { clearInterval(screen.syncTimer); screen.syncTimer = null; }
  if (screen.reportTimer) { clearInterval(screen.reportTimer); screen.reportTimer = null; }
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); screen.hideTimer = null; }
  reportProgress(screen, "stop");
  destroyHls(screen);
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
  var fill = document.getElementById("seek-fill");
  var knob = document.getElementById("seek-knob");
  var current = document.getElementById("seek-current");
  var buffered = document.getElementById("seek-buffered");
  var video = playerVideo();
  var offset = screen.stream ?
    screen.stream.positionOffsetSeconds || 0 : 0;
  if (video && video.buffered && video.buffered.length) {
    /* Barra so pinta o intervalo continuo do ponto atual. */
    screen.bufferedEnd = offset + (video.currentTime || 0) +
      bufferedAheadSeconds(video);
  }
  var fractions = seekBarFractions(screen.position, screen.seekPreview,
    screen.bufferedEnd || 0, screen.duration);
  if (buffered) { buffered.style.width = fractions.buffered * 100 + "%"; }
  if (fill) { fill.style.width = fractions.shown * 100 + "%"; }
  if (knob) { knob.style.left = fractions.shown * 100 + "%"; }
  if (current) { current.innerHTML = fmtTime(screen.position); }
}
function showOverlay(screen) {
  screen.overlayVisible = true;
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); screen.hideTimer = null; }
}
function hideOverlay(screen) {
  screen.focusBeforeHide = state.focusId;
  screen.overlayVisible = false;
  screen.seekPreview = null;
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); screen.hideTimer = null; }
  rerenderKeepingFocus();
}
function scheduleOverlayHide(screen) {
  if (screen.hideTimer) { clearTimeout(screen.hideTimer); }
  screen.hideTimer = setTimeout(function () {
    /* Interface não some com a barra focada nem com prévia de
       busca aberta: sumir no meio da busca era o defeito. */
    if (currentScreen() === screen && !screen.paused &&
        !screen.burnInLoading && !state.panel &&
        !activeSegment(screen) && state.focusId !== "player-seek" &&
        (screen.seekPreview === null || screen.seekPreview === undefined)) {
      hideOverlay(screen);
    }
  }, 5000);
}
function playerSeek(screen, delta) {
  var video = playerVideo();
  var target = Math.max(0, (screen.position || 0) + delta);
  if (screen.duration) { target = Math.min(target, screen.duration - 1); }
  screen.position = target;
  if (video && screen.stream && screen.stream.seekInPlayer) {
    /* HLS e direct play buscam no proprio player, sem playback-info
       novo e sem encode novo. seekTarget cobre busca antes do
       loadedmetadata do fallback nativo. */
    screen.seekTarget = target;
    try { video.currentTime = target - (screen.stream.positionOffsetSeconds || 0); }
    catch (e) { }
    if (video.readyState >= 1) { screen.seekTarget = 0; }
    updateSeekUi(screen);
    reportProgress(screen, "progress");
  } else {
    startPlayback(screen, target);
  }
  showOverlay(screen);
  scheduleOverlayHide(screen);
  syncNotify(screen, "seek");
}
/* Diagnóstico da reprodução com os dados que a tela já tem.
   Nunca entra URL de stream nem token, só método, formato,
   faixas escolhidas, posição e buffer. */
function diagnosticPanel(screen) {
  var item = screen.item;
  var method = screen.stream ? screen.stream.playMethod : "";
  var methodLabel = method === "DirectPlay" ? t("direct_play") :
    method === "Transcode" ? t("transcoding") : method;
  var video = playerVideo();
  var bufferAhead = video ? bufferedAheadSeconds(video) :
    Math.max(0, (screen.bufferedEnd || 0) - (screen.position || 0));
  var lines = [
    ["diagnostic_method", methodLabel],
    ["diagnostic_container",
      item.container ? String(item.container).toUpperCase() : ""],
    ["diagnostic_video", item.videoSummary || ""],
    ["diagnostic_audio", trackLabel(item.audioTracks, screen.audioIndex)],
    ["diagnostic_subtitle", screen.subtitleIndex === -1 ?
      t("subtitles_off") :
      trackLabel(item.subtitleTracks, screen.subtitleIndex)],
    ["diagnostic_position",
      fmtTime(screen.position) + " / " + fmtTime(screen.duration)],
    ["diagnostic_buffer", Math.round(bufferAhead) + " s"]
  ];
  openPanel({
    title: t("playback_diagnostic"),
    autofocusId: "panel-close",
    bodyHtml: function () {
      var html = "", i;
      for (i = 0; i < lines.length; i++) {
        if (!lines[i][1] || lines[i][1] === "-") { continue; }
        html += "<div class='diagnostic-row'><span class='diagnostic-key'>" +
          esc(t(lines[i][0])) + "</span><span class='diagnostic-value'>" +
          esc(lines[i][1]) + "</span></div>";
      }
      return html;
    }
  });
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
    options.push({ id: tracks[i].index,
      label: kind === "subtitles" ?
        subtitleOptionLabel(screen, tracks[i]) : tracks[i].label });
  }
  if (kind === "subtitles") {
    options.push({ id: "refresh-subtitles",
      label: t("subtitle_refresh_files") });
  }
  optionsPanel(
    t(kind === "audio" ? "select_audio" : "select_subtitles"),
    options,
    kind === "audio" ? screen.audioIndex : screen.subtitleIndex,
    function (picked) {
      if (kind === "audio") {
        screen.audioIndex = picked.id;
        startPlayback(screen, screen.position);
      } else if (picked.id === "refresh-subtitles") {
        refreshSubtitleTracks(screen);
      } else {
        switchSubtitle(screen, picked.id);
      }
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
      html += settingRow("autoplay-next", "autoplay_next",
        "autoplay_next_hint", t(state.autoplayNext ? "on" : "off"), false);
      html += settingRow("export-settings", "export_settings",
        "export_settings_hint", "", false);
      html += settingRow("subtitle-size", "subtitle_size",
        "subtitle_style_hint", state.subtitlePrefs.size_percent + "%", false);
      html += settingRow("subtitle-color", "subtitle_color",
        "subtitle_style_hint",
        t("subtitle_color_" + state.subtitlePrefs.color), false);
      html += settingRow("subtitle-delay", "subtitle_delay",
        "subtitle_style_hint",
        t("delay_value", { ms: state.subtitlePrefs.delay_ms }), false);
      html += settingRow("sessions-syncplay", "sessions_syncplay",
        "sessions_syncplay_hint",
        state.syncPlay ? t("syncplay_in_group", {
          name: state.syncPlay.groupName || ""
        }) : "", false);
      html += settingRow("chromecast", "chromecast", "chromecast_hint",
        "", false);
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
  if (id === "autoplay-next") {
    state.autoplayNext = !state.autoplayNext;
    savePrefs();
    rerenderKeepingFocus();
    return;
  }
  if (id === "export-settings") {
    api("GET", "/api/prefs/export", null, function (err, data) {
      if (err || !data) { toast(t("error_generic")); return; }
      var text = typeof data === "string" ? data :
        JSON.stringify(data, null, 2);
      toast(t("export_done"));
      openPanel({
        title: t("export_settings"),
        autofocusId: "panel-close",
        bodyHtml: function () {
          return "<div class='muted' style='font-size:25px;line-height:1.45;margin-bottom:20px'>" +
            esc(t("export_settings_hint")) + "</div>" +
            "<pre class='export-json'>" + esc(text) + "</pre>";
        }
      });
    });
    return;
  }
  if (id === "subtitle-size") {
    pickSubtitleStyle("size", function () { rerenderKeepingFocus(); });
    return;
  }
  if (id === "subtitle-color") {
    pickSubtitleStyle("color", function () { rerenderKeepingFocus(); });
    return;
  }
  if (id === "subtitle-delay") {
    pickSubtitleStyle("delay", function () { rerenderKeepingFocus(); });
    return;
  }
  if (id === "sessions-syncplay") {
    pushScreen(sessionsScreen());
    return;
  }
  if (id === "chromecast") {
    openPanel({
      title: t("chromecast"),
      autofocusId: "panel-close",
      bodyHtml: function () {
        return "<div style='font-size:28px;line-height:1.5'>" +
          esc(t("chromecast_hint")) + "</div>";
      }
    });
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
  if (section === "libraries") { return librariesScreen(); }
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
    openItemById(el.getAttribute("data-item-id"),
      el.getAttribute("data-item-type"));
    return;
  }
  if ((action === "library-sort" || action === "library-filter") &&
      (screen.name === "movies" || screen.name === "shows")) {
    if (action === "library-sort") {
      state.librarySort = (state.librarySort + 1) % 5;
    } else {
      state.libraryFilter = (state.libraryFilter + 1) % 5;
    }
    screen.focusIndex = 0;
    applyLibraryView(screen);
    savePrefs();
    rerenderKeepingFocus();
    return;
  }
  if (action === "open-browse") {
    pushScreen(browseScreen(el.getAttribute("data-kind"), null, ""));
    return;
  }
  if (action === "browse-open" && screen.name === "browse") {
    openItem(screen.items[parseInt(el.getAttribute("data-index"), 10)]);
    return;
  }
  if (action === "browse-more" && screen.name === "browse") {
    loadBrowse(screen, screen.items.length);
    return;
  }
  if (action === "photo-back") { goBack(); return; }
  if (action === "syncplay-create") {
    syncPlayCreate(screen.name === "player" ? screen.item : null,
      screen.name === "player" ? screen.position : 0, function () {
        rerenderKeepingFocus();
      });
    return;
  }
  if (action === "syncplay-leave") {
    syncPlayLeave(function () { rerenderKeepingFocus(); });
    return;
  }
  if (action === "syncplay-join" && screen.name === "sessions") {
    syncPlayJoin(screen.groups[parseInt(el.getAttribute("data-index"), 10)],
      function () { rerenderKeepingFocus(); });
    return;
  }
  if (action === "panel-close") { closePanel(); return; }
  if (action === "subtitle-style-pick") {
    if (state.panel && state.panel.onPickKind) {
      state.panel.onPickKind(el.getAttribute("data-kind"));
    }
    return;
  }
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
        if (video.paused) {
          video.play();
          syncNotify(screen, "unpause");
        } else {
          video.pause();
          syncNotify(screen, "pause");
        }
      } else if (!screen.playbackLoading) {
        /* Play sem stream, depois de falha ou URL nula, tenta a
           reproducao de novo na posicao atual. */
        screen.error = null;
        startPlayback(screen, screen.position);
      }
      return;
    }
    if (action === "seek") {
      playerSeek(screen, parseInt(el.getAttribute("data-delta"), 10));
      return;
    }
    if (action === "burnin-close") {
      clearBurnInWait(screen);
      goBack();
      return;
    }
    if (action === "player-back") { goBack(); return; }
    if (action === "player-speed") { playerPick(screen, "speed"); return; }
    if (action === "player-audio") { playerPick(screen, "audio"); return; }
    if (action === "player-subtitles") { playerPick(screen, "subtitles"); return; }
    if (action === "player-quality") { playerPick(screen, "quality"); return; }
    if (action === "player-subtitle-style") {
      subtitleStylePanel(screen);
      return;
    }
    if (action === "player-syncplay") { syncPlayPanel(screen); return; }
    if (action === "player-diagnostic") { diagnosticPanel(screen); return; }
    if (action === "skip-segment") {
      var segment = activeSegment(screen);
      if (segment) {
        screen.segmentDismissed[segment.type + segment.start_seconds] = true;
        screen.activeSegmentType = null;
        playerSeek(screen, segment.end_seconds - screen.position);
        rerenderKeepingFocus();
        restoreFocus("player-toggle");
      }
      return;
    }
    if (action === "seek-track") {
      if (screen.seekPreview !== null &&
          screen.seekPreview !== undefined) {
        var target = screen.seekPreview;
        screen.seekPreview = null;
        screen.seekRepeats = 0;
        playerSeek(screen, target - screen.position);
        rerenderKeepingFocus();
        restoreFocus("player-seek");
      }
      return;
    }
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
      /* Primeira seta acorda a interface e já move: acordar sem
         mover obrigava a apertar duas vezes para qualquer coisa. */
      showOverlay(screen);
      rerenderKeepingFocus();
      restoreFocus(screen.focusBeforeHide || "player-toggle");
    }
    var focused = focusedEl();
    if (!state.panel && screen && screen.name === "player" &&
        focused && focused.getAttribute("data-focus-id") === "player-seek" &&
        (dir === "left" || dir === "right")) {
      var base = screen.seekPreview !== null &&
        screen.seekPreview !== undefined ?
        screen.seekPreview : screen.position;
      var now = Date.now();
      if (screen.seekRepeatDir === dir &&
          now - (screen.seekRepeatAt || 0) < 700) {
        screen.seekRepeats = (screen.seekRepeats || 0) + 1;
      } else {
        screen.seekRepeats = 0;
      }
      screen.seekRepeatDir = dir;
      screen.seekRepeatAt = now;
      var step = seekStepSeconds(screen.duration, screen.seekRepeats);
      screen.seekPreview = Math.max(0, Math.min(
        Math.max(0, (screen.duration || 0) - 1),
        base + (dir === "right" ? step : -step)));
      showOverlay(screen);
      rerenderKeepingFocus();
      restoreFocus("player-seek");
      scheduleOverlayHide(screen);
      return;
    }
    if (!state.panel && screen &&
        (screen.name === "movies" || screen.name === "shows") &&
        focused && focused.getAttribute("data-grid-index") !== null) {
      if (gridMove(screen, dir)) { return; }
    }
    var beforeFocus = focused ? focused.getAttribute("data-focus-id") : null;
    moveFocus(dir);
    if (screen && screen.name === "player") {
      var afterEl = focusedEl();
      var afterFocus = afterEl ? afterEl.getAttribute("data-focus-id") : null;
      if (beforeFocus === "player-seek" || afterFocus === "player-seek") {
        if (afterFocus !== "player-seek") { screen.seekPreview = null; }
        rerenderKeepingFocus();
        restoreFocus(afterFocus);
      }
      scheduleOverlayHide(screen);
    }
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
    /* Voltar segue a pilha de backKey e nunca abre o menu Home do
       sistema. Relato dele na TV em 2026-12-24: a tecla chegava ao
       sistema e abria o Home. */
    event.preventDefault();
    if (event.stopPropagation) { event.stopPropagation(); }
    backKey();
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
function seekFractionFromPointer(el, event) {
  var rect = el.getBoundingClientRect();
  if (!rect.width) { return null; }
  var fraction = (event.clientX - rect.left) / rect.width;
  return Math.max(0, Math.min(1, fraction));
}
document.addEventListener("click", function (event) {
  var el = event.target;
  while (el && el !== document) {
    if (el.className && String(el.className).indexOf("focusable") >= 0) {
      setFocus(el);
      var screen = currentScreen();
      if (screen && screen.name === "player" &&
          el.getAttribute("data-focus-id") === "player-seek" &&
          event.clientX !== undefined) {
        /* Clique do ponteiro busca no ponto clicado, não só
           confirma a prévia das setas. */
        var fraction = seekFractionFromPointer(el, event);
        if (fraction !== null && screen.duration > 0) {
          screen.seekPreview = null;
          screen.seekRepeats = 0;
          playerSeek(screen, fraction * screen.duration - screen.position);
          rerenderKeepingFocus();
          restoreFocus("player-seek");
          return;
        }
      }
      handleAction(el);
      return;
    }
    el = el.parentNode;
  }
}, false);
/* Ponteiro da TV foca no hover igual ao controle: passar sobre um
   controle mostra o foco nele, e sobre a barra mostra a prévia no
   ponto. Só movimento de verdade conta, para não brigar com as
   setas quando o ponteiro está parado. */
var lastPointerX = null, lastPointerY = null;
document.addEventListener("mousemove", function (event) {
  if (event.clientX === lastPointerX && event.clientY === lastPointerY) {
    return;
  }
  lastPointerX = event.clientX;
  lastPointerY = event.clientY;
  var el = event.target;
  while (el && el !== document) {
    if (el.className && String(el.className).indexOf("focusable") >= 0) {
      var screen = currentScreen();
      if (screen && screen.name === "player" && !state.panel) {
        if (!screen.overlayVisible) {
          showOverlay(screen);
          rerenderKeepingFocus();
          el = document.querySelector(
            "[data-focus-id='" + el.getAttribute("data-focus-id") + "']") || el;
        }
        setFocus(el);
        if (el.getAttribute("data-focus-id") === "player-seek" &&
            screen.duration > 0) {
          var fraction = seekFractionFromPointer(el, event);
          if (fraction !== null) {
            screen.seekPreview = fraction * screen.duration;
            rerenderKeepingFocus();
            restoreFocus("player-seek");
          }
        }
        scheduleOverlayHide(screen);
      } else if (!state.panel) {
        setFocus(el);
      }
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
  try {
    var savedSubtitle = storageGet("rustfin.subtitlePrefs");
    if (savedSubtitle) { state.subtitlePrefs = JSON.parse(savedSubtitle); }
    var savedSync = storageGet("rustfin.syncPlay");
    if (savedSync) { state.syncPlay = JSON.parse(savedSync); }
  } catch (e) { }
  applySubtitleStyle();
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
    if (screenParam === "libraries") { replaceStack(librariesScreen()); return; }
    if (screenParam === "music" || screenParam === "photos" ||
        screenParam === "collections" || screenParam === "playlists") {
      replaceStack(browseScreen(screenParam, null, ""));
      return;
    }
    if (screenParam === "sessions") { replaceStack(sessionsScreen()); return; }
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
