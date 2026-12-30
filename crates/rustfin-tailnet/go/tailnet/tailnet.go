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
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"time"

	"tailscale.com/ipn"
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
	RouteAll       bool     `json:"route_all"`
	Peers          []peer   `json:"peers"`
	Version        string   `json:"version,omitempty"`
	Error          string   `json:"error,omitempty"`
}

// Node é um nó embutido. Um por processo basta: rustfin-android no
// celular e rustfin-pc no computador.
type peer struct {
	DNSName       string   `json:"dns_name,omitempty"`
	HostName      string   `json:"host_name,omitempty"`
	TailscaleIPs  []string `json:"tailscale_ips"`
	AllowedIPs    []string `json:"allowed_ips"`
	PrimaryRoutes []string `json:"primary_routes"`
	Online        bool     `json:"online"`
}

type Node struct {
	// opMu serializa Start e Stop: ligar e desligar em sequência
	// rápida nunca roda Close e Start ao mesmo tempo no tsnet.
	opMu           sync.Mutex
	mu             sync.Mutex
	srv            *tsnet.Server
	startDone      chan struct{}
	hostname       string
	socksAddr      string
	socksPassword  string
	authURL        string
	verbose        bool
	loginRequested bool
	loginLastTry   time.Time
	loginError     string
	startError     string
	starting       bool
	stopRequested  bool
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
func (n *Node) Start(hostname, stateDir, authKey, controlURL string) (err error) {
	// Panic do tsnet dentro da biblioteca compartilhada derruba o
	// processo inteiro do app. Na borda vira erro comum, a tela
	// mostra o motivo e a rota segue direta.
	defer func() {
		if r := recover(); r != nil {
			n.mu.Lock()
			n.starting = false
			n.startError = fmt.Sprintf("subir o nó tsnet: %v", r)
			n.mu.Unlock()
			err = fmt.Errorf("subir o nó tsnet: %v", r)
		}
	}()
	n.opMu.Lock()
	defer n.opMu.Unlock()
	n.mu.Lock()
	if n.srv != nil || n.starting {
		n.mu.Unlock()
		return nil
	}
	verbose := n.verbose
	n.hostname = hostname
	n.stopped = false
	n.starting = true
	n.stopRequested = false
	n.startError = ""
	n.loginRequested = false
	n.loginLastTry = time.Time{}
	n.loginError = ""
	n.authURL = ""
	n.mu.Unlock()

	if err := os.MkdirAll(stateDir, 0o700); err != nil {
		n.mu.Lock()
		n.starting = false
		n.startError = err.Error()
		n.mu.Unlock()
		return fmt.Errorf("pasta de estado da tailnet: %w", err)
	}
	// Best effort: no Windows a permissão Unix não se aplica e a pasta
	// já fica na área privada do usuário.
	_ = os.Chmod(stateDir, 0o700)
	if err := prepareLogState(stateDir); err != nil {
		n.mu.Lock()
		n.starting = false
		n.startError = err.Error()
		n.mu.Unlock()
		return err
	}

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
	// srv.Start bloqueia esperando o login interativo quando o nó é
	// novo. Rodar em segundo plano deixa o status andar: a tela sai
	// de Subindo o nó para Aguardando login com a URL, ou mostra o
	// erro, em vez de ficar presa sem motivo.
	done := make(chan struct{})
	n.mu.Lock()
	n.startDone = done
	n.mu.Unlock()
	go func() {
		defer close(done)
		defer func() {
			if r := recover(); r != nil {
				n.mu.Lock()
				n.starting = false
				n.startError = fmt.Sprintf("subir o nó tsnet: %v", r)
				n.mu.Unlock()
			}
		}()
		if err := srv.Start(); err != nil {
			n.mu.Lock()
			n.starting = false
			n.startError = fmt.Sprintf("subir o nó tsnet: %v", err)
			n.mu.Unlock()
			return
		}
		// Aceitar rotas de sub-rede de forma explícita. O padrão do
		// Android já é aceitar, mas preferência persistida de uma
		// subida anterior pode ter ficado desligada e o endereço de
		// casa fora do Wi-Fi só responde pela rota anunciada.
		if lc, err := srv.LocalClient(); err == nil {
			ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
			// Só edita quando ainda está desligado. Repetir a
			// escrita a cada subida custava espera em série sem
			// mudar nada depois da primeira vez.
			if prefs, err := lc.GetPrefs(ctx); err != nil || prefs == nil || !prefs.RouteAll {
				_, _ = lc.EditPrefs(ctx, &ipn.MaskedPrefs{
					Prefs:       ipn.Prefs{RouteAll: true},
					RouteAllSet: true,
				})
			}
			cancel()
		}
		addr, proxyCred, _, err := srv.Loopback()
		if err != nil {
			_ = srv.Close()
			n.mu.Lock()
			n.starting = false
			n.startError = fmt.Sprintf("abrir o SOCKS5 local: %v", err)
			n.mu.Unlock()
			return
		}
		n.mu.Lock()
		n.starting = false
		if n.stopRequested {
			n.mu.Unlock()
			_ = srv.Close()
			return
		}
		n.srv = srv
		n.socksAddr = addr
		n.socksPassword = proxyCred
		n.mu.Unlock()
	}()
	return nil
}

// prepareLogState dá ao logpolicy do Tailscale um lugar seguro dentro
// da pasta privada do app. No Android não existe cache do usuário nem
// /tmp gravável na jaula, e sem isso a subida morre com no safe place
// found to store log state, mesmo com Dir gravável. TS_LOGS_DIR só é
// honrado se a pasta já existir, então ela é criada antes. Upload de
// log fica desligado: nó pessoal não manda diagnóstico para fora.
func prepareLogState(stateDir string) error {
	logsDir := filepath.Join(stateDir, "logs")
	cacheDir := filepath.Join(stateDir, "cache")
	tmpDir := filepath.Join(stateDir, "tmp")
	for _, dir := range []string{logsDir, cacheDir, tmpDir} {
		if err := os.MkdirAll(dir, 0o700); err != nil {
			return fmt.Errorf("pasta de log da tailnet: %w", err)
		}
		_ = os.Chmod(dir, 0o700)
	}
	env := map[string]string{
		"TS_LOGS_DIR":           logsDir,
		"TS_NO_LOGS_NO_SUPPORT": "1",
	}
	// Reserva para o restante do backend, só quando o ambiente não
	// oferece lugar utilizável, como na jaula do Android. No PC o
	// ambiente válido do usuário fica intacto.
	if home := os.Getenv("HOME"); home == "" || home == "/" {
		env["HOME"] = stateDir
	}
	if os.Getenv("TMPDIR") == "" {
		env["TMPDIR"] = tmpDir
	}
	if os.Getenv("XDG_CACHE_HOME") == "" {
		env["XDG_CACHE_HOME"] = cacheDir
	}
	for key, value := range env {
		if err := os.Setenv(key, value); err != nil {
			return fmt.Errorf("ambiente de log da tailnet: %w", err)
		}
	}
	return nil
}

// Stop encerra o nó. O estado persistente fica na pasta, então o próximo
// Start volta logado.
func (n *Node) Stop() (err error) {
	defer func() {
		if r := recover(); r != nil {
			err = fmt.Errorf("parar o nó tsnet: %v", r)
		}
	}()
	n.opMu.Lock()
	defer n.opMu.Unlock()
	n.mu.Lock()
	starting := n.starting
	done := n.startDone
	n.stopRequested = true
	n.mu.Unlock()
	if starting && done != nil {
		// Desligar no meio da subida: espera a goroutine assentar
		// antes do Close, com teto. Se estourar, stopRequested faz
		// a goroutine fechar o servidor assim que ele subir.
		select {
		case <-done:
		case <-time.After(15 * time.Second):
			n.mu.Lock()
			n.stopped = true
			n.socksAddr = ""
			n.socksPassword = ""
			n.authURL = ""
			n.mu.Unlock()
			return nil
		}
	}
	n.mu.Lock()
	srv := n.srv
	n.srv = nil
	n.socksAddr = ""
	n.socksPassword = ""
	n.authURL = ""
	n.stopped = true
	n.stopRequested = true
	n.mu.Unlock()
	if srv == nil {
		return nil
	}
	return srv.Close()
}

// StatusJSON devolve o status atual em JSON, pronto para o lado Rust.
func (n *Node) StatusJSON() (out string) {
	defer func() {
		if r := recover(); r != nil {
			out = `{"protocol":1,"state":"error","enabled":true,"hostname":"","tailscale_ips":[],"health":[],"error":"status do nó falhou"}`
		}
	}()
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
		Peers:          []peer{},
	}
	if n.socksAddr != "" {
		st.Socks5User = "tsnet"
	}
	stopped := n.stopped
	startError := n.startError
	n.mu.Unlock()

	if srv == nil {
		if stopped {
			st.State = "stopped"
		} else if startError != "" {
			st.State = "error"
			st.Error = startError
		} else if st.AuthURL != "" {
			st.State = "needs_login"
			st.LoginCode = loginCode(st.AuthURL)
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
	backend, err := lc.Status(ctx)
	if err != nil {
		// Backend ainda subindo: a tela mostra "conectando" e o tráfego
		// do servidor segue direto até o nó ficar rodando.
		st.State = "starting"
		st.Error = err.Error()
		return st
	}

	st.BackendState = backend.BackendState
	if prefs, err := lc.GetPrefs(ctx); err == nil && prefs != nil {
		st.RouteAll = prefs.RouteAll
	}
	for _, pr := range backend.Peer {
		if pr == nil {
			continue
		}
		item := peer{DNSName: strings.TrimSuffix(pr.DNSName, "."), HostName: pr.HostName, Online: pr.Online, TailscaleIPs: []string{}, AllowedIPs: []string{}, PrimaryRoutes: []string{}}
		for _, ip := range pr.TailscaleIPs {
			item.TailscaleIPs = append(item.TailscaleIPs, ip.String())
		}
		if pr.AllowedIPs != nil {
			for _, prefix := range pr.AllowedIPs.All() {
				item.AllowedIPs = append(item.AllowedIPs, prefix.String())
			}
		}
		if pr.PrimaryRoutes != nil {
			for _, prefix := range pr.PrimaryRoutes.All() {
				item.PrimaryRoutes = append(item.PrimaryRoutes, prefix.String())
			}
		}
		st.Peers = append(st.Peers, item)
	}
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
		if st.AuthURL == "" {
			n.requestInteractiveLogin(lc)
			n.mu.Lock()
			if n.loginError != "" {
				st.Error = n.loginError
			}
			n.mu.Unlock()
		}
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

// requestInteractiveLogin pede a URL de login e repete a cada 30
// segundos enquanto ela não aparece. O contexto não pode ter prazo
// curto: cancelar no meio aborta a busca da chave do servidor de
// coordenação e o nó fica sem URL para sempre, provado em teste com
// estado limpo. Erro fica guardado para a tela mostrar o motivo.
func (n *Node) requestInteractiveLogin(lc interface {
	StartLoginInteractive(context.Context) error
}) {
	n.mu.Lock()
	if n.loginRequested && time.Since(n.loginLastTry) < 30*time.Second {
		n.mu.Unlock()
		return
	}
	n.loginRequested = true
	n.loginLastTry = time.Now()
	n.mu.Unlock()
	go func() {
		err := lc.StartLoginInteractive(context.Background())
		n.mu.Lock()
		if err != nil {
			n.loginError = err.Error()
			n.loginRequested = false
		} else {
			n.loginError = ""
		}
		n.mu.Unlock()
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
