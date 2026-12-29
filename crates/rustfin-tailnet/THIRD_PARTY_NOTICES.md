# Avisos de terceiros

O código do RustFin, incluindo esta crate, é MIT, ver o `LICENSE` na
raiz do repositório.

## Tailscale e tsnet

O nó embutido usa o pacote oficial `tailscale.com/tsnet`, do projeto
Tailscale, na versão fixada em `go/go.mod`. O código do Tailscale é
distribuído sob a licença BSD-3-Clause, com a concessão de patentes do
arquivo `PATENTS` do projeto:

```text
Copyright (c) Tailscale Inc & AUTHORS

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

O nome Tailscale é marca do projeto. O RustFin usa o nome só para dizer
com o que ele conversa, sem sugerir endosso.

## Dependências transitivas em Go

O `tsnet` traz dependências próprias, como a pilha de rede em espaço de
usuário e a implementação do WireGuard em Go, cada uma com a sua
licença, em geral permissiva. A lista válida é a da compilação que vai
para o usuário, gerada e conferida antes de publicar, como manda o
README desta crate. Este arquivo não lista dependência de cabeça para
não ficar desatualizado em silêncio.
