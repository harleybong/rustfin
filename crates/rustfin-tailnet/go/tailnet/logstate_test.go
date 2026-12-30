package tailnet

import (
	"os"
	"path/filepath"
	"testing"
)

func TestPrepareLogStateAndroidSandbox(t *testing.T) {
	t.Setenv("HOME", "/")
	t.Setenv("TMPDIR", "")
	t.Setenv("XDG_CACHE_HOME", "")
	stateDir := filepath.Join(t.TempDir(), "tailnet")
	if err := os.MkdirAll(stateDir, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := prepareLogState(stateDir); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"logs", "cache", "tmp"} {
		info, err := os.Stat(filepath.Join(stateDir, name))
		if err != nil || !info.IsDir() {
			t.Fatalf("%s: info=%v err=%v", name, info, err)
		}
	}
	if got := os.Getenv("TS_LOGS_DIR"); got != filepath.Join(stateDir, "logs") {
		t.Fatalf("TS_LOGS_DIR=%q", got)
	}
	if os.Getenv("TS_NO_LOGS_NO_SUPPORT") != "1" {
		t.Fatal("upload de log deveria estar desligado")
	}
	if os.Getenv("HOME") != stateDir || os.Getenv("TMPDIR") != filepath.Join(stateDir, "tmp") {
		t.Fatal("reserva de ambiente não apontou para a pasta do app")
	}
}
