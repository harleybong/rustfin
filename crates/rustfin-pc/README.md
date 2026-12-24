# RustFin PC

Interface de PC do RustFin em GPUI, espelhada com o Android 1.0.0:
conexão com descoberta na rede local e servidores lembrados, home com
Minhas mídias, Continuar assistindo, Próximos episódios e Adicionados
recentemente, biblioteca em grade virtualizada, busca conforme digita,
detalhes com seletores de áudio e legenda, temporadas e elenco,
player libmpv, downloads offline com retomada, perfis, Ajustes
completos, três idiomas e temas claro, escuro e OLED.

## Player

O libmpv é carregado em runtime, sem link em tempo de compilação.
No Windows, coloque `libmpv-2.dll` ao lado do `RustFin.exe` ou
instale o mpv; o vídeo embute numa janela filha entre as barras. No
Linux, `libmpv.so.2` do sistema, com wid X11 quando disponível e
janela própria do mpv como reserva. Sem a biblioteca, o player
mostra o motivo nos três idiomas com tentar de novo, nunca crash.
A variável `RUSTFIN_LIBMPV` aponta um caminho específico.

## Modo demonstração

Sem servidor, com dados de exemplo e capas em gradiente:

```sh
RUSTFIN_DEMO=1 cargo run -p rustfin-pc
```

Saída visível na barra superior. Para auditoria visual,
`RUSTFIN_LANG=pt|en|es`, `RUSTFIN_THEME=dark|light|oled` e
`RUSTFIN_PAGE=home|library|details|player|search|downloads|settings|connect`
combinam com o demo.

## Janela

Redimensionável e minimizável, sem maximizar e sem tela cheia fora
do player. Fechar vai para a bandeja no Windows, com instância
única trazendo a janela existente e janela escondida que nunca
ressuscita com mudança de tela. No Linux, fechar minimiza e a
segunda abertura traz a janela de volta, reserva declarada por não
haver bandeja portátil no GPUI.

## Notas de compilação

- GPUI 0.2.2 do crates.io, sem vendor. As correções de janela do
  Perin são compensadas aqui com vigia própria de visibilidade,
  ocultação de janelas auxiliares e manipulação Win32 direta.
- O workspace tem patch local do crate xattr em
  `vendor/xattr`: o xattr 0.2.3 publicado referencia `libc::ENOATTR`,
  removido do libc atual, e quebra o GPUI no Linux por zed-async-tar.
  O substituto é mínimo, só a API usada.
- No Linux o GPUI 0.2.2 não expõe o handle X11 da janela
  (`window_handle` é `unimplemented` e panica), então o wid fica
  zero e o mpv abre janela própria. No Windows o vídeo é embutido
  em janela filha entre as barras.
