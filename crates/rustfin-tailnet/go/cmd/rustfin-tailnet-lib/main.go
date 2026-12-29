//go:build cshared

// Biblioteca compartilhada do Android: o mesmo nó tsnet, dentro do
// processo do app, atrás de uma ABI C pequena que o lado Rust chama por
// FFI. Compilar com -tags cshared e -buildmode=c-shared, ver o README
// da crate.
//
// Toda string devolvida é alocada aqui e precisa ser liberada com
// RustFinTailnetFree. Retorno nulo em Start e Stop quer dizer sucesso.
package main

/*
#include <stdlib.h>
*/
import "C"

import (
	"unsafe"

	"rustfin.local/tailnet/tailnet"
)

var node = tailnet.NewNode()

//export RustFinTailnetStart
func RustFinTailnetStart(hostname, stateDir, authKey, controlURL *C.char) *C.char {
	err := node.Start(
		C.GoString(hostname),
		C.GoString(stateDir),
		C.GoString(authKey),
		C.GoString(controlURL),
	)
	if err != nil {
		return C.CString(err.Error())
	}
	return nil
}

//export RustFinTailnetStop
func RustFinTailnetStop() *C.char {
	if err := node.Stop(); err != nil {
		return C.CString(err.Error())
	}
	return nil
}

//export RustFinTailnetStatusJSON
func RustFinTailnetStatusJSON() *C.char {
	return C.CString(node.StatusJSON())
}

//export RustFinTailnetFree
func RustFinTailnetFree(p *C.char) {
	C.free(unsafe.Pointer(p))
}

func main() {}
