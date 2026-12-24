# Empacotamento webOS do RustFin

Pacote único para webOS 4.x até 26, com 3.x como bônus sem promessa e
1.x e 2.x fora. A TV de referência é a LG 65UK6500 com webOS 4.4 e
Chromium 53, por isso a interface é ES5 conservadora e o CSS evita
blur, grid moderno, escala ao focar e animação pesada.

## Como montar o IPK

Compile o binário Rust para a TV (armv7, glibc antiga da meta) e passe o
caminho para o script:

```sh
./montar-ipk.sh <caminho-do-binario-rust> [pasta-de-saida]
```

Sem argumento, o script procura o binário nos lugares padrão de
compilação e falha com o motivo claro se não achar. A saída padrão é
`crates/rustfin-webos/dist/`, com:

- `app.rustfin.webos_1.0.0_arm.ipk`, o pacote instalável.
- `rustfin-1.0.0-webos.zip`, o zip com o IPK dentro, formato de entrega.

O script não depende de ares-package. O IPK é montado como arquivo ar
com `debian-binary`, `control.tar.gz` e `data.tar.gz`, usando tar e
python3 da máquina de compilação.

## O que vai dentro

```text
usr/palm/applications/app.rustfin.webos/
  appinfo.json     id app.rustfin.webos, título RustFin, versão 1.0.0
  index.html       lançador: sobe o serviço e redireciona para a interface
  icon.png         80x80, do asset do PC
  largeIcon.png    130x130, do asset do PC
usr/palm/services/app.rustfin.webos.service/
  services.json    declaração do serviço JS, padrão webosbrew
  package.json
  index.js         serviço JS mínimo, só lança e vigia o binário Rust
  rustfin-webos    binário Rust com a interface embutida
```

Ao abrir, o lançador chama `luna://app.rustfin.webos.service/start`,
espera `GET http://127.0.0.1:18097/api/health` responder e redireciona
para `http://127.0.0.1:18097/`, onde o serviço Rust serve a interface e
a API local. O contrato da API está em `../ui/CONTRATO.md`.

## Limites honestos

- Nada foi instalado nem testado numa TV de verdade nesta etapa. O IPK
  foi montado e conferido por estrutura, e a interface foi auditada em
  Chromium headless em 1920x1080 com dados fictícios.
- O serviço JS segue o padrão webosbrew conhecido, mas a chamada Luna e
  o ciclo de vida na TV só a TV confirma.
- Atualização dentro do app avisa e mostra o caminho de download. Quem
  instala o pacote novo é o modo desenvolvedor ou a loja da TV, nunca o
  serviço por conta própria.
