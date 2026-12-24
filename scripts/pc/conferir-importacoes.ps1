# Confere as importacoes do RustFin.exe antes de empacotar.
#
# O que esta conferencia garante, licao dos apps GPUI no Windows:
#   1. O executavel NAO importa libmpv-2.dll na ligacao. O libmpv
#      e carregado em runtime, da pasta do proprio executavel, e
#      um import direto faria o app nem abrir sem a DLL ao lado,
#      com erro do Windows em vez de mensagem do RustFin.
#   2. Toda DLL importada e do proprio Windows. DLL fora da lista
#      conhecida reprova, para ninguem empacotar sem perceber uma
#      dependencia que nao vai junto no zip nem no instalador.
#   3. O manifesto embutido pede Microsoft.Windows.Common-Controls
#      versao 6.0.0.0. Sem isso o GPUI importa TaskDialogIndirect
#      do comctl32 antigo e o app nem abre.
#
# Uso:
#   pwsh -File scripts/pc/conferir-importacoes.ps1 -Exe dist-pc/RustFin/RustFin.exe
# Requer dumpbin.exe do Visual Studio e, para o item 3, mt.exe do
# Windows SDK. Sem mt.exe o item 3 vira aviso, nao reprovacao.

param(
    [Parameter(Mandatory = $true)][string]$Exe
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Exe)) {
    throw "Executavel nao encontrado: $Exe"
}
$ExeAbs = (Resolve-Path -LiteralPath $Exe).Path

function Achar-Ferramenta([string]$Nome, [string]$PadraoSdk) {
    $cmd = Get-Command $Nome -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    if ($PadraoSdk) {
        $achado = Get-ChildItem -Path $PadraoSdk -ErrorAction SilentlyContinue |
            Sort-Object FullName | Select-Object -Last 1
        if ($achado) { return $achado.FullName }
    }
    return $null
}

$Dumpbin = Achar-Ferramenta "dumpbin.exe" $null
if (-not $Dumpbin) {
    # dumpbin vive na instalacao do Visual Studio, fora do PATH.
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path -LiteralPath $vswhere) {
        $vs = & $vswhere -latest -products * -property installationPath
        if ($vs) {
            $achado = Get-ChildItem -Path (Join-Path $vs "VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe") `
                -ErrorAction SilentlyContinue | Select-Object -Last 1
            if ($achado) { $Dumpbin = $achado.FullName }
        }
    }
}
if (-not $Dumpbin) {
    throw "dumpbin.exe nao encontrado. Rode num ambiente com Visual Studio ou Developer PowerShell."
}

$Saida = & $Dumpbin /nologo /dependents $ExeAbs
if ($LASTEXITCODE -ne 0) {
    throw "dumpbin /dependents falhou (codigo $LASTEXITCODE)."
}
$Dependencias = $Saida |
    ForEach-Object { $_.Trim() } |
    Where-Object { $_ -match '\.dll$' } |
    ForEach-Object { $_.ToLowerInvariant() } |
    Sort-Object -Unique

Write-Host "DLLs importadas por $(Split-Path $ExeAbs -Leaf):"
$Dependencias | ForEach-Object { Write-Host "  $_" }

if ($Dependencias -contains "libmpv-2.dll") {
    throw "O executavel importa libmpv-2.dll na ligacao. O libmpv tem que ser carregado em runtime, da pasta do executavel."
}

# DLLs do proprio Windows que um app GPUI em Rust pode importar.
# api-ms-win-* e ext-ms-* sao conjuntos de API do sistema. Se uma
# DLL nova e legitima do Windows aparecer, conferir na fonte e
# adicionar aqui com o motivo, nunca liberar no escuro.
$Conhecidas = @(
    "advapi32.dll", "bcrypt.dll", "cfgmgr32.dll", "combase.dll",
    "comctl32.dll", "comdlg32.dll", "crypt32.dll", "d2d1.dll",
    "d3d11.dll", "d3d12.dll", "dcomp.dll", "dwmapi.dll",
    "dwrite.dll", "dxgi.dll", "gdi32.dll", "gdiplus.dll",
    "hid.dll", "imm32.dll", "iphlpapi.dll", "kernel32.dll",
    "mfplat.dll", "msvcrt.dll", "ntdll.dll", "ole32.dll",
    "oleaut32.dll", "opengl32.dll", "powrprof.dll", "propsys.dll",
    "psapi.dll", "rpcrt4.dll", "secur32.dll", "setupapi.dll",
    "shell32.dll", "shlwapi.dll", "uiautomationcore.dll",
    "urlmon.dll", "user32.dll", "userenv.dll", "usp10.dll",
    "uxtheme.dll", "version.dll", "winhttp.dll", "wininet.dll",
    "winmm.dll", "winspool.drv", "ws2_32.dll", "wtsapi32.dll"
)
$Desconhecidas = $Dependencias | Where-Object {
    ($Conhecidas -notcontains $_) -and
    ($_ -notmatch '^(api-ms-win|ext-ms)-')
}
if ($Desconhecidas) {
    throw "DLL importada fora da lista do Windows: $($Desconhecidas -join ', '). Ou ela entra no pacote, ou a importacao sai. Nao empacotar assim."
}
Write-Host "Importacoes conferidas: so DLLs do Windows, sem libmpv na ligacao."

# Manifesto embutido: mt.exe extrai o recurso 1 e conferimos o
# pedido de controles comuns versao 6.
$Mt = Achar-Ferramenta "mt.exe" "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\mt.exe"
if (-not $Mt) {
    Write-Warning "mt.exe nao encontrado, manifesto embutido nao conferido aqui. Conferir no CI ou no PC real."
    return
}
$TmpManifesto = Join-Path ([IO.Path]::GetTempPath()) ("rustfin-manifesto-" + [Guid]::NewGuid().ToString("N") + ".xml")
try {
    & $Mt -nologo "-inputresource:$ExeAbs;#1" "-out:$TmpManifesto" | Out-Null
    if (($LASTEXITCODE -ne 0) -or -not (Test-Path -LiteralPath $TmpManifesto)) {
        throw "Nao consegui extrair o manifesto embutido do executavel. Sem manifesto o GPUI nao abre no Windows."
    }
    $Manifesto = Get-Content -LiteralPath $TmpManifesto -Raw
    if ($Manifesto -notmatch 'Microsoft\.Windows\.Common-Controls') {
        throw "Manifesto embutido sem Microsoft.Windows.Common-Controls. O GPUI nao abre assim, ver scripts/pc/build.rs."
    }
    if ($Manifesto -notmatch 'version="6\.0\.0\.0"') {
        throw "Manifesto embutido sem controles comuns versao 6.0.0.0. O GPUI nao abre assim."
    }
    Write-Host "Manifesto embutido conferido: controles comuns versao 6."
}
finally {
    Remove-Item -LiteralPath $TmpManifesto -Force -ErrorAction SilentlyContinue
}
