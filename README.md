# RustFin

[Português](README.md) · [English](README.en.md) · [Español](README.es.md)

Cliente Jellyfin e Ferrofin em Rust para Android, PC (Windows) e
webOS (TV LG), sem cliente web embutido e sem ser só casca.

- Android: interface desenhada em Rust com Slint, Media3 com
  ExoPlayer só como motor de reprodução controlado pelo Rust.
- PC: interface em Rust com GPUI, libmpv como motor de reprodução.
- webOS: núcleo e serviço Rust rodando na TV, com interface web
  própria mínima e leve para o motor do webOS.

As três telas compartilham o mesmo núcleo Rust, com a cara e o
comportamento do Jellyfin.

## O que faz

- Descoberta de servidores na rede local, servidores lembrados e
  conexão automática opcional ao último servidor, com queda entre
  rede local e Tailscale quando um endereço não responde.
- Tailscale embutido opcional no Android e no PC, com nó próprio
  na tailnet, sem VPN do sistema e sem depender do app do
  Tailscale. Desligado por padrão. A rede local tenta direto
  primeiro sempre e o nó fica só de reserva, para fora de casa.
- Início com continuar assistindo, próximos episódios e adicionados
  recentemente, biblioteca em grade, busca conforme digita e
  detalhes com elenco, temporadas e episódios.
- Player com continuar de onde parou, faixas de áudio e legenda,
  qualidade, velocidade e tela cheia. Direct play quando o aparelho
  decodifica e transcode do servidor como reserva.
- Downloads para assistir offline, com pausa e retomada.
- Perfis com troca de usuário sem sair do servidor.
- Temas claro, escuro e OLED, tablet a partir de 600dp, barra
  inferior flutuante inteligente e voltar dentro do app.
- Atualização dentro do app baixando a release do GitHub.
- Português, inglês e espanhol, seguindo o idioma do sistema com
  opção manual nos Ajustes.


## Compilar

```sh
cargo test
cargo build -p rustfin-android
```

O APK arm64 assinado sai dos scripts em `scripts/`, com a biblioteca
Rust compilada pelo cargo-ndk, o dex do Media3 e a montagem com
aapt2, zipalign de página de 16 KB e apksigner. A release do GitHub
traz o APK dentro de um zip.

## Licença

MIT. O RustFin é um cliente independente, sem código, logo ou arte
do Jellyfin, e não é afiliado ao projeto Jellyfin.
