# RustFin PC, empacotamento Windows

Infraestrutura pronta em 2026-12-24, sem mexer no código do app.
Quando isto foi escrito o crate `crates/rustfin-pc` ainda não
existia, então o `build.rs` e os manifestos ficaram nesta pasta.
A frente do app criou o crate em seguida, com `build.rs` próprio
via embed-resource e manifesto já pedindo controles comuns
versão 6. Os arquivos daqui ficam como rota provada de reserva,
a do Perin, caso o caminho do embed-resource colida no link.exe
do MSVC na compilação real. Nada aqui foi compilado nem
publicado: compilar e testar no Windows real é a etapa seguinte.

## Arquivos

- `scripts/baixar-libmpv.ps1`: baixa o libmpv fixado, confere o
  SHA-256 e deixa `libmpv-2.dll` e `licencas-libmpv/` na pasta de
  destino.
- `installer/rustfin.iss`: instalador Inno Setup 6, só para o
  usuário atual, sem administrador.
- `installer/rustfin.ico`: ícone do PC, gerado por
  `scripts/pc/gerar-icone.py` a partir do mesmo desenho do
  Android, ampliado para ficar legível na bandeja.
- `.github/workflows/pc.yml`: CI do PC, separado de `ci.yml` e
  `release.yml`, que não foram alterados.
- `scripts/pc/build.rs`, `manifest.xml` e `manifest.rc`: recursos
  do executável, para copiar para o crate.
- `scripts/pc/conferir-importacoes.ps1`: confere DLLs importadas
  e manifesto embutido antes de empacotar.

## libmpv, fonte, versão e licença

Fonte conferida em 2026-12-24 na página de instalação do mpv,
https://mpv.io/installation/, que lista as builds Windows do
shinchiro como primeira opção e avisa que os pacotes Windows são
builds de terceiros, exceto as de CI do próprio projeto, voltadas
para teste. A build fixada é a release mais recente do shinchiro
na data da conferência:

- Release `20261210`, arquivo
  `mpv-dev-x86_64-20261210-git-afd386480c.7z`, variante x86_64
  comum, sem o sufixo v3, para não exigir AVX2.
- URL:
  https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z
- SHA-256:
  `9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5`,
  digest publicado na própria release e conferido no download.
- mpv `v0.42.0-269-gafd386480`, FFmpeg `N-129782-ga08586ab6`
  dentro da DLL.
- O arquivo traz só `libmpv-2.dll`, `libmpv.dll.a` e
  `include/mpv/*.h`, conferido na listagem. Sem textos de
  licença dentro, por isso o script gera `licencas-libmpv/` com o
  aviso de origem e licença. Headers e import library ficam
  fora: o app carrega a DLL em runtime e não liga contra o
  libmpv na compilação.

Licença: esta build é GPL versão 3 no conjunto da DLL. O FFmpeg
embutido é compilado com `--enable-gpl` e `--enable-version3`, e
componentes como x264 e x265 são GPL. O RustFin em si continua
MIT, mas distribuir o zip ou o instalador com esta DLL exige
cumprir a GPLv3 para a DLL, incluindo oferecer o código fonte
correspondente dela. Isso ainda não está resolvido e é decisão
antes do lançamento, com três caminhos conhecidos:

1. Publicar o fonte correspondente da DLL junto da release, ou
   oferta escrita válida, mantendo a build do shinchiro.
2. Trocar para uma build LGPL do libmpv. O próprio projeto mpv
   publica variantes GPL e LGPL na release rolante de
   desenvolvimento, e há builds LGPL de terceiros, mas release
   rolante muda o arquivo e o hash sem aviso, o que quebra o
   pin deste script, e build de terceiro com retenção curta
   some do ar. Trocar exige conferir fonte, hash e recursos da
   DLL nova, porque a LGPL desliga componentes GPL.
3. Compilar o libmpv na própria CI, com a receita e as versões
   registradas, o que resolve fonte e pin de uma vez e custa o
   tempo de build do mpv e do FFmpeg a cada release.

Releases antigas do shinchiro podem sair do ar. Se o download
passar a dar 404, o caminho é atualizar o pin inteiro no script,
URL, versão e hash conferidos na release nova, nunca só a URL.

## Como o zip e o instalador são montados

O workflow `pc.yml` roda em `windows-latest`:

1. Compila `cargo build --release --locked -p rustfin-pc`.
2. Monta `dist-pc/RustFin/` com `RustFin.exe` (aceita o binário
   saindo como `RustFin.exe` ou `rustfin-pc.exe` e renomeia),
   `rustfin.ico` e `LICENSE-RustFin.txt`.
3. Roda `scripts/baixar-libmpv.ps1 -Destino dist-pc/RustFin`,
   que põe `libmpv-2.dll` ao lado do executável e
   `licencas-libmpv/` com o aviso.
4. Roda `scripts/pc/conferir-importacoes.ps1` no executável:
   reprova se importar `libmpv-2.dll` na ligação, se importar
   DLL fora do Windows ou se o manifesto embutido não pedir
   controles comuns versão 6.
5. Compila `installer/rustfin.iss` com o ISCC da imagem do
   runner, com reserva fixada pelo Chocolatey, gerando
   `dist-pc/RustFin-<versão>-windows-instalador.exe`. A versão
   vem da tag, ou do `Cargo.toml` do workspace fora de tag.
6. Copia o instalador para `dist-pc/RustFin/instalador/` e zipa
   a pasta como `dist-pc/rustfin-<versão>-windows.zip`. O zip de
   entrega carrega o programa portátil na raiz e o instalador
   dentro, executável solto nunca é entrega.
7. Sobe zip e instalador como artifact `rustfin-windows`. Em
   tag `v*`, um segundo job com permissão de escrita baixa o
   artifact e anexa os dois arquivos na release da tag, criando
   a release se ela ainda não existir. A tag entra sempre por
   variável de ambiente. Actions fixadas por hash, workflow
   validado com actionlint e zizmor sem achados.

O instalador instala em `%LOCALAPPDATA%\Programs\RustFin`, sem
administrador, com grupo RustFin no menu Iniciar, atalho
principal e atalhos pesquisáveis por função nos três idiomas,
Filmes séries e Jellyfin, Movies TV shows and Jellyfin e
Películas series y Jellyfin, atalho de área de trabalho opcional
e desinstalar limpo de programa, atalhos e registro. Os dados em
`%APPDATA%\RustFin` ficam na desinstalação, de propósito.
AppUserModelID `app.rustfin` gravado nos atalhos e registrado em
`HKCU\Software\Classes\AppUserModelId`, para notificação e barra
de tarefas saírem como RustFin com ícone.

## Checklist para a frente do app integrar

Sem isto o pacote não abre ou abre errado, na ordem:

1. O crate já tem `build.rs`, `assets/manifest.xml`,
   `assets/rustfin.rc` e ícone próprios, com controles comuns
   versão 6 no manifesto. Conferir na primeira compilação MSVC
   real se o manifesto pelo embed-resource não colide no
   link.exe. Se colidir, trocar pela rota provada do Perin que
   está em `scripts/pc/build.rs`, `manifest.xml` e
   `manifest.rc`, copiando os três para a raiz do crate e o
   `installer/rustfin.ico` para `assets/rustfin.ico`. Manter a
   versão dos manifestos igual à do crate ao trocar de versão.
   O ícone do instalador e o do crate hoje são arquivos
   diferentes: escolher um só desenho e usar o mesmo arquivo
   nos dois lugares, para janela, bandeja, atalho e instalador
   mostrarem o mesmo RustFin.
2. GPUI sem a feature `windows-manifest`, senão o manifesto do
   GPUI colide com o nosso no link.exe, erro CVT1100 já visto no
   Perin. O manifesto único é o de controles comuns versão 6,
   sem o qual o GPUI importa TaskDialogIndirect do comctl32
   antigo e o app nem abre.
3. No `main.rs`, `#![cfg_attr(windows, windows_subsystem =
   "windows")]` para não abrir janela de console.
4. Antes de criar a aplicação GPUI no Windows, definir
   `GPUI_DISABLE_DIRECT_COMPOSITION=1`, lição da moldura
   transparente fantasma do Farol e do Perin.
5. AppUserModelID igual no app e no instalador, senão a
   notificação e a barra de tarefas não casam com os atalhos.
   Hoje estão diferentes: o instalador usa `app.rustfin`, o
   mesmo pacote do Android, e o crate nasceu com outro AUMID.
   Alinhar os dois para um só antes de lançar, de preferência
   `app.rustfin` nos dois lados. O mutex de instância única do
   crate, `RustFin-instancia-unica`, já é o que o instalador usa
   no AppMutex para fechar o app aberto antes de atualizar.
   Segunda abertura traz a janela existente para a frente, sem
   processo novo.
6. Carregar o `libmpv-2.dll` da pasta do próprio executável,
   pelo caminho do `current_exe`, nunca da pasta de trabalho nem
   do PATH. Se a DLL faltar ou não carregar, mostrar o motivo
   nos três idiomas dentro do app, sem fechar em silêncio.
7. Janela de PC de verdade, sem tela cheia nem maximizar, barra
   inteligente e animações no padrão dos outros apps, três
   idiomas e auditoria visual tela por tela antes de entregar.
8. Conferir o executável final com
   `scripts/pc/conferir-importacoes.ps1` e testar o ciclo
   completo no PC real: instalar sem administrador, abrir pelo
   atalho pesquisável, reproduzir com o libmpv ao lado, fechar,
   reabrir, atualizar por cima e desinstalar.

## Segredos de assinatura do Android, estado

Os três segredos que o `release.yml` espera,
`RUSTFIN_KEYSTORE_BASE64`, `RUSTFIN_KEYSTORE_PASSWORD` e
`RUSTFIN_KEY_PASSWORD`, ainda não estão configurados no GitHub.
Não há rota sem navegador a partir daqui, plainly: o conector do
GitHub não tem ferramenta de segredos de repositório, só leitura
e escrita de código, issues e pull requests, e o `gh` local não
está logado em conta nenhuma. A API de segredos do GitHub exige
token com administração do repositório, e token nenhum deve
passar pelo chat.

Caminhos que destravam, qualquer um deles com o agente
principal ou com o dono da conta:

1. Interface web do GitHub, em Settings, Secrets and variables,
   Actions, colando os valores dos arquivos locais em
   `signing/`, com permissão 600, sem expor valor em conversa.
2. Login do `gh` feito pelo dono da conta nesta máquina, depois
   `gh secret set` lendo cada valor direto do arquivo local,
   sem imprimir. O login do `gh` é fluxo de navegador, por isso
   não foi feito aqui.

Até lá, a release Android automática não assina: ou a release
sai manual com o zip local, como a 1.0.0, ou os segredos entram
antes da próxima tag. Conferir também qual arquivo de senha é o
da keystore e qual é o da chave antes de colar, porque os nomes
locais não dizem isso sozinhos e trocar os dois reprova a
assinatura no CI.

## O que falta para lançar o PC

1. O crate `rustfin-pc` em GPUI, com o checklist acima aplicado.
2. Decisão e cumprimento da licença do libmpv, fonte
   correspondente da DLL ou troca de build.
3. Compilação local primeiro, na ordem combinada, depois CI
   verde no `pc.yml`, com o conferidor de importações passando.
4. Teste real no PC: instalar, abrir, login, reproduzir,
   atualizar por cima e desinstalar, nos três idiomas.
5. Segredos de assinatura do Android configurados antes da
   próxima tag, se a mesma tag for lançar Android e PC juntos.
6. Atualização dentro do app no PC apontando para o zip ou o
   instalador da release, com progresso e tentar de novo, no
   padrão dos outros apps. Ainda não desenhado aqui.
