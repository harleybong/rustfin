# RustFin

[Português](README.md) · [English](README.en.md) · [Español](README.es.md)

Cliente Jellyfin e Ferrofin em Rust para Android, sem cliente web
embutido e sem ser só casca. A interface inteira é desenhada em Rust
com Slint, com a cara e o comportamento do Jellyfin, e o Media3 com
ExoPlayer entra só como motor de reprodução controlado pelo Rust.

## O que faz

- Descoberta de servidores na rede local, servidores lembrados e
  conexão automática opcional ao último servidor, com queda entre
  rede local e Tailscale quando um endereço não responde.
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

PC e webOS entram depois da 1.0 Android, com o mesmo núcleo Rust.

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
