# Contrato da API local do RustFin webOS

A interface em `ui/` consome somente a API local do serviço Rust, na mesma
origem que serve a interface (`http://127.0.0.1:18097/`). A interface nunca
fala direto com o servidor Jellyfin ou Ferrofin e nunca vê token: sessão,
perfis e segredos ficam no serviço.

Este documento descreve o contrato como ele é usado pela interface e
implementado em `src/api.rs`. Se um dos lados mudar, os dois mudam na mesma
rodada e este arquivo acompanha.

Convenções:

- JSON em snake_case, `Content-Type: application/json`.
- Erro: status HTTP de erro com corpo
  `{ "error": { "code": "codigo", "message": "texto curto" } }`.
  A interface traduz os casos conhecidos (401 na conexão vira erro de
  login) e mostra texto próprio nos demais.
- Tempos de mídia em ticks do servidor: 10.000.000 de ticks por segundo.
  A interface converte para segundos na borda, em `normalizeItem`.
- `progress` é fração de 0 a 1 ou `null`.
- Imagens vêm do serviço em `/img/{item_id}/{kind}?w={largura}&tag={tag}`,
  com cache em disco no serviço. A interface só exibe.
- Campo que falta não derruba a tela. Campo desconhecido é ignorado.

## Item

Formato de `item_json` no serviço, usado em fileiras, grade, busca,
detalhes, temporadas e episódios.

```json
{
  "id": "abc123",
  "name": "Maré Alta",
  "type": "Movie",
  "collection_type": null,
  "year": 2024,
  "run_time_ticks": 67300000000,
  "overview": "Sinopse.",
  "genres": ["Drama"],
  "rating": 8.1,
  "series_name": null,
  "season_name": null,
  "parent_index_number": null,
  "index_number": null,
  "child_count": null,
  "series_id": null,
  "season_id": null,
  "progress": 0.66,
  "minutes_left": 38,
  "playback_position_ticks": 44620000000,
  "played": false,
  "is_favorite": false,
  "unplayed_item_count": null,
  "image": "/img/abc123/Primary?w=400&tag=...",
  "backdrop": "/img/abc123/Backdrop?w=1280&tag=...",
  "people": [
    { "id": "p1", "name": "Ana Ribeiro", "role": "Marina", "type": "Actor",
      "image": "/img/p1/Primary?w=200&tag=..." }
  ],
  "media_sources": [
    { "id": "src1", "container": "mkv", "video_summary": "1080p · HEVC",
      "streams": [
        { "index": 1, "type": "Audio", "codec": "aac", "language": "por",
          "title": "Português · AAC 5.1", "channels": 6, "width": null,
          "height": null, "is_default": true, "is_external": false }
      ] }
  ]
}
```

`type` segue o servidor: `Movie`, `Series`, `Episode`, `Season`,
`CollectionFolder`. Biblioteca traz `collection_type` com `movies` ou
`tvshows`, que é como a interface acha a biblioteca de Filmes e de Séries.

## Estado, sessão e conexão

### `GET /api/state`

Primeira chamada ao abrir. Traz versão, sessão pública sem token,
preferências, servidores conhecidos e perfis salvos.

```json
{
  "version": "1.0.0",
  "platform": "webos",
  "authenticated": true,
  "session": {
    "server_url": "http://192.168.0.10:8096",
    "server_name": "Servidor da casa",
    "server_id": "srv1",
    "user_id": "u1",
    "user_name": "Nome de exibição",
    "lang": "pt"
  },
  "prefs": {
    "auto_connect": true,
    "lang": "pt",
    "theme": 0,
    "quality": 0,
    "audio_lang": "",
    "subtitle_lang": ""
  },
  "known_servers": [
    { "id": "srv1", "name": "Servidor da casa", "url": "http://192.168.0.10:8096", "alt_urls": [] }
  ],
  "profiles": [ "mesmo formato de session" ],
  "downloads": { "available": false, "reason_code": "webos_storage_lifecycle", "reason": "..." }
}
```

`theme`: 0 escuro, 1 claro, 2 OLED. `quality`: índice de 0 a 5, na ordem
automática, original, 1080p, 720p, 480p, 360p, igual a Android e PC.
Downloads offline não existem na TV de propósito, com o motivo em
`downloads.reason`.

### `POST /api/connect/auto`

Conectar automaticamente: valida a sessão ou o primeiro perfil salvo
contra o servidor. A interface chama ao abrir quando `auto_connect` está
ligado e existe perfil. Responde `{ "connected": true, "state": { ... } }`
ou `{ "connected": false, "reason": "no_session" | "unreachable", "state": { ... } }`.

### `GET /api/servers/discover`

Descoberta na rede local mais servidores lembrados, numa chamada só.
A interface separa host e porta da `url` para preencher a tela.

```json
{
  "known_servers": [ { "id": "srv1", "name": "Servidor da casa", "url": "http://192.168.0.10:8096", "alt_urls": [] } ],
  "discovered_servers": [ { "id": "srv1", "name": "Servidor da casa", "url": "http://192.168.0.10:8096" } ]
}
```

### `POST /api/connect`

Host e porta separados, como na tela. Também aceita `server_url`, `url` ou
`address` completos.

```json
{ "host": "192.168.0.10", "port": 8096, "username": "usuario", "password": "segredo" }
```

Responde o estado completo, igual a `GET /api/state`. 401 para usuário ou
senha errados, 502 para servidor que não responde.

### Quick Connect

`POST /api/quick-connect/start` com `{ "host": "...", "port": 8096 }`
responde `{ "code": "482913", "server_name": "...", "server_id": "..." }`.
O segredo fica no serviço, a interface só mostra o código.

`POST /api/quick-connect/poll` com `{}` responde
`{ "authenticated": false }` enquanto espera e
`{ "authenticated": true, "state": { ... } }` ao confirmar. A interface
consulta a cada 2,5 segundos.

`POST /api/quick-connect/cancel` com `{}` responde `{ "ok": true }`.

### Perfis e saída

`POST /api/profiles/switch` com `{ "index": 0 }`, ou `user_id` e
`server_id`, troca o perfil e responde o estado completo.
`POST /api/profiles/forget` com `user_id` e `server_id` esquece o perfil.
`POST /api/logout` com `{}` ou `{ "forget_profile": true }` encerra a
sessão e responde o estado completo.

### `POST /api/prefs` (também aceita `PUT`)

```json
{ "lang": "pt", "theme": 0, "quality": 0, "auto_connect": true }
```

Campos opcionais, só os presentes mudam. Responde `{ "prefs": { ... } }`.
A interface também guarda cópia em `localStorage` só para pintar o
primeiro quadro no idioma e tema certos.

### `GET /api/health`

`{ "ok": true, "version": "1.0.0", "platform": "webos" }`. É a rota que a
página lançadora do pacote consulta antes de redirecionar.

## Catálogo

### `GET /api/home?limit=12`

```json
{
  "views": [ "bibliotecas" ],
  "resume": [ "continuar assistindo" ],
  "next_up": [ "próximos episódios" ],
  "latest": [ "adicionados recentemente, achatado" ],
  "latest_rows": [
    { "library_id": "lib1", "library_name": "Filmes", "items": [ "item" ] }
  ]
}
```

A interface mostra Continuar assistindo e Próximos episódios em cartões
16:9 com progresso, e Adicionados recentemente em capas 2:3. Fileira
vazia some da tela.

### `GET /api/libraries`

`{ "items": [ "bibliotecas" ], "total": 2 }`. A interface procura
`collection_type` igual a `movies` ou `tvshows` para abrir Filmes e
Séries sem depender de nome de biblioteca.

### `GET /api/library?parent_id={id}&start=0&limit=120`

`{ "items": [ "item" ], "total": 342, "start": 0, "limit": 120 }`.
A grade é virtualizada na interface, só renderiza as linhas visíveis mais
margem, e pede páginas de 120 conforme o foco desce.

### `GET /api/search?q=texto&limit=60`

`{ "items": [ "item" ], "total": 3 }`. A interface busca conforme digita,
com espera curta para não inundar o serviço.

### Detalhes, temporadas e episódios

`GET /api/items/{id}` responde `{ "item": { ... } }`, com `people` para o
elenco e `media_sources` com as faixas para os seletores de áudio e
legenda.

`GET /api/items/{id}/seasons` responde `{ "items": [ "temporadas" ], "total": 2 }`.
Nome vazio faz a interface montar "Temporada N" no idioma atual, a partir
de `index_number`.

`GET /api/items/{id}/episodes?season_id={id}` responde
`{ "items": [ "episódios" ], "total": 8 }`.

### Favorito e assistido

`POST /api/items/{id}/favorite` com `{ "favorite": true }` responde
`{ "ok": true, "is_favorite": true }`.
`POST /api/items/{id}/played` com `{ "played": true }` responde
`{ "ok": true, "played": true }`.

## Reprodução

### `POST /api/playback-info`

Pede a fonte tocável já decidida pelo serviço: direct play quando a TV
decodifica, transcode no servidor como reserva. Trocar áudio ou qualidade
no player chama esta rota de novo com a posição atual. Trocar legenda só
chama de novo quando a entrega é Encode, queima no servidor, ou quando o
pipeline da TV não expõe a faixa embutida para trocar no lugar. Pular 10
segundos em transcode também chama, porque a busca local não é confiável
nele. Em direct play e direct stream a interface busca dentro do próprio
vídeo. A tecla voltar no player segue a pilha: painel aberto fecha só o
painel, overlay visível esconde só o overlay com o filme como estava,
pausado inclusive, e só então a tecla sai do player.

```json
{
  "item_id": "abc123",
  "audio_index": 1,
  "subtitle_index": 3,
  "quality": 0,
  "start_ticks": 44620000000,
  "caps": {
    "hevc": true, "vp9": false, "ac3": true, "eac3": false,
    "max_width": 1920, "max_height": 1080
  }
}
```

`caps` é detectado pela interface com `canPlayType` do elemento de vídeo.
`subtitle_index` igual a -1 desliga a legenda. `quality` é o índice de 0
a 5 das preferências.

```json
{
  "item_id": "abc123",
  "play_session_id": "sessao1",
  "media_sources": [
    {
      "id": "src1",
      "name": null,
      "container": "mkv",
      "run_time_ticks": 67300000000,
      "supports_direct_play": true,
      "supports_direct_stream": true,
      "supports_transcoding": true,
      "play_method": "DirectPlay",
      "stream_url": "http://192.168.0.10:8096/Videos/abc123/stream.mkv?...",
      "default_audio_stream_index": 1,
      "default_subtitle_stream_index": 3,
      "video_summary": "1080p · HEVC",
      "streams": [ "faixas, mesmo formato do item" ],
      "subtitles": [
        { "index": 3, "codec": "srt", "language": "por", "title": "Português",
          "is_external": true, "delivery_method": "External",
          "url": "http://192.168.0.10:8096/..." },
        { "index": 5, "codec": "pgssub", "language": "por",
          "title": "Português · PGSSUB", "is_external": false,
          "delivery_method": "Embed", "url": "http://192.168.0.10:8096/..." }
      ]
    }
  ]
}
```

Cada legenda traz `delivery_method`, a entrega decidida pelo servidor, e
as faixas em `streams` trazem o mesmo campo. `External` com `url` vira
`<track>` no vídeo e troca no lugar, sem reiniciar. `Embed`, legenda de
imagem como PGS e VobSub dentro do arquivo, mantém o direct play e troca
no lugar quando o pipeline da TV expõe a faixa em `textTracks`. `Encode`
é queima no servidor: a interface declara que demora, no rótulo da opção
e ao aplicar, e reinicia na mesma posição. Toda troca de legenda dá
retorno imediato na tela com o nome da faixa escolhida.

### `POST /api/items/{id}/subtitles/refresh`

Opção Atualizar arquivos de legenda no painel do player. O serviço pede
ao servidor para reler os arquivos do item, com
`metadataRefreshMode=Default` e sem mexer em imagem, e rebusca as faixas
de legenda. Esse refresh do Jellyfin pede conta administradora e entra
numa fila: o serviço espera alguns segundos por faixa nova comparando
com `known_indices`, os índices que a interface já conhece. Se o
servidor negar, a rebusca ainda acontece e a resposta declara
`refresh` como `forbidden`, para a interface avisar. Com o refresh
aceito, `refresh` é `queued`. Sem resposta do servidor, `unavailable`.

```json
{ "known_indices": [3, 5] }
```

Responde `{ "ok": true, "refresh": "queued", "subtitles": [...] }`, com
as legendas no mesmo formato do playback-info. A interface não reinicia
o filme: posição, pausa e faixa em uso ficam como estão, o retorno na
tela diz quantas faixas novas vieram e o painel de legenda reabre com a
lista atualizada quando o overlay ainda está visível.

### Relatório de progresso

`POST /api/playback/started`, `POST /api/playback/progress` e
`POST /api/playback/stopped`, para o serviço repassar ao servidor e manter
o histórico igual ao dos outros clientes. A interface manda `started` ao
começar, `progress` a cada 10 segundos e ao pausar ou retomar, e
`stopped` ao sair ou terminar.

```json
{
  "item_id": "abc123",
  "media_source_id": "src1",
  "play_session_id": "sessao1",
  "position_ticks": 44720000000,
  "paused": false,
  "play_method": "DirectPlay"
}
```

Responde `{ "ok": true }`. Falha aqui nunca interrompe a reprodução.

## Atualização

### `GET /api/update`

```json
{
  "current_version": "1.0.0",
  "latest_version": "1.1.0",
  "update_available": true,
  "asset_name": "rustfin-1.1.0-webos.zip",
  "asset_size": 1234567,
  "download_url": "https://github.com/harleybong/rustfin/releases/download/...",
  "release_url": "https://github.com/harleybong/rustfin/releases/tag/v1.1.0"
}
```

Quem instala na TV é o empacotamento webOS, nunca o serviço por conta
própria. Por isso a interface mostra o caminho de download em painel com
X, nunca só avisa que há versão nova.

## Auditoria visual

Abrir a interface com `?mock=1` troca a API por dados fictícios embutidos
no mesmo formato deste contrato, sem rede. Parâmetros só de auditoria:
`screen` com `connect`, `home`, `movies`, `shows`, `search`, `details`,
`details-series`, `player` ou `settings`, mais `lang` com `pt`, `en` ou
`es` e `theme` com `dark`, `light` ou `oled`. Em produção ninguém passa
esses parâmetros.

## Extras leves da TV

### `GET /api/capabilities`

Declara o que a TV faz e o que não faz. Chromecast vem
`available: false` com `reason_code: "tv_is_receiver"`: a TV já é o
aparelho que recebe transmissão, não faz sentido ela procurar outro
Chromecast. O mesmo objeto vai em `capabilities` e `chromecast` no
`GET /api/state`. SyncPlay vem `mode: "basic_polling"`, sem WebSocket.

### Segmentos: pular abertura e créditos

`GET /api/items/{id}/segments` consulta `GET /MediaSegments/{itemId}`
no servidor e devolve só tipos puláveis, ordenados:

```json
{ "available": true, "segments": [
  { "type": "intro", "start_ticks": 100000000, "end_ticks": 700000000,
    "start_seconds": 10.0, "end_seconds": 70.0 } ] }
```

Tipos: `intro`, `outro`, `recap`, `preview`, `commercial`. Servidor
sem segmentos ou sem provedor responde `available: false` com lista
vazia e a interface não mostra botão, sem erro na tela. Dentro do
segmento aparece o botão de pular; ele busca para `end_seconds` pelo
mesmo caminho do pular 10 segundos.

### Trickplay: miniatura ao focar a barra de progresso

`GET /api/items/{id}/trickplay` lê o manifesto do item no servidor e
escolhe a largura perto de 320:

```json
{ "available": true, "width": 320, "height": 180, "tile_width": 10,
  "tile_height": 10, "thumbnail_count": 673, "interval_ms": 10000,
  "tile_url_template": "/api/items/abc/trickplay/320/{index}.jpg" }
```

A folha vem por `GET /api/items/{id}/trickplay/{width}/{index}.jpg`,
com cache no serviço e token só no serviço. Sem trickplay no
servidor, `available: false` e a prévia mostra só o tempo. Na
interface, a barra de progresso é focável: esquerda e direita movem a
prévia com a miniatura recortada da folha, Enter busca para lá.

### Música, fotos, coleções e playlists

`GET /api/browse?kind=music|photos|collections|playlists` com
`parent_id`, `start` e `limit` opcionais. Sem `parent_id`, acha a
biblioteca pelo `collection_type` (`music`, `photos`, `boxsets`,
`playlists`); sem biblioteca própria, busca recursiva pelo tipo do
item (`MusicAlbum`, `Photo`, `BoxSet`, `Playlist` e afins). Com
`parent_id`, lista os filhos: faixas do álbum, fotos do álbum, itens
da coleção ou da playlist. Item traz `album`, `artists` e
`child_count` além do formato comum. Música toca no player com
`media_type: "audio"` no playback-info, foto abre em tela cheia e a
busca também encontra esses tipos.

### Aparência da legenda

`GET` e `POST /api/subtitle-prefs` com `size_percent` de 75 a 200,
`color` em `white`, `yellow`, `cyan` ou `green` e `delay_ms` de
menos 5000 a 5000 em passos de 250. Guardado só na TV, em
`subtitle_prefs.json`, e também vai no `GET /api/state`. Tamanho e
cor valem para legenda externa em texto, pelo `::cue` do vídeo;
atraso desloca os tempos das legendas da faixa externa. Legenda
queimada no vídeo não muda, e a interface diz isso.

### Sessões

`GET /api/sessions` lista quem está assistindo, sem endereço de rede
e sem token: usuário, cliente, aparelho, item tocando, pausa e
posição. Servidor que não libera a lista para o usuário responde
`available: false` com `reason_code: "forbidden"`.

### SyncPlay básico

`GET /api/syncplay/groups` lista os grupos. `POST` em
`/api/syncplay/new` com `group_name`, `/join` com `group_id`,
`/leave`, `/pause`, `/unpause`, `/seek` com `position_ticks`,
`/set-new-queue` com `item_ids`, `playing_item_position` e
`start_position_ticks`, e `/set-ignore-wait` com `ignore_wait`.
No player, a interface consulta o grupo a cada 3 segundos e acerta
item, posição e pausa com diferença maior que 3 segundos. É o básico
que cabe na TV sem WebSocket: sincronia de poucos segundos, não
quadro a quadro, e a interface declara isso.
