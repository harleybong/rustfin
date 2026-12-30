package tailnet

import (
	"sync"
	"testing"
	"time"
)

func TestToggleHammer(t *testing.T) {
	n := NewNode()
	dir := t.TempDir()
	var wg sync.WaitGroup
	stop := make(chan struct{})
	wg.Add(1)
	go func() {
		defer wg.Done()
		for {
			select {
			case <-stop:
				return
			default:
				_ = n.StatusJSON()
			}
		}
	}()
	for i := 0; i < 20; i++ {
		_ = n.Start("rustfin-test", dir, "", "http://127.0.0.1:1")
		time.Sleep(50 * time.Millisecond)
		_ = n.Stop()
		_ = n.Start("rustfin-test", dir, "", "http://127.0.0.1:1")
		_ = n.Stop()
	}
	close(stop)
	wg.Wait()
	t.Logf("final %s", n.StatusJSON())
}
