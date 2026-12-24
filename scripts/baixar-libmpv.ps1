# Baixa o libmpv para Windows x64 usado pelo RustFin PC.
#
# Fonte conferida em 2026-12-24: a pagina de instalacao do mpv
# (https://mpv.io/installation/) lista as builds Windows do shinchiro
# como a primeira opcao. A release fixada abaixo e a mais recente
# dessa fonte na data da conferencia, e o SHA-256 e o digest que a
# propria release publica para o arquivo, conferido tambem no
# download local. Nunca trocar a URL sem trocar versao e hash juntos,
# conferidos na release nova.
#
#   Release: 20261210 (2026-12-10)
#   Arquivo: mpv-dev-x86_64-20261210-git-afd386480c.7z
#   mpv: v0.42.0-269-gafd386480, FFmpeg N-129782-ga08586ab6
#   Variante x86_64 comum, sem o sufixo v3, para nao exigir AVX2.
#
# Licenca: esta build do libmpv e GPL versao 3 no conjunto. O FFmpeg
# dentro da DLL e compilado com --enable-gpl e --enable-version3, e
# componentes como x264 e x265 sao GPL. O arquivo baixado nao traz
# textos de licenca dentro (conferido: so libmpv-2.dll, libmpv.dll.a
# e include/mpv/*.h), por isso este script gera a pasta
# licencas-libmpv com o aviso de origem e licenca, e copia qualquer
# arquivo de licenca que uma release futura venha a trazer.
# Distribuir o RustFin PC com esta DLL exige cumprir a GPLv3 para a
# DLL, incluindo oferecer o codigo fonte correspondente dela. Ver
# scripts/pc/EMPACOTAMENTO.md antes de lancar.
#
# Uso:
#   pwsh -File scripts/baixar-libmpv.ps1 -Destino dist-pc/RustFin
# Resultado: libmpv-2.dll e licencas-libmpv/ dentro de Destino.
# Requer 7-Zip (7z no PATH ou em Program Files). O runner
# windows-latest do GitHub ja traz 7-Zip.

param(
    [Parameter(Mandatory = $true)][string]$Destino,
    [switch]$Forcar
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Arquivo = "mpv-dev-x86_64-20261210-git-afd386480c.7z"
$Url = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/$Arquivo"
$Sha256 = "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5"
$VersaoMpv = "v0.42.0-269-gafd386480"

New-Item -ItemType Directory -Force -Path $Destino | Out-Null
$DestinoAbs = (Resolve-Path -LiteralPath $Destino).Path
$DllDestino = Join-Path $DestinoAbs "libmpv-2.dll"
$LicencasDestino = Join-Path $DestinoAbs "licencas-libmpv"

if ((Test-Path -LiteralPath $DllDestino) -and -not $Forcar) {
    Write-Host "libmpv-2.dll ja existe em $DestinoAbs, nada a baixar (use -Forcar para baixar de novo)."
    return
}

# Localiza o 7z: PATH primeiro, depois os caminhos padrao.
$SeteZip = $null
$cmd = Get-Command 7z -ErrorAction SilentlyContinue
if ($cmd) { $SeteZip = $cmd.Source }
if (-not $SeteZip) {
    foreach ($candidato in @(
        (Join-Path $env:ProgramFiles "7-Zip\7z.exe"),
        (Join-Path ${env:ProgramFiles(x86)} "7-Zip\7z.exe")
    )) {
        if ($candidato -and (Test-Path -LiteralPath $candidato)) {
            $SeteZip = $candidato
            break
        }
    }
}
if (-not $SeteZip) {
    throw "7-Zip nao encontrado (7z no PATH nem em Program Files). Instale o 7-Zip e rode de novo."
}

$Tmp = Join-Path ([IO.Path]::GetTempPath()) ("rustfin-libmpv-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $Tmp | Out-Null
try {
    $Pacote = Join-Path $Tmp $Arquivo
    Write-Host "Baixando $Arquivo"
    Write-Host "  de $Url"
    Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Pacote

    $HashBaixado = (Get-FileHash -LiteralPath $Pacote -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($HashBaixado -ne $Sha256) {
        throw "SHA-256 nao confere. Esperado $Sha256, baixado $HashBaixado. Nada foi extraido."
    }
    Write-Host "SHA-256 confere: $HashBaixado"

    $Extraido = Join-Path $Tmp "extraido"
    & $SeteZip x -y "-o$Extraido" $Pacote | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "7z falhou ao extrair $Arquivo (codigo $LASTEXITCODE)."
    }

    $Dll = Get-ChildItem -LiteralPath $Extraido -Recurse -Filter "libmpv-2.dll" |
        Select-Object -First 1
    if (-not $Dll) {
        throw "libmpv-2.dll nao encontrada dentro de $Arquivo."
    }
    Copy-Item -LiteralPath $Dll.FullName -Destination $DllDestino -Force
    Write-Host "libmpv-2.dll copiada para $DllDestino"

    # Licencas: copia as que vierem no pacote, se um dia vierem, e
    # gera sempre o aviso de origem. Headers e libmpv.dll.a ficam
    # fora de proposito: o RustFin carrega a DLL em runtime e nao
    # liga contra o libmpv na compilacao.
    New-Item -ItemType Directory -Force -Path $LicencasDestino | Out-Null
    $LicencasDoPacote = Get-ChildItem -LiteralPath $Extraido -Recurse -File |
        Where-Object { $_.Name -match '^(licen[cs]e|copying|copyright|notice)' }
    foreach ($licenca in $LicencasDoPacote) {
        Copy-Item -LiteralPath $licenca.FullName -Destination $LicencasDestino -Force
    }
    if ($LicencasDoPacote) {
        Write-Host "Licencas do pacote copiadas: $($LicencasDoPacote.Count)"
    } else {
        Write-Host "O pacote nao traz arquivos de licenca, como conferido na release fixada."
    }

    $Aviso = @"
libmpv (motor de reproducao do RustFin PC)
==========================================

Componente: libmpv-2.dll, carregado em runtime pelo RustFin.
Versao do mpv: $VersaoMpv (FFmpeg N-129782-ga08586ab6 dentro da DLL).
Build Windows x64 de shinchiro/mpv-winbuild-cmake, release 20261210,
arquivo $Arquivo, sem modificacao.
Origem: $Url
SHA-256 do arquivo baixado: $Sha256
Pagina de instalacao do mpv que indica esta fonte:
https://mpv.io/installation/

Licenca: GNU General Public License, versao 3 (GPLv3), para o
conjunto desta DLL. O FFmpeg embutido e compilado com --enable-gpl
e --enable-version3. Texto completo da licenca:
https://www.gnu.org/licenses/gpl-3.0.txt

Codigo fonte dos componentes principais:
- mpv: https://github.com/mpv-player/mpv
- FFmpeg: https://github.com/FFmpeg/FFmpeg
- Receita da build Windows:
  https://github.com/shinchiro/mpv-winbuild-cmake

Quem distribui o RustFin PC junto desta DLL deve cumprir a GPLv3
para a DLL, incluindo oferecer o codigo fonte correspondente dela
na forma que a licenca pede. O RustFin em si e MIT, ver o arquivo
de licenca do RustFin ao lado do executavel.
"@
    Set-Content -LiteralPath (Join-Path $LicencasDestino "LIBMPV.txt") `
        -Value $Aviso -Encoding UTF8
    Write-Host "Aviso de licenca em $LicencasDestino\LIBMPV.txt"
}
finally {
    Remove-Item -LiteralPath $Tmp -Recurse -Force -ErrorAction SilentlyContinue
}
