//go:build android

package tailnet

// Android nega NETLINK_ROUTE para app comum, então net.Interfaces do Go
// falha com netlinkrib permission denied e o tsnet morre na subida.
// feature/androidbin é a resposta oficial do Tailscale: interface
// sintética por rota de socket UDP de saída, sem netlink e sem rota do
// sistema, mais DNS pelo dnsproxyd do Android.
import _ "tailscale.com/feature/androidbin"
