//! Biblioteca, próximo episódio, parecidos e diagnóstico de
//! reprodução: regra única das três telas, sem depender de tela.
//! Ordenar e filtrar devolvem índices, sem clonar item nenhum no
//! caminho de desenho.

use crate::model::{Item, MediaSource};

/// Ordem da grade da biblioteca. O número guardado nas preferências
/// é o discriminante, então a ordem das variantes não muda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LibrarySort {
    #[default]
    Name = 0,
    Year = 1,
    Rating = 2,
    Added = 3,
    Duration = 4,
}

impl LibrarySort {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Year,
            2 => Self::Rating,
            3 => Self::Added,
            4 => Self::Duration,
            _ => Self::Name,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn next(self) -> Self {
        Self::from_u8((self.as_u8() + 1) % 5)
    }

    /// Chave de idioma do rótulo, igual nas três telas.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Name => "sort_name",
            Self::Year => "sort_year",
            Self::Rating => "sort_rating",
            Self::Added => "sort_added",
            Self::Duration => "sort_duration",
        }
    }
}

/// Filtro da grade da biblioteca. Mesmo cuidado com o número
/// guardado nas preferências.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LibraryFilter {
    #[default]
    All = 0,
    Movies = 1,
    Series = 2,
    Unwatched = 3,
    Favorites = 4,
}

impl LibraryFilter {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Movies,
            2 => Self::Series,
            3 => Self::Unwatched,
            4 => Self::Favorites,
            _ => Self::All,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn next(self) -> Self {
        Self::from_u8((self.as_u8() + 1) % 5)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::All => "filter_all",
            Self::Movies => "movies",
            Self::Series => "shows",
            Self::Unwatched => "filter_unwatched",
            Self::Favorites => "favorites",
        }
    }

    pub fn accepts(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Movies => item.item_type == "Movie",
            Self::Series => item.item_type == "Series",
            Self::Unwatched => !item.user_data.as_ref().map(|d| d.played).unwrap_or(false),
            Self::Favorites => item
                .user_data
                .as_ref()
                .map(|d| d.is_favorite)
                .unwrap_or(false),
        }
    }
}

fn name_key(item: &Item) -> String {
    item.name.to_lowercase()
}

/// Índices visíveis da grade, já filtrados e ordenados. Quem desenha
/// lê o item pelo índice, sem clonar a lista inteira a cada quadro.
pub fn library_view(items: &[Item], sort: LibrarySort, filter: LibraryFilter) -> Vec<usize> {
    let mut view: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| filter.accepts(item))
        .map(|(index, _)| index)
        .collect();
    view.sort_by(|&a, &b| {
        let (x, y) = (&items[a], &items[b]);
        let primary = match sort {
            LibrarySort::Name => name_key(x).cmp(&name_key(y)),
            LibrarySort::Year => y
                .production_year
                .unwrap_or(0)
                .cmp(&x.production_year.unwrap_or(0)),
            LibrarySort::Rating => y
                .community_rating
                .unwrap_or(0.0)
                .partial_cmp(&x.community_rating.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal),
            LibrarySort::Added => y
                .date_created
                .as_deref()
                .unwrap_or("")
                .cmp(x.date_created.as_deref().unwrap_or("")),
            LibrarySort::Duration => y
                .run_time_ticks
                .unwrap_or(0)
                .cmp(&x.run_time_ticks.unwrap_or(0)),
        };
        primary.then_with(|| name_key(x).cmp(&name_key(y)))
    });
    view
}

/// Episódio seguinte ao atual dentro da lista da série inteira,
/// ordenando por temporada e episódio. Sem temporada ou episódio
/// numerados, cai para a ordem da lista depois do atual. Último
/// episódio devolve None, nunca volta ao primeiro.
pub fn next_episode(current: &Item, episodes: &[Item]) -> Option<Item> {
    if current.item_type != "Episode" {
        return None;
    }
    let mut ordered: Vec<&Item> = episodes
        .iter()
        .filter(|item| item.item_type == "Episode")
        .collect();
    if ordered.is_empty() {
        return None;
    }
    let numbered = ordered
        .iter()
        .all(|item| item.parent_index_number.is_some() && item.index_number.is_some());
    if numbered {
        ordered.sort_by_key(|item| {
            (
                item.parent_index_number.unwrap_or(0),
                item.index_number.unwrap_or(0),
            )
        });
    }
    let position = ordered.iter().position(|item| item.id == current.id)?;
    ordered.get(position + 1).map(|item| (*item).clone())
}

/// Títulos parecidos calculados no aparelho, sem rota nova no
/// servidor: gênero em comum pesa mais, mesmo tipo ajuda, ano perto
/// e nota alta desempatam. O próprio título nunca entra.
pub fn similar_items(target: &Item, candidates: &[Item], limit: usize) -> Vec<Item> {
    let mut scored: Vec<(i64, &Item)> = candidates
        .iter()
        .filter(|item| item.id != target.id && !item.id.is_empty())
        .filter(|item| matches!(item.item_type.as_str(), "Movie" | "Series"))
        .map(|item| {
            let shared = item
                .genres
                .iter()
                .filter(|genre| {
                    target
                        .genres
                        .iter()
                        .any(|other| other.eq_ignore_ascii_case(genre))
                })
                .count() as i64;
            let mut score = shared * 100;
            if item.item_type == target.item_type {
                score += 25;
            }
            if let (Some(year), Some(other)) = (target.production_year, item.production_year) {
                score += (20 - (year - other).abs()).max(0);
            }
            if let Some(rating) = item.community_rating {
                score += rating.round() as i64;
            }
            (score, item)
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| name_key(a.1).cmp(&name_key(b.1)))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, item)| item.clone())
        .collect()
}

/// Linhas do diagnóstico de reprodução: chave de idioma e valor já
/// formatado. Nunca entra endereço com token nem URL de stream, só
/// método, fonte, faixas escolhidas e tempos.
#[allow(clippy::too_many_arguments)]
pub fn diagnostic_lines(
    item: &Item,
    source: Option<&MediaSource>,
    play_method: &str,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    position_seconds: f64,
    duration_seconds: f64,
    buffered_seconds: f64,
) -> Vec<(&'static str, String)> {
    let clock = |seconds: f64| -> String {
        let total = seconds.max(0.0) as i64;
        format!(
            "{}:{:02}:{:02}",
            total / 3600,
            (total / 60) % 60,
            total % 60
        )
    };
    let mut lines = vec![("diagnostic_method", play_method.to_string())];
    if let Some(source) = source {
        if let Some(container) = &source.container {
            if !container.is_empty() {
                lines.push(("diagnostic_container", container.to_uppercase()));
            }
        }
        let video = source.video_summary();
        if !video.is_empty() {
            lines.push(("diagnostic_video", video));
        }
        let track = |kind: &str, index: Option<i64>| -> Option<String> {
            let index = index?;
            source
                .media_streams
                .iter()
                .find(|stream| {
                    stream.index == index && stream.stream_type.eq_ignore_ascii_case(kind)
                })
                .map(|stream| stream.label())
        };
        if let Some(label) = track("Audio", audio_index) {
            lines.push(("diagnostic_audio", label));
        }
        match subtitle_index {
            Some(index) if index >= 0 => {
                if let Some(label) = track("Subtitle", Some(index)) {
                    lines.push(("diagnostic_subtitle", label));
                }
            }
            _ => lines.push(("diagnostic_subtitle", String::new())),
        }
    }
    if duration_seconds > 0.0 {
        lines.push((
            "diagnostic_position",
            format!("{} / {}", clock(position_seconds), clock(duration_seconds)),
        ));
    }
    if buffered_seconds > 0.0 {
        lines.push((
            "diagnostic_buffer",
            format!(
                "{} s",
                (buffered_seconds - position_seconds).max(0.0).round() as i64
            ),
        ));
    }
    let _ = item;
    lines
}

/// Poda do cache de capas: dado tamanho e idade de cada arquivo e o
/// teto, devolve os índices a apagar, mais velhos primeiro, até
/// caber. Quem chama apaga do disco; aqui só a decisão, testável.
pub fn cache_evictions(entries: &[(u64, u64)], cap_bytes: u64) -> Vec<usize> {
    let total: u64 = entries.iter().map(|(size, _)| *size).sum();
    if total <= cap_bytes {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&index| entries[index].1);
    let mut remaining = total;
    let mut evict = Vec::new();
    for index in order {
        if remaining <= cap_bytes {
            break;
        }
        remaining = remaining.saturating_sub(entries[index].0);
        evict.push(index);
    }
    evict
}

/// Teto do cache de capas em disco, igual no PC e no Android.
pub const COVER_CACHE_CAP_BYTES: u64 = 256 * 1024 * 1024;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::UserData;

    fn item(id: &str, name: &str, kind: &str) -> Item {
        Item {
            id: id.into(),
            name: name.into(),
            item_type: kind.into(),
            ..Default::default()
        }
    }

    #[test]
    fn ordenar_e_filtrar_por_indice_sem_clonar() {
        let mut a = item("a", "Beta", "Movie");
        a.production_year = Some(2020);
        a.community_rating = Some(7.0);
        let mut b = item("b", "alfa", "Series");
        b.production_year = Some(2024);
        b.community_rating = Some(9.0);
        b.user_data = Some(UserData {
            is_favorite: true,
            ..Default::default()
        });
        let mut c = item("c", "Gama", "Movie");
        c.production_year = Some(2024);
        c.user_data = Some(UserData {
            played: true,
            ..Default::default()
        });
        let items = vec![a, b, c];
        assert_eq!(
            library_view(&items, LibrarySort::Name, LibraryFilter::All),
            vec![1, 0, 2]
        );
        assert_eq!(
            library_view(&items, LibrarySort::Year, LibraryFilter::All),
            vec![1, 2, 0]
        );
        assert_eq!(
            library_view(&items, LibrarySort::Rating, LibraryFilter::Movies),
            vec![0, 2]
        );
        assert_eq!(
            library_view(&items, LibrarySort::Name, LibraryFilter::Unwatched),
            vec![1, 0]
        );
        assert_eq!(
            library_view(&items, LibrarySort::Name, LibraryFilter::Favorites),
            vec![1]
        );
        assert_eq!(LibrarySort::from_u8(99), LibrarySort::Name);
        assert_eq!(LibrarySort::Duration.next(), LibrarySort::Name);
    }

    #[test]
    fn proximo_episodio_cruza_temporada_e_para_no_ultimo() {
        let episode = |id: &str, season: i64, number: i64| {
            let mut item = item(id, id, "Episode");
            item.parent_index_number = Some(season);
            item.index_number = Some(number);
            item
        };
        let episodes = vec![
            episode("s2e1", 2, 1),
            episode("s1e2", 1, 2),
            episode("s1e1", 1, 1),
        ];
        assert_eq!(
            next_episode(&episodes[1], &episodes).map(|i| i.id),
            Some("s2e1".to_string())
        );
        assert!(next_episode(&episodes[0], &episodes).is_none());
        let movie = item("m", "Filme", "Movie");
        assert!(next_episode(&movie, &episodes).is_none());
    }

    #[test]
    fn parecidos_por_genero_sem_o_proprio() {
        let mut target = item("t", "Alvo", "Movie");
        target.genres = vec!["Drama".into(), "Crime".into()];
        target.production_year = Some(2020);
        let mut near = item("n", "Perto", "Movie");
        near.genres = vec!["drama".into(), "Crime".into()];
        near.production_year = Some(2021);
        let mut far = item("f", "Longe", "Series");
        far.genres = vec!["Comédia".into()];
        far.production_year = Some(1990);
        let similar = similar_items(&target, &[target.clone(), far, near], 12);
        assert_eq!(similar.len(), 1);
        assert_eq!(similar[0].id, "n");
    }

    #[test]
    fn poda_do_cache_apaga_mais_velho_primeiro() {
        let entries = vec![(100, 30), (100, 10), (100, 20)];
        assert_eq!(cache_evictions(&entries, 250), vec![1]);
        assert_eq!(cache_evictions(&entries, 100), vec![1, 2]);
        assert!(cache_evictions(&entries, 300).is_empty());
    }

    #[test]
    fn diagnostico_sem_url_nem_token() {
        let item = item("a", "Filme", "Movie");
        let lines = diagnostic_lines(&item, None, "DirectPlay", None, None, 65.0, 3600.0, 125.0);
        let text = format!("{lines:?}");
        assert!(text.contains("DirectPlay"));
        assert!(!text.contains("http"));
        assert!(text.contains("60 s"));
    }
}
