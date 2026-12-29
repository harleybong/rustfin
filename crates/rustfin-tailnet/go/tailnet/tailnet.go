// Package tailnet embute um nó Tailscale oficial, via tsnet, dentro do
// RustFin. O mesmo pacote serve ao sidecar do PC, à biblioteca
// compartilhada do Android e ao binding gomobile: a superfície exportada
// usa só tipos simples de propósito.
//
// O nó tem nome próprio na tailnet, estado persistente em pasta privada
// do app e expõe um SOCKS5 só em loopback, com usuário e senha gerados a
// cada subida pelo próprio tsnet. Nada aqui muda a rede do sistema, não
// pede root nem VPN do Android e não depende do aplicativo do Tailscale
// instalado no aparelho.
package tailnet

import (
	"context"
	"encoding/json"
	"fmt"
	"log"
	"os"
	"regexp"
	"strings"
	"sync"
	"time"

	"tailscale.com/tsnet"
)

// status é o retrato do nó em JSON, o mesmo formato lido pelo lado Rust
// em Status::parse_json. A senha do SOCKS5 só existe em memória e no
// canal local entre este código e o app. Nunca persistir nem logar.
// Tipo não exportado de propósito: campo de lista de textos não passa
// no gomobile, e a superfície exportada fica só com tipos simples.
type status struct {
	Protocol       int      `json:"protocol"`
	State          string   `json:"state"`
	Enabled        bool     `json:"enabled"`
	Hostname       string   `json:"hostname"`
	BackendState   string   `json:"backend_state,omitempty"`
	AuthURL        string   `json:"auth_url,omitempty"`
	LoginCode      string   `json:"login_code,omitempty"`
	Socks5Addr     string   `json:"socks5_addr,omitempty"`
	Socks5User     string   `json:"socks5_user,omitempty"`
	Socks5Password string   `json:"socks5_password,omitempty"`
	TailscaleIPs   []string `json:"tailscale_ips"`
	SelfDNSName    string   `json:"self_dns_name,omitempty"`
	TailnetName    string   `json:"tailnet_name,omitempty"`
	MagicDNSSuffix string   `json:"magic_dns_suffix,omitempty"`
	Health         []string `json:"health"`
	Version        string   `json:"version,omitempty"`
	Error          string   `json:"error,omitempty"`
}

// Node é um nó embutido. Um por processo basta: rustfin-android no
// celular e rustfin-pc no computador.
type Node struct {
	mu             sync.Mutex
	srv            *tsnet.Server
	hostname       string
	socksAddr      string
	socksPassword  string
	authURL        string
	verbose        bool
	loginRequested bool
	stopped        bool
}

func NewNode() *Node {
	return &Node{stopped: true}
}

// SetVerbose liga o log detalhado do backend no stderr. O padrão é
// silêncio, e a URL de login nunca vai para o log.
func (n *Node) SetVerbose(verbose bool) {
	n.mu.Lock()
	defer n.mu.Unlock()
	n.verbose = verbose
}

// Start sobe o nó com estado persistente em stateDir. Sem authKey, o
// login é interativo: a URL aparece no status para a tela mostrar, com o
// código final dela. Com o estado já logado de uma subida anterior, o
// nó volta sozinho, sem pedir login de novo.
func (n *Node) Start(hostname, stateDir, authKey, controlURL string) error {
	n.mu.Lock()
	if n.srv != nil {
		n.mu.Unlock()
		return nil
	}
	verbose := n.verbose
	n.hostname = hostname
	n.stopped = false
	n.loginRequested = false
	n.authURL = ""
	n.mu.Unlock()

	if err := os.MkdirAll(stateDir, 0o700); err != nil {
		return fmt.Errorf("pasta de estado da tailnet: %w", err)
	}
	// Best effort: no Windows a permissão Unix não se aplica e a pasta
	// já fica na área privada do usuário.
	_ = os.Chmod(stateDir, 0o700)

	srv := &tsnet.Server{
		Dir:        stateDir,
		Hostname:   hostname,
		AuthKey:    authKey,
		ControlURL: controlURL,
		// Nó permanente, não efêmero: ele continua na lista da tailnet
		// entre aberturas do app, como um aparelho de verdade.
		Ephemeral: false,
		UserLogf:  n.captureUserLog,
	}
	if verbose {
		srv.Logf = log.New(os.Stderr, "[rustfin-tailnet] ", log.LstdFlags).Printf
	}
	if err := srv.Start(); err != nil {
		return fmt.Errorf("subir o nó tsnet: %w", err)
	}
	// Loopback do tsnet: SOCKS5 em 127.0.0.1 com usuário "tsnet" e senha
	// gerada na hora. A credencial da LocalAPI que vem junto é descartada
	// de propósito, o app não precisa dela e ela não sai daqui.
	addr, proxyCred, _, err := srv.Loopback()
	if err != nil {
		_ = srv.Close()
		return fmt.Errorf("abrir o SOCKS5 local: %w", err)
	}

	n.mu.Lock()
	n.srv = srv
	n.socksAddr = addr
	n.socksPassword = proxyCred
	n.mu.Unlock()
	return nil
}

// Stop encerra o nó. O estado persistente fica na pasta, então o próximo
// Start volta logado.
func (n *Node) Stop() error {
	n.mu.Lock()
	srv := n.srv
	n.srv = nil
	n.socksAddr = ""
	n.socksPassword = ""
	n.authURL = ""
	n.stopped = true
	n.mu.Unlock()
	if srv == nil {
		return nil
	}
	return srv.Close()
}

// StatusJSON devolve o status atual em JSON, pronto para o lado Rust.
func (n *Node) StatusJSON() string {
	raw, err := json.Marshal(n.status())
	if err != nil {
		return `{"protocol":1,"state":"error","enabled":true,"hostname":"","tailscale_ips":[],"health":[],"error":"status ilegível"}`
	}
	return string(raw)
}

func (n *Node) status() status {
	n.mu.Lock()
	srv := n.srv
	st := status{
		Protocol:       1,
		Enabled:        true,
		Hostname:       n.hostname,
		Socks5Addr:     n.socksAddr,
		Socks5Password: n.socksPassword,
		AuthURL:        n.authURL,
		TailscaleIPs:   []string{},
		Health:         []string{},
	}
	if n.socksAddr != "" {
		st.Socks5User = "tsnet"
	}
	stopped := n.stopped
	n.mu.Unlock()

	if srv == nil {
		if stopped {
			st.State = "stopped"
		} else {
			st.State = "starting"
		}
		st.Socks5Addr = ""
		st.Socks5User = ""
		st.Socks5Password = ""
		return st
	}

	lc, err := srv.LocalClient()
	if err != nil {
		st.State = "error"
		st.Error = err.Error()
		return st
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	backend, err := lc.StatusWithoutPeers(ctx)
	if err != nil {
		// Backend ainda subindo: a tela mostra "conectando" e o tráfego
		// do servidor segue direto até o nó ficar rodando.
		st.State = "starting"
		st.Error = err.Error()
		return st
	}

	st.BackendState = backend.BackendState
	st.Version = backend.Version
	st.Health = append(st.Health, backend.Health...)
	for _, ip := range backend.TailscaleIPs {
		st.TailscaleIPs = append(st.TailscaleIPs, ip.String())
	}
	if backend.Self != nil {
		st.SelfDNSName = strings.TrimSuffix(backend.Self.DNSName, ".")
	}
	if backend.CurrentTailnet != nil {
		st.TailnetName = backend.CurrentTailnet.Name
		st.MagicDNSSuffix = backend.CurrentTailnet.MagicDNSSuffix
	}
	if backend.AuthURL != "" {
		st.AuthURL = backend.AuthURL
	}

	switch backend.BackendState {
	case "Running":
		st.State = "running"
		st.AuthURL = ""
		n.mu.Lock()
		n.authURL = ""
		n.mu.Unlock()
	case "NeedsLogin", "NeedsMachineAuth", "NoState":
		st.State = "needs_login"
		n.requestInteractiveLogin(lc)
	case "Starting":
		st.State = "starting"
	case "Stopped":
		st.State = "stopped"
	default:
		st.State = "starting"
	}
	st.LoginCode = loginCode(st.AuthURL)
	return st
}

// requestInteractiveLogin pede a URL de login uma única vez por subida.
// Sem isso, um nó novo pode ficar esperando sem URL para a tela mostrar.
func (n *Node) requestInteractiveLogin(lc interface {
	StartLoginInteractive(context.Context) error
}) {
	n.mu.Lock()
	if n.loginRequested {
		n.mu.Unlock()
		return
	}
	n.loginRequested = true
	n.mu.Unlock()
	go func() {
		ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
		defer cancel()
		_ = lc.StartLoginInteractive(ctx)
	}()
}

var urlPattern = regexp.MustCompile(`https?://[^\s"']+`)

// captureUserLog guarda a URL de login que o tsnet anuncia e descarta o
// resto. A URL é credencial de entrada do nó, então ela vai só para o
// status local, nunca para log.
func (n *Node) captureUserLog(format string, args ...any) {
	line := fmt.Sprintf(format, args...)
	url := urlPattern.FindString(line)
	if url == "" {
		return
	}
	n.mu.Lock()
	n.authURL = strings.TrimRight(url, ".,)")
	n.mu.Unlock()
}

// loginCode é o trecho final da URL de login, o código que a tela mostra
// junto do botão de abrir a URL.
func loginCode(authURL string) string {
	if authURL == "" {
		return ""
	}
	path := strings.SplitN(authURL, "?", 2)[0]
	path = strings.SplitN(path, "#", 2)[0]
	path = strings.TrimRight(path, "/")
	if i := strings.LastIndex(path, "/"); i >= 0 {
		return path[i+1:]
	}
	return ""
}
