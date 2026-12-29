# RustFin webOS, serviço local

Binário Rust que roda na TV LG webOS e serve, só em 127.0.0.1, a
interface embutida e uma API JSON local para ela. A conversa com o
servidor Jellyfin ou Ferrofin passa pelo núcleo compartilhado
rustfin-core, com o mesmo transporte ureq e rustls de Android e PC,
então http e https funcionam. O servidor HTTP local é só biblioteca
padrão, sem framework pesado.

Meta de plataforma: webOS 4.x até 26. A faixa 3.x entra como bônus
quando o aparelho aguentar. webOS 1.x e 2.x ficam fora.

## Como roda

    rustfin-webos [--port 18097] [--data-dir CAMINHO]

Sem argumento, a porta vem de RUSTFIN_WEBOS_PORT ou do padrão 18097,
e o diretório de dados vem de RUSTFIN_WEBOS_DATA_DIR,
RUSTFIN_DATA_DIR ou da pasta atual. Na TV, quem empacota passa a
pasta gravável do app em --data-dir. Lá moram session.json,
prefs.json, device_id.txt e o cache de capas em covers, com limite
padrão de 32 MiB ajustável por RUSTFIN_WEBOS_CACHE_MB. A capa já vem
reduzida do servidor no tamanho do cartão, pedido na rota /img.

## Rotas

Interface embutida: GET /, /index.html, /app.css e /app.js, também
com prefixo /ui.

API JSON local, sem token em nenhuma resposta:

- GET /api/health e GET /api/state: versão, sessão pública, prefs,
  servidores lembrados, perfis e o aviso de downloads.
- GET /api/servers e GET /api/servers/discover: lembrados e
  descobertos na rede local por UDP 7359, com timeout_ms opcional.
- POST /api/connect: host e porta, ou url completa, com username e
  password. Tenta os outros endereços conhecidos do mesmo servidor
  quando o primeiro não responde.
- POST /api/connect/auto: reconecta ao último servidor e usuário,
  com queda para os outros endereços conhecidos.
- POST /api/quick-connect/start, /poll e /cancel: o código aparece
  na TV e o segredo fica só no serviço.
- POST /api/logout, com forget_profile opcional.
- GET /api/home: views, resume, next_up, latest e latest_rows.
- GET /api/libraries, GET /api/library com parent_id, start e
  limit, GET /api/titles e GET /api/search com q e limit.
- GET /api/items/{id}, /seasons e /episodes com season_id opcional.
- POST /api/items/{id}/favorite e /played, com o booleano no corpo.
- POST /api/playback-info: item_id, caps declaradas pela interface
  (hevc, vp9, ac3, eac3, max_width, max_height), quality ou
  max_bitrate, audio_index, subtitle_index e start_ticks. Devolve
  fontes com stream_url, play_method e legendas externas. O perfil
  de aparelho é conservador: H.264 sempre, HEVC só declarado, AAC e
  AC3, e transcode HLS do servidor como reserva.
- POST /api/items/{id}/subtitles/refresh: pede ao servidor para reler
  os arquivos do item e rebusca as faixas de legenda, sem reiniciar o
  filme. O refresh do Jellyfin pede conta administradora; negado, a
  resposta declara e as faixas atuais voltam mesmo assim.
- POST /api/playback/started, /progress e /stopped: relatório de
  reprodução igual ao cliente oficial.
- GET /api/profiles, POST /api/profiles/switch e /forget.
- GET e POST /api/prefs: lang pt, en ou es, theme de 0 a 2, quality
  da lista, auto_connect, audio_lang e subtitle_lang.
- GET /api/update: consulta as releases de harleybong/rustfin no
  GitHub e devolve versão atual, versão nova, asset e endereço de
  download. Não instala nada: quem instala na TV é o empacotamento.
- GET /img/{item_id}/{kind} com w e tag: capa reduzida com cache.
- GET e POST /api/downloads: responde que não há downloads offline
  na TV, com o motivo.
- GET /api/capabilities: o que a TV faz e o que não faz. Chromecast
  fora, com motivo tv_is_receiver, porque a TV já recebe transmissão.
- GET /api/items/{id}/segments: abertura, créditos e afins do
  MediaSegments do servidor, para o botão de pular. Sem segmento no
  servidor, available false e nenhum botão.
- GET /api/items/{id}/trickplay e /trickplay/{width}/{index}.jpg:
  manifesto e folhas de miniatura, com cache, para a prévia ao focar
  a barra de progresso.
- GET /api/browse com kind music, photos, collections ou playlists,
  parent_id, start e limit: música, fotos, coleções e playlists.
- GET e POST /api/subtitle-prefs: tamanho, cor e atraso da legenda
  externa, guardados só na TV.
- GET /api/sessions: quem está assistindo, sem endereço nem token.
- GET /api/syncplay/groups e POST /api/syncplay/new, /join, /leave,
  /pause, /unpause, /seek, /set-new-queue e /set-ignore-wait:
  SyncPlay básico por consulta periódica, sem WebSocket.

## Limites honestos

Downloads offline ficam fora na TV: o armazenamento e o ciclo de
vida do webOS não garantem arquivo grande guardado entre sessões, e
prometer download que some é pior que não oferecer.

A checagem de atualização só informa. Instalar pacote novo na TV é
trabalho do empacotamento webOS e de quem usa, fora deste serviço.

Chromecast não se aplica na TV: ela já é o aparelho que recebe a
transmissão. Para assistir junto existe o SyncPlay básico, com
sincronia de poucos segundos por consulta periódica ao grupo, sem
WebSocket e sem promessa de quadro a quadro.

Segmentos e trickplay dependem do servidor ter gerado os dados. Sem
eles, a interface só não mostra o botão de pular e a miniatura.

O perfil de reprodução depende do que a interface declara em caps.
Sem declaração, vale só H.264 com AAC e AC3, e o servidor
transcodifica o resto.


## Compilação para a TV

Alvo provado: armv7-unknown-linux-musleabihf, binário estático sem
interpretador dinâmico, então a glibc antiga da TV não entra na
história. O ureq com rustls puxa o aws-lc-rs, que compila C e pede
um compilador cruzado arm musl. Nesta máquina quem faz esse papel é
o zig cc, com um invólucro chamado arm-linux-musleabihf-gcc que:

- chama zig cc -target arm-linux-musleabihf -fno-sanitize=all, sem
  o sanitizador o aws-lc referencia símbolos ubsan que não existem
  na ligação estática do Rust;
- descarta o argumento --target=arm-unknown-linux-musleabihf que o
  aws-lc-sys passa, porque o zig cc não aceita esse nome de alvo.

A ligação final usa o ld.lld que vem com o Rust, não o zig cc, que
injeta o crt próprio e duplica o _start do crt musl do Rust.

    rustup target add armv7-unknown-linux-musleabihf
    CC_armv7_unknown_linux_musleabihf=arm-linux-musleabihf-gcc \
    AR_armv7_unknown_linux_musleabihf=arm-linux-musleabihf-ar \
    CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=<sysroot>/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld.lld \
    cargo build -p rustfin-webos --release --target armv7-unknown-linux-musleabihf

O arm-linux-musleabihf-ar é um invólucro de zig ar. Resultado
conferido com readelf: ELF32 ARM, EXEC, sem INTERP e sem seção
dinâmica. O binário vai para dist/rustfin-webos, que é um dos
lugares onde o montar-ipk.sh procura.
