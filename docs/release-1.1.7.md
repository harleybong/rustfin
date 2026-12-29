# RustFin 1.1.7

## Português

- Rede local direto primeiro sempre, no Android e no PC, mesmo com
  o Tailscale embutido ligado. A tailnet vira só reserva, para fora
  de casa. Só endereço que só existe na tailnet tenta o nó primeiro.
- Candidatos de conexão com o endereço da rede local na frente,
  mesmo com a sessão guardada num endereço da tailnet.
- Leitura que falha na rede ou responde erro HTTP tenta a outra
  rota na mesma prova, sem prender a tela no Conectando.
- Timeout de conexão mais curto, 2 segundos, com a reserva ainda
  dentro da mesma tentativa.
- Voltar durante o Conectando cancela a conexão e fica no app, na
  tela de conexão. O foco do voltar nasce garantido e o gesto
  preditivo do Android está ligado no manifesto.
- Cancelar a conexão não é desfeito depois pelo nó da tailnet
  subindo. Ele só tenta de novo quando a conexão ainda é querida.
- Player e downloads seguem a rota que a leitura provou, direto em
  casa sem passar pelo proxy.

## English

- Local network direct first always, on Android and PC, even with
  embedded Tailscale on. The tailnet is backup only, for away from
  home. Only addresses that exist solely on the tailnet try the
  node first.
- Connection candidates put the local network address first, even
  when the saved session points at a tailnet address.
- A read that fails on the network or answers an HTTP error tries
  the other route in the same probe, without holding the screen on
  Connecting.
- Shorter connect timeout, 2 seconds, with the backup route still
  inside the same attempt.
- Back during Connecting cancels the connection and stays in the
  app, on the connect screen. Back focus starts guaranteed and the
  Android predictive back gesture is enabled in the manifest.
- Cancelling the connection is not undone later by the tailnet node
  coming up. It only retries while the connection is still wanted.
- Player and downloads follow the route the read proved, direct at
  home without going through the proxy.

## Español

- Red local directo primero siempre, en Android y en PC, incluso
  con el Tailscale integrado encendido. La tailnet queda solo de
  reserva, para fuera de casa. Solo las direcciones que existen
  únicamente en la tailnet intentan el nodo primero.
- Los candidatos de conexión ponen la dirección de la red local
  primero, incluso con la sesión guardada en una dirección de la
  tailnet.
- Una lectura que falla en la red o responde error HTTP intenta la
  otra ruta en la misma prueba, sin dejar la pantalla en
  Conectando.
- Tiempo de conexión más corto, 2 segundos, con la reserva todavía
  dentro del mismo intento.
- Atrás durante el Conectando cancela la conexión y se queda en la
  app, en la pantalla de conexión. El foco de atrás nace garantizado
  y el gesto predictivo de Android está activado en el manifiesto.
- Cancelar la conexión no se deshace después cuando el nodo de la
  tailnet sube. Solo reintenta mientras la conexión sigue querida.
- El reproductor y las descargas siguen la ruta que la lectura
  probó, directo en casa sin pasar por el proxy.
