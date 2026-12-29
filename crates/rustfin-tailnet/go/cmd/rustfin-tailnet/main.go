// Sidecar do PC: o nó tsnet em processo filho do RustFin.
//
// Protocolo com o app, uma linha JSON por vez:
//   entrada:  {"cmd":"status"} e {"cmd":"shutdown"}
//   saída:    status JSON a cada mudança, no formato do pacote tailnet
//
// A chave de autenticação opcional vem da variável de ambiente
// RUSTFIN_TAILNET_AUTH_KEY, fora da linha de comando. Sem ela, o login é
// interativo pela URL que o status entrega.
package main

import (
	"bufio"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"os/signal"
	"syscall"
	"time"

	"rustfin.local/tailnet/tailnet"
)

type command struct {
	Cmd string `json:"cmd"`
}

func main() {
	hostname := flag.String("hostname", "rustfin-pc", "nome do nó na tailnet")
	stateDir := flag.String("state-dir", "", "pasta persistente do estado do nó")
	controlURL := flag.String("control-url", "", "URL do servidor de coordenação, vazio usa o padrão")
	verbose := flag.Bool("verbose", false, "log detalhado do backend no stderr")
	flag.Parse()

	if *stateDir == "" {
		fmt.Fprintln(os.Stderr, "rustfin-tailnet: falta --state-dir")
		os.Exit(2)
	}

	node := tailnet.NewNode()
	node.SetVerbose(*verbose)

	emit := &emitter{out: bufio.NewWriter(os.Stdout)}
	if err := node.Start(*hostname, *stateDir, os.Getenv("RUSTFIN_TAILNET_AUTH_KEY"), *controlURL); err != nil {
		raw, _ := json.Marshal(map[string]any{
			"protocol":      1,
			"state":         "error",
			"enabled":       true,
			"hostname":      *hostname,
			"tailscale_ips": []string{},
			"health":        []string{},
			"error":         err.Error(),
		})
		emit.line(string(raw))
		fmt.Fprintln(os.Stderr, "rustfin-tailnet:", err)
		os.Exit(1)
	}
	last := node.StatusJSON()
	emit.line(last)

	commands := make(chan string)
	go func() {
		scanner := bufio.NewScanner(os.Stdin)
		scanner.Buffer(make([]byte, 0, 4096), 65536)
		for scanner.Scan() {
			var cmd command
			if err := json.Unmarshal(scanner.Bytes(), &cmd); err == nil && cmd.Cmd != "" {
				commands <- cmd.Cmd
			}
		}
		// Entrada fechada quer dizer app encerrado: desliga junto para
		// não sobrar processo órfão segurando o nó.
		commands <- "shutdown"
	}()

	signals := make(chan os.Signal, 2)
	signal.Notify(signals, os.Interrupt, syscall.SIGTERM)

	ticker := time.NewTicker(2 * time.Second)
	defer ticker.Stop()
	for {
		select {
		case cmd := <-commands:
			switch cmd {
			case "status":
				emit.line(node.StatusJSON())
			case "shutdown":
				_ = node.Stop()
				emit.line(node.StatusJSON())
				return
			}
		case <-signals:
			_ = node.Stop()
			emit.line(node.StatusJSON())
			return
		case <-ticker.C:
			current := node.StatusJSON()
			if current != last {
				last = current
				emit.line(current)
			}
		}
	}
}

// emitter escreve uma linha JSON por vez e já descarrega, para o app ver
// a mudança de estado na hora.
type emitter struct {
	out *bufio.Writer
}

func (e *emitter) line(raw string) {
	fmt.Fprintln(e.out, raw)
	_ = e.out.Flush()
}
