//! Três idiomas desde o nascimento: português, inglês e espanhol.
//! A tabela é a fonte única das chaves; o teste de paridade garante que
//! nenhuma chave existe num idioma e falta em outro.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Pt,
    En,
    Es,
}

impl Lang {
    /// Idioma do sistema fora dos três cai em inglês.
    pub fn from_system(code: &str) -> Lang {
        let base = code
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match base.as_str() {
            "pt" => Lang::Pt,
            "es" => Lang::Es,
            _ => Lang::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Pt => "pt",
            Lang::En => "en",
            Lang::Es => "es",
        }
    }
}

/// Chave, português, inglês, espanhol.
pub const TABLE: &[(&str, &str, &str, &str)] = &[
    ("app_name", "RustFin", "RustFin", "RustFin"),
    ("home", "Início", "Home", "Inicio"),
    ("favorites", "Favoritos", "Favorites", "Favoritos"),
    ("library", "Biblioteca", "Library", "Biblioteca"),
    ("search", "Busca", "Search", "Buscar"),
    ("settings", "Ajustes", "Settings", "Ajustes"),
    ("my_media", "Minhas mídias", "My Media", "Mis medios"),
    (
        "continue_watching",
        "Continuar assistindo",
        "Continue Watching",
        "Seguir viendo",
    ),
    (
        "next_up",
        "Próximos episódios",
        "Next Up",
        "Siguientes episodios",
    ),
    (
        "recently_added",
        "Adicionados recentemente",
        "Recently Added",
        "Añadidos recientemente",
    ),
    ("movies", "Filmes", "Movies", "Películas"),
    ("shows", "Séries", "Shows", "Series"),
    ("collections", "Coleções", "Collections", "Colecciones"),
    (
        "items_count",
        "{count} itens",
        "{count} items",
        "{count} elementos",
    ),
    (
        "minutes_left",
        "Faltam {minutes} min",
        "{minutes} min left",
        "Quedan {minutes} min",
    ),
    ("play", "Reproduzir", "Play", "Reproducir"),
    ("resume", "Continuar", "Resume", "Continuar"),
    ("details", "Detalhes", "Details", "Detalles"),
    ("audio", "Áudio", "Audio", "Audio"),
    ("subtitles", "Legendas", "Subtitles", "Subtítulos"),
    ("quality", "Qualidade", "Quality", "Calidad"),
    ("speed", "Velocidade", "Speed", "Velocidad"),
    (
        "fullscreen",
        "Tela cheia",
        "Fullscreen",
        "Pantalla completa",
    ),
    ("close", "Fechar", "Close", "Cerrar"),
    ("back", "Voltar", "Back", "Atrás"),
    (
        "connect_server",
        "Conectar ao servidor",
        "Connect to server",
        "Conectar al servidor",
    ),
    (
        "server_address",
        "Endereço do servidor",
        "Server address",
        "Dirección del servidor",
    ),
    ("username", "Usuário", "Username", "Usuario"),
    ("password", "Senha", "Password", "Contraseña"),
    ("sign_in", "Entrar", "Sign in", "Iniciar sesión"),
    (
        "quick_connect",
        "Conexão rápida",
        "Quick Connect",
        "Conexión rápida",
    ),
    ("sign_out", "Sair", "Sign out", "Cerrar sesión"),
    ("sort_by", "Ordenar por", "Sort by", "Ordenar por"),
    ("filter", "Filtrar", "Filter", "Filtrar"),
    ("language", "Idioma", "Language", "Idioma"),
    ("language_system", "Sistema", "System", "Sistema"),
    (
        "update_available",
        "Versão nova disponível",
        "New version available",
        "Nueva versión disponible",
    ),
    ("download", "Baixar", "Download", "Descargar"),
    ("retry", "Tentar de novo", "Retry", "Reintentar"),
    (
        "error_details",
        "Não foi possível carregar os detalhes",
        "Could not load the details",
        "No se pudieron cargar los detalles",
    ),
    (
        "error_network",
        "Sem resposta do servidor",
        "No response from the server",
        "Sin respuesta del servidor",
    ),
    (
        "error_startup",
        "A abertura anterior parou em: {stage}",
        "The previous launch stopped at: {stage}",
        "La apertura anterior se detuvo en: {stage}",
    ),
    (
        "error_login",
        "Usuário ou senha incorretos",
        "Wrong username or password",
        "Usuario o contraseña incorrectos",
    ),
    (
        "server_hint",
        "Exemplo: 192.168.0.10:8097",
        "Example: 192.168.0.10:8097",
        "Ejemplo: 192.168.0.10:8097",
    ),
    ("connecting", "Conectando", "Connecting", "Conectando"),
    ("loading", "Carregando", "Loading", "Cargando"),
    (
        "quick_code_hint",
        "Digite este código no servidor para autorizar",
        "Enter this code on the server to authorize",
        "Escribe este código en el servidor para autorizar",
    ),
    (
        "error_server",
        "Servidor não encontrado neste endereço",
        "Server not found at this address",
        "Servidor no encontrado en esta dirección",
    ),
    (
        "error_fill",
        "Preencha endereço, usuário e senha",
        "Fill in address, username and password",
        "Completa dirección, usuario y contraseña",
    ),
    (
        "connected_as",
        "Conectado como {user}",
        "Signed in as {user}",
        "Sesión iniciada como {user}",
    ),
    (
        "search_hint",
        "Filmes e séries",
        "Movies and shows",
        "Películas y series",
    ),
    (
        "no_results",
        "Nada encontrado",
        "Nothing found",
        "Nada encontrado",
    ),
    ("version", "Versão", "Version", "Versión"),
    ("port", "Porta", "Port", "Puerto"),
    (
        "available_servers",
        "Servidores disponíveis",
        "Available servers",
        "Servidores disponibles",
    ),
    (
        "searching_servers",
        "Procurando na rede local",
        "Searching the local network",
        "Buscando en la red local",
    ),
    (
        "no_servers_found",
        "Nenhum servidor achado na rede local",
        "No server found on the local network",
        "Ningún servidor en la red local",
    ),
    ("remembered", "Lembrado", "Remembered", "Recordado"),
    (
        "on_network",
        "Na rede local",
        "On local network",
        "En la red local",
    ),
    (
        "auto_connect",
        "Conectar automaticamente",
        "Connect automatically",
        "Conectar automáticamente",
    ),
    (
        "auto_connect_hint",
        "Ao abrir, entra direto no último servidor",
        "On launch, sign in to the last server",
        "Al abrir, entra directo al último servidor",
    ),
    ("watch", "Assistir", "Watch", "Ver"),
    ("favorite", "Favorito", "Favorite", "Favorito"),
    ("watched", "Assistido", "Watched", "Visto"),
    ("more", "Mais", "More", "Más"),
    (
        "cast",
        "Elenco e equipe",
        "Cast and crew",
        "Reparto y equipo",
    ),
    ("episodes", "Episódios", "Episodes", "Episodios"),
    ("seasons", "Temporadas", "Seasons", "Temporadas"),
    (
        "season",
        "Temporada {count}",
        "Season {count}",
        "Temporada {count}",
    ),
    (
        "rating",
        "Nota {rating}",
        "Rating {rating}",
        "Nota {rating}",
    ),
    ("subtitle_none", "Desligada", "Off", "Desactivados"),
    ("quality_auto", "Automática", "Auto", "Automática"),
    ("quality_original", "Original", "Original", "Original"),
    (
        "direct_play",
        "Reprodução direta",
        "Direct play",
        "Reproducción directa",
    ),
    (
        "error_home",
        "Não foi possível carregar a biblioteca",
        "Could not load the library",
        "No se pudo cargar la biblioteca",
    ),
    (
        "empty_home",
        "Nada por aqui ainda",
        "Nothing here yet",
        "Nada por aquí todavía",
    ),
    (
        "error_playback",
        "Não foi possível reproduzir",
        "Could not play this title",
        "No se pudo reproducir",
    ),
    ("pause", "Pausar", "Pause", "Pausar"),
    (
        "server_address_hint",
        "Exemplo: 192.168.0.10",
        "Example: 192.168.0.10",
        "Ejemplo: 192.168.0.10",
    ),
    ("cancel", "Cancelar", "Cancel", "Cancelar"),
    (
        "connecting_to",
        "Conectando em {address}",
        "Connecting to {address}",
        "Conectando a {address}",
    ),
    (
        "error_no_address",
        "Nenhum endereço respondeu: {address}",
        "No address responded: {address}",
        "Ninguna dirección respondió: {address}",
    ),
    (
        "error_auto_connect",
        "Não foi possível conectar automaticamente",
        "Could not connect automatically",
        "No se pudo conectar automáticamente",
    ),
    ("downloads", "Downloads", "Downloads", "Descargas"),
    (
        "download_offline",
        "Baixar para assistir offline",
        "Download to watch offline",
        "Descargar para ver sin conexión",
    ),
    ("downloading", "Baixando", "Downloading", "Descargando"),
    ("paused", "Pausado", "Paused", "Pausado"),
    ("pause_download", "Pausar", "Pause", "Pausar"),
    ("resume_download", "Retomar", "Resume", "Reanudar"),
    (
        "delete_download",
        "Apagar download",
        "Delete download",
        "Borrar descarga",
    ),
    ("downloaded", "Baixado", "Downloaded", "Descargado"),
    (
        "download_failed",
        "Download falhou",
        "Download failed",
        "La descarga falló",
    ),
    (
        "no_downloads",
        "Nenhum download ainda",
        "No downloads yet",
        "Sin descargas todavía",
    ),
    (
        "no_downloads_hint",
        "Baixe um filme ou episódio nos detalhes para assistir sem rede",
        "Download a movie or episode from its details to watch offline",
        "Descarga una película o episodio desde los detalles para ver sin conexión",
    ),
    ("profiles", "Perfis", "Profiles", "Perfiles"),
    (
        "add_profile",
        "Adicionar perfil",
        "Add profile",
        "Añadir perfil",
    ),
    (
        "switch_profile",
        "Trocar de perfil",
        "Switch profile",
        "Cambiar de perfil",
    ),
    ("appearance", "Aparência", "Appearance", "Apariencia"),
    ("theme_dark", "Escuro", "Dark", "Oscuro"),
    ("theme_light", "Claro", "Light", "Claro"),
    ("theme_oled", "OLED", "OLED", "OLED"),
    ("playback", "Reprodução", "Playback", "Reproducción"),
    (
        "default_quality",
        "Qualidade padrão",
        "Default quality",
        "Calidad predeterminada",
    ),
    (
        "default_audio",
        "Áudio padrão",
        "Default audio",
        "Audio predeterminado",
    ),
    (
        "default_subtitles",
        "Legenda padrão",
        "Default subtitles",
        "Subtítulos predeterminados",
    ),
    (
        "lang_default",
        "Padrão do servidor",
        "Server default",
        "Predeterminado del servidor",
    ),
    (
        "check_updates",
        "Verificar atualizações",
        "Check for updates",
        "Buscar actualizaciones",
    ),
    (
        "up_to_date",
        "Você já está na versão mais nova",
        "You are on the latest version",
        "Ya tienes la versión más reciente",
    ),
    (
        "store_updates",
        "Atualizações vêm da Microsoft Store",
        "Updates come from the Microsoft Store",
        "Las actualizaciones vienen de Microsoft Store",
    ),
    (
        "open_store_updates",
        "Abrir atualizações da Microsoft Store",
        "Open Microsoft Store updates",
        "Abrir actualizaciones de Microsoft Store",
    ),
    (
        "update_failed",
        "Não foi possível verificar atualizações",
        "Could not check for updates",
        "No se pudieron buscar actualizaciones",
    ),
    (
        "downloading_update",
        "Baixando atualização",
        "Downloading update",
        "Descargando actualización",
    ),
    (
        "install_update",
        "Instalar atualização",
        "Install update",
        "Instalar actualización",
    ),
    ("server", "Servidor", "Server", "Servidor"),
    ("searching", "Pesquisando", "Searching", "Buscando"),
    (
        "offline_playback",
        "Assistindo offline",
        "Watching offline",
        "Viendo sin conexión",
    ),
    (
        "demo_mode",
        "Modo demonstração",
        "Demo mode",
        "Modo demostración",
    ),
    (
        "exit_demo",
        "Sair da demonstração",
        "Exit demo",
        "Salir de la demostración",
    ),
    (
        "demo_hint",
        "Dados de exemplo, sem servidor",
        "Sample data, no server",
        "Datos de ejemplo, sin servidor",
    ),
    (
        "mpv_missing",
        "Player libmpv não encontrado",
        "libmpv player not found",
        "Reproductor libmpv no encontrado",
    ),
    (
        "mpv_missing_hint",
        "Instale o mpv ou coloque a biblioteca libmpv ao lado do RustFin e tente de novo",
        "Install mpv or place the libmpv library next to RustFin and retry",
        "Instala mpv o coloca la biblioteca libmpv junto a RustFin y reinténtalo",
    ),
    (
        "open_app",
        "Abrir o RustFin",
        "Open RustFin",
        "Abrir RustFin",
    ),
    (
        "quit_app",
        "Sair do RustFin",
        "Quit RustFin",
        "Salir de RustFin",
    ),
    (
        "empty_library",
        "Nenhum título nesta biblioteca",
        "No titles in this library",
        "Ningún título en esta biblioteca",
    ),
    (
        "empty_favorites",
        "Nenhum favorito ainda",
        "No favorites yet",
        "Sin favoritos todavía",
    ),
    (
        "add_favorite",
        "Adicionar aos favoritos",
        "Add to favorites",
        "Añadir a favoritos",
    ),
    (
        "remove_favorite",
        "Remover dos favoritos",
        "Remove from favorites",
        "Quitar de favoritos",
    ),
    (
        "mark_watched",
        "Marcar como assistido",
        "Mark as watched",
        "Marcar como visto",
    ),
    (
        "mark_unwatched",
        "Marcar como não assistido",
        "Mark as unwatched",
        "Marcar como no visto",
    ),
    (
        "play_from_start",
        "Assistir do início",
        "Play from start",
        "Ver desde el inicio",
    ),
    (
        "buffering",
        "Carregando vídeo",
        "Buffering",
        "Cargando vídeo",
    ),
    ("mute", "Mudo", "Mute", "Silencio"),
    (
        "update_no_asset",
        "A versão nova não traz pacote para este sistema ainda",
        "The new version has no package for this system yet",
        "La versión nueva aún no trae paquete para este sistema",
    ),
    (
        "update_ready",
        "Atualização baixada e aberta",
        "Update downloaded and opened",
        "Actualización descargada y abierta",
    ),
    (
        "current_profile",
        "Perfil atual",
        "Current profile",
        "Perfil actual",
    ),
    (
        "change_server",
        "Trocar de servidor",
        "Change server",
        "Cambiar de servidor",
    ),
    (
        "cancel_download",
        "Cancelar download",
        "Cancel download",
        "Cancelar descarga",
    ),
    (
        "file_missing",
        "Arquivo baixado não encontrado",
        "Downloaded file not found",
        "Archivo descargado no encontrado",
    ),
    (
        "quick_connect_waiting",
        "Aguardando autorização no servidor",
        "Waiting for authorization on the server",
        "Esperando autorización en el servidor",
    ),
    ("host", "Servidor", "Host", "Servidor"),
    (
        "all_titles",
        "Todos os títulos",
        "All titles",
        "Todos los títulos",
    ),
    (
        "episode_label",
        "Episódio {count}",
        "Episode {count}",
        "Episodio {count}",
    ),
    (
        "close_to_tray",
        "Fechar para a bandeja",
        "Close to tray",
        "Cerrar a la bandeja",
    ),
    ("subtitle_track", "Legenda", "Subtitle", "Subtítulo"),
    (
        "subtitle_applied",
        "Legenda aplicada: {label}",
        "Subtitles applied: {label}",
        "Subtítulos aplicados: {label}",
    ),
    (
        "subtitle_failed",
        "Não foi possível carregar a legenda: {label}",
        "Could not load subtitles: {label}",
        "No se pudieron cargar los subtítulos: {label}",
    ),
    (
        "subtitle_burnin_wait",
        "Legenda queimada no servidor (Encode), pode demorar: {label}",
        "Burned in by the server (Encode), this can take a while: {label}",
        "Quemados en el servidor (Encode), puede tardar: {label}",
    ),
    (
        "subtitle_burnin_progress",
        "{ahead}s codificados à frente de 2s, esperando há {seconds}s",
        "{ahead}s encoded ahead of 2s, waiting for {seconds}s",
        "{ahead}s codificados por delante de 2s, esperando hace {seconds}s",
    ),
    (
        "subtitle_burnin_loading",
        "Queimando legenda no servidor, o filme já começa.",
        "Burning subtitles on the server, the movie is starting.",
        "Quemando subtítulos en el servidor, la película ya empieza.",
    ),
    (
        "seek_preview",
        "Posição do vídeo",
        "Video position",
        "Posición del video",
    ),
    (
        "no_tracks",
        "Nenhuma faixa disponível",
        "No tracks available",
        "Sin pistas disponibles",
    ),
    (
        "skip_intro",
        "Pular abertura",
        "Skip intro",
        "Saltar introducción",
    ),
    (
        "skip_credits",
        "Pular créditos",
        "Skip credits",
        "Saltar créditos",
    ),
    (
        "skip_recap",
        "Pular recapitulação",
        "Skip recap",
        "Saltar resumen",
    ),
    ("intro", "Abertura", "Intro", "Introducción"),
    ("credits", "Créditos", "Credits", "Créditos"),
    ("recap", "Recapitulação", "Recap", "Resumen"),
    ("music", "Música", "Music", "Música"),
    ("albums", "Álbuns", "Albums", "Álbumes"),
    ("artists", "Artistas", "Artists", "Artistas"),
    ("songs", "Músicas", "Songs", "Canciones"),
    ("photos", "Fotos", "Photos", "Fotos"),
    (
        "photo_albums",
        "Álbuns de fotos",
        "Photo albums",
        "Álbumes de fotos",
    ),
    (
        "playlists",
        "Playlists",
        "Playlists",
        "Listas de reproducción",
    ),
    ("playlist", "Playlist", "Playlist", "Lista de reproducción"),
    ("queue", "Fila", "Queue", "Cola"),
    ("shuffle", "Aleatório", "Shuffle", "Aleatorio"),
    ("repeat", "Repetir", "Repeat", "Repetir"),
    ("repeat_one", "Repetir uma", "Repeat one", "Repetir una"),
    ("repeat_all", "Repetir tudo", "Repeat all", "Repetir todo"),
    ("repeat_off", "Não repetir", "Repeat off", "No repetir"),
    (
        "now_playing",
        "Tocando agora",
        "Now playing",
        "Reproduciendo ahora",
    ),
    (
        "next_track",
        "Próxima faixa",
        "Next track",
        "Siguiente pista",
    ),
    (
        "previous_track",
        "Faixa anterior",
        "Previous track",
        "Pista anterior",
    ),
    (
        "instant_mix",
        "Mistura instantânea",
        "Instant mix",
        "Mezcla instantánea",
    ),
    (
        "play_shuffled",
        "Tocar aleatório",
        "Play shuffled",
        "Reproducir aleatorio",
    ),
    (
        "add_to_queue",
        "Adicionar à fila",
        "Add to queue",
        "Añadir a la cola",
    ),
    (
        "remote_subtitles",
        "Legendas remotas",
        "Remote subtitles",
        "Subtítulos remotos",
    ),
    (
        "search_remote_subtitles",
        "Buscar legendas",
        "Search subtitles",
        "Buscar subtítulos",
    ),
    (
        "download_subtitle",
        "Baixar legenda",
        "Download subtitle",
        "Descargar subtítulo",
    ),
    (
        "subtitle_downloaded",
        "Legenda baixada",
        "Subtitle downloaded",
        "Subtítulo descargado",
    ),
    (
        "no_remote_subtitles",
        "Nenhuma legenda encontrada",
        "No subtitles found",
        "Ningún subtítulo encontrado",
    ),
    ("remote_sessions", "Aparelhos", "Devices", "Dispositivos"),
    (
        "remote_control",
        "Controle remoto",
        "Remote control",
        "Control remoto",
    ),
    (
        "play_on_device",
        "Tocar em outro aparelho",
        "Play on another device",
        "Reproducir en otro dispositivo",
    ),
    ("syncplay", "SyncPlay", "SyncPlay", "SyncPlay"),
    (
        "syncplay_groups",
        "Grupos do SyncPlay",
        "SyncPlay groups",
        "Grupos de SyncPlay",
    ),
    ("create_group", "Criar grupo", "Create group", "Crear grupo"),
    (
        "join_group",
        "Entrar no grupo",
        "Join group",
        "Unirse al grupo",
    ),
    (
        "leave_group",
        "Sair do grupo",
        "Leave group",
        "Salir del grupo",
    ),
    (
        "group_name",
        "Nome do grupo",
        "Group name",
        "Nombre del grupo",
    ),
    (
        "participants",
        "Participantes",
        "Participants",
        "Participantes",
    ),
    (
        "participants_count",
        "{count} participantes",
        "{count} participants",
        "{count} participantes",
    ),
    (
        "syncplay_waiting",
        "Aguardando o grupo",
        "Waiting for the group",
        "Esperando al grupo",
    ),
    (
        "no_syncplay_groups",
        "Nenhum grupo ainda",
        "No groups yet",
        "Ningún grupo todavía",
    ),
    ("volume", "Volume", "Volume", "Volumen"),
    (
        "autoplay_next",
        "Próximo episódio automático",
        "Autoplay next episode",
        "Siguiente episodio automático",
    ),
    ("sort_name", "Nome", "Name", "Nombre"),
    ("sort_year", "Ano", "Year", "Año"),
    ("sort_rating", "Nota", "Rating", "Nota"),
    ("sort_added", "Adicionados", "Recently added", "Añadidos"),
    ("sort_duration", "Duração", "Duration", "Duración"),
    ("filter_all", "Tudo", "All", "Todo"),
    (
        "filter_unwatched",
        "Não assistidos",
        "Unwatched",
        "No vistos",
    ),
    (
        "similar_titles",
        "Títulos parecidos",
        "Similar titles",
        "Títulos parecidos",
    ),
    (
        "next_episode",
        "Próximo episódio",
        "Next episode",
        "Siguiente episodio",
    ),
    (
        "playback_diagnostic",
        "Diagnóstico de reprodução",
        "Playback diagnostic",
        "Diagnóstico de reproducción",
    ),
    ("diagnostic_method", "Método", "Method", "Método"),
    ("diagnostic_container", "Formato", "Container", "Formato"),
    ("diagnostic_video", "Vídeo", "Video", "Vídeo"),
    ("diagnostic_audio", "Áudio", "Audio", "Audio"),
    ("diagnostic_subtitle", "Legenda", "Subtitle", "Subtítulo"),
    ("diagnostic_position", "Posição", "Position", "Posición"),
    (
        "diagnostic_buffer",
        "Buffer à frente",
        "Buffer ahead",
        "Búfer por delante",
    ),
    (
        "export_settings",
        "Exportar ajustes",
        "Export settings",
        "Exportar ajustes",
    ),
    (
        "export_settings_hint",
        "Sem senhas, tokens nem endereços de servidor.",
        "No passwords, tokens or server addresses.",
        "Sin contraseñas, tokens ni direcciones de servidor.",
    ),
    (
        "export_done",
        "Ajustes exportados.",
        "Settings exported.",
        "Ajustes exportados.",
    ),
    (
        "autostart",
        "Iniciar com o Windows",
        "Start with Windows",
        "Iniciar con Windows",
    ),
    (
        "start_minimized",
        "Iniciar minimizado na bandeja",
        "Start minimized to tray",
        "Iniciar minimizado en la bandeja",
    ),
];

pub fn tr(lang: Lang, key: &str) -> &'static str {
    for (k, pt, en, es) in TABLE {
        if *k == key {
            return match lang {
                Lang::Pt => pt,
                Lang::En => en,
                Lang::Es => es,
            };
        }
    }
    // Chave desconhecida volta a própria chave: erro visível, nunca tela vazia.
    Box::leak(key.to_string().into_boxed_str())
}

pub fn tr_count(lang: Lang, key: &str, count: u64) -> String {
    tr(lang, key).replace("{count}", &count.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn chaves_unicas_e_completas_nos_tres_idiomas() {
        let mut seen = HashSet::new();
        for (key, pt, en, es) in TABLE {
            assert!(seen.insert(*key), "chave duplicada: {key}");
            assert!(
                !pt.is_empty() && !en.is_empty() && !es.is_empty(),
                "tradução vazia em {key}"
            );
            // Marcadores iguais nos três idiomas.
            for marker in [
                "{count}",
                "{minutes}",
                "{rating}",
                "{address}",
                "{stage}",
                "{user}",
            ] {
                assert_eq!(pt.contains(marker), en.contains(marker), "{key} {marker}");
                assert_eq!(pt.contains(marker), es.contains(marker), "{key} {marker}");
            }
        }
        assert!(TABLE.len() >= 40);
    }

    #[test]
    fn idioma_do_sistema() {
        assert_eq!(Lang::from_system("pt-BR"), Lang::Pt);
        assert_eq!(Lang::from_system("es_ES"), Lang::Es);
        assert_eq!(Lang::from_system("fr-FR"), Lang::En);
        assert_eq!(Lang::from_system(""), Lang::En);
    }
}
