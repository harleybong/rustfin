# rustfin-tailnet

Tailscale embutido opcional do RustFin, para Android e PC. A TV fica de
fora.

O desenho segue o estilo do Nightjar: o nó Tailscale vive dentro do
próprio app, com nome próprio na tailnet, sem depender do aplicativo do
Tailscale instalado no aparelho, sem VPN do sistema, sem root e sem
mudar a rede do aparelho. Só o tráfego do servidor do RustFin passa pelo
nó, e só quando a opção está ligada e o nó está rodando.

## Peças

| Peça | Onde | Papel |
| --- | --- | --- |
| Crate Rust | `src/` | Configuração, status JSON, decisão de rota e gerência do sidecar no PC |
| Pacote Go | `go/tailnet/` | O nó em si, com o `tsnet` oficial |
| Sidecar do PC | `go/cmd/rustfin-tailnet/` | Processo filho, comandos e status em JSON por linha |
| Biblioteca do Android | `go/cmd/rustfin-tailnet-lib/` | O mesmo nó dentro do processo, atrás de ABI C |

## Como funciona

1. A opção nasce desligada. Desligada, nenhum processo sobe, nenhuma
   biblioteca carrega e o tráfego do servidor segue direto, como sempre.
2. Ligando a opção, o nó sobe com nome próprio: `rustfin-android` no
   celular, `rustfin-pc` no computador. O estado fica em pasta privada
   do app, `tailnet` dentro da pasta de dados, e sobrevive a reinício.
   Apagar essa pasta desloga o nó.
3. Sem chave de autenticação, o login é interativo. O status entrega
   `auth_url` e `login_code` para a tela mostrar o botão de abrir a URL
   e o código. Com o login feito uma vez, as próximas aberturas voltam
   sozinhas, sem pedir login de novo.
4. O lado Go expõe um SOCKS5 só em `127.0.0.1`, com usuário `tsnet` e
   senha gerada a cada subida pelo próprio tsnet. A senha só existe em
   memória e no canal local com o app. O parse Rust recusa qualquer
   endereço SOCKS5 fora do loopback.
5. `route_for` decide a rota: nó rodando vira `Route::Tailnet` com a URL
   `socks5h://` do proxy, o `h` faz o nome do servidor, como o nome
   MagicDNS, resolver dentro da tailnet. Qualquer outro estado, opção
   desligada, login pendente, erro ou sidecar ausente, devolve
   `Route::Direct`. A opção nunca quebra o acesso direto.

## Status JSON

Uma linha por mudança no sidecar, e a mesma string na biblioteca do
Android:

```json
{"protocol":1,"state":"needs_login","enabled":true,"hostname":"rustfin-android","backend_state":"NeedsLogin","auth_url":"https://login.tailscale.com/a/exemplo","login_code":"exemplo","socks5_addr":"127.0.0.1:41002","socks5_user":"tsnet","socks5_password":"gerada-na-subida","tailscale_ips":[],"health":[]}
```

Estados: `disabled`, `starting`, `needs_login`, `running`, `stopped`,
`error`. Estado desconhecido de uma versão futura vira `Unknown` no Rust
e a rota fica direta.

Comandos do sidecar, um JSON por linha na entrada: `{"cmd":"status"}` e
`{"cmd":"shutdown"}`. Se a entrada fechar, o sidecar encerra junto, para
não sobrar processo órfão. A chave de autenticação opcional vai na
variável de ambiente `RUSTFIN_TAILNET_AUTH_KEY`, fora da linha de
comando.

## Ligação com o resto do app, próxima rodada

Esta crate não toca nas outras. A ligação fica para a rodada de
integração, nestes pontos:

- Ajustes: interruptor da opção, estado do nó, URL e código de login,
  nome e IPs do nó, nos três idiomas, com a prévia aprovada de cada app.
- Transporte HTTP: reconstruir o agente do ureq quando a rota mudar,
  com a feature `socks-proxy` ligada e o proxy vindo de `Route`. Hoje o
  ureq dos dois apps compila só com `rustls` e `gzip`, então a feature
  entra nessa rodada.
- Player e downloads também são tráfego do servidor e precisam da mesma
  rota: no PC, a opção de proxy HTTP do mpv aceita a URL `socks5h://`;
  no Android, o cliente HTTP do Media3 e o serviço de download recebem
  o mesmo proxy. Imagem, API, reprodução e download andam juntos, ou a
  opção parece quebrada.
- Endereço do servidor: com a tailnet ligada, o endereço que faz
  sentido é o nome MagicDNS ou o IP `100.x` do servidor. Um IP de rede
  local só atravessa o nó se houver rota de sub-rede anunciada na
  tailnet. A tela pode sugerir o endereço da tailnet quando o nó estiver
  rodando.
- Android: carregar `librustfin_tailnet.so` e chamar a ABI C abaixo, com
  a pasta de estado em `filesDir/tailnet`. As permissões de internet e
  de estado de rede já estão no manifesto. O nó roda enquanto o app está
  em uso ou baixando, junto do serviço em primeiro plano que já existe,
  sem serviço novo.
- PC: o sidecar vai ao lado do executável, no instalador e no zip, e o
  `TailnetManager` recebe o caminho dele e a pasta de dados do app.

## Empacotamento

Requer Go recente, o `tsnet` acompanha a versão atual do Go, e rede para
baixar o módulo `tailscale.com` na primeira compilação. O `go.sum` nasce
no primeiro `go mod tidy` da máquina de compilação ou do CI e deve ser
versionado junto, para a compilação ser reprodutível.

PC, sidecar:

```sh
cd crates/rustfin-tailnet
scripts/build-pc.sh dist
# Windows, a partir de qualquer sistema com Go:
GOOS=windows GOARCH=amd64 scripts/build-pc.sh dist
```

Android, biblioteca compartilhada, uma ABI por vez com o NDK:

```sh
cd crates/rustfin-tailnet
ANDROID_NDK_HOME=/caminho/do/ndk scripts/build-android.sh arm64-v8a
ANDROID_NDK_HOME=/caminho/do/ndk scripts/build-android.sh armeabi-v7a
ANDROID_NDK_HOME=/caminho/do/ndk scripts/build-android.sh x86_64
```

A saída vai para `dist/jniLibs/<abi>/librustfin_tailnet.so`, pronta para
copiar para o `jniLibs` do app. A ABI C exportada:

```c
char *RustFinTailnetStart(const char *hostname, const char *stateDir,
                          const char *authKey, const char *controlURL);
char *RustFinTailnetStop(void);
char *RustFinTailnetStatusJSON(void);
void RustFinTailnetFree(char *p);
```

Retorno nulo em `Start` e `Stop` é sucesso, texto é a mensagem de erro.
Toda string devolvida se libera com `RustFinTailnetFree`. O status é
consultado por polling curto enquanto a tela de ajustes está aberta ou
o login está pendente, e o parse é o `Status::parse_json` desta crate.

Alternativa com gomobile, se um dia a cola em Java ou Kotlin ficar mais
simples que a FFI: o pacote `go/tailnet` só expõe tipos simples de
propósito, então o binding sai direto.

```sh
cd crates/rustfin-tailnet/go
gomobile bind -target=android/arm64 -androidapi 24 -o rustfin-tailnet.aar ./tailnet
```

Escolher um caminho só por versão. O caminho principal desenhado aqui é
o `c-shared`, porque o app Android já é Rust com biblioteca nativa e a
FFI dispensa camada Java nova.

Tamanho: o nó tsnet é grande, dezenas de megabytes antes de comprimir.
Medir o APK e o instalador com e sem a peça antes de publicar, e
considerar baixar a peça sob demanda se o tamanho pesar. Isso é decisão
de produto da rodada de integração, não desta crate.

## Licenças

O código desta crate segue a licença MIT do RustFin. O `tsnet` e o resto
do `tailscale.com` são BSD-3-Clause, com a concessão de patentes do
projeto, e as dependências transitivas em Go têm licenças próprias, em
geral permissivas. Antes de publicar binário com a peça, gerar o arquivo
de avisos a partir das dependências reais e embarcar junto do app:

```sh
cd crates/rustfin-tailnet/go
go run github.com/google/go-licenses@latest report ./... > ../THIRD_PARTY_NOTICES.generated.csv
```

O resumo manual fica em `THIRD_PARTY_NOTICES.md`. Nada de listar
dependência de cabeça: a lista válida é a gerada na compilação que vai
para o usuário.
