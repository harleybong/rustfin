; Instalador Windows do RustFin PC (Inno Setup 6).
;
; Instala só para o usuário atual, em
; %LOCALAPPDATA%\Programs\RustFin, sem pedir administrador, no
; mesmo espírito do instalador do Perin. O RustFin.exe e o
; libmpv-2.dll ficam lado a lado na pasta instalada, porque o app
; carrega a DLL em runtime a partir da própria pasta.
;
; Como compilar: monte antes a pasta de staging com RustFin.exe,
; libmpv-2.dll, rustfin.ico, LICENSE-RustFin.txt e
; licencas-libmpv\ (o workflow .github/workflows/pc.yml faz isso),
; depois rode:
;   ISCC.exe /DMyAppVersion=1.0.0 installer\rustfin.iss
; Sem /DMyAppVersion vale a versão abaixo, que deve acompanhar a
; versão do workspace. StagingDir e OutputDir também aceitam
; /DStagingDir=... e /O... na linha de comando.
;
; Identidade nas notificações: AppUserModelID app.rustfin gravado
; nos atalhos e registrado em HKCU, para a notificação sair como
; RustFin com ícone, nunca com nome genérico. O programa precisa
; usar o mesmo AUMID ao abrir, ver scripts/pc/EMPACOTAMENTO.md.
;
; Desinstalar remove programa, atalhos e registro. Os dados do
; usuário em %APPDATA%\RustFin ficam, de propósito, como nos
; outros apps: sessão e preferências não somem numa reinstalação.

#ifndef MyAppVersion
#define MyAppVersion "1.0.0"
#endif
#ifndef StagingDir
#define StagingDir "..\dist-pc\RustFin"
#endif

#define MyAppName "RustFin"
#define MyAppExeName "RustFin.exe"
#define MyAppAumid "app.rustfin"

[Setup]
; AppId fixo para sempre: é ele que faz instalar por cima virar
; atualização e o desinstalar achar a instalação certa.
AppId={{D9104BC7-6158-4229-892B-383E55B22694}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=RustFin
AppPublisherURL=https://github.com/harleybong/rustfin
AppSupportURL=https://github.com/harleybong/rustfin/issues
DefaultDirName={localappdata}\Programs\RustFin
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
UsePreviousAppDir=yes
; Sem administrador: pasta do usuário, registro em HKCU e atalhos
; do usuário. Se um dia precisar de Program Files, mudar aqui e
; no DefaultDirName juntos.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Fecha o RustFin aberto antes de trocar os arquivos, pelo mutex
; de instância única que o app cria e pelo Restart Manager.
AppMutex=RustFin-instancia-unica
CloseApplications=yes
RestartApplications=no
SetupIconFile=rustfin.ico
UninstallDisplayIcon={app}\rustfin.ico
UninstallDisplayName={#MyAppName}
OutputDir=..\dist-pc
OutputBaseFilename=RustFin-{#MyAppVersion}-windows-instalador
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Languages\English.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Lista explícita, nunca a pasta inteira: assim a subpasta
; instalador\ que o zip de entrega carrega nunca entra na
; instalação se o ISCC rodar de novo sobre o mesmo staging.
Source: "{#StagingDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\rustfin.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\LICENSE-RustFin.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\licencas-libmpv\*"; DestDir: "{app}\licencas-libmpv"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; Atalho principal e atalhos pesquisáveis por função, um por
; idioma, dentro do grupo RustFin do menu Iniciar. O nome RustFin
; não diz o que o app faz; os outros aparecem buscando filmes,
; séries, Jellyfin ou player, sem duplicar o atalho principal.
; Todos com o mesmo AppUserModelID.
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustfin.ico"; Comment: "RustFin: filmes e séries do seu servidor Jellyfin ou Ferrofin no PC"; AppUserModelID: "{#MyAppAumid}"
Name: "{group}\Filmes, séries e Jellyfin (RustFin)"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustfin.ico"; Comment: "RustFin: player de filmes e séries do Jellyfin e do Ferrofin, biblioteca, episódios e downloads"; AppUserModelID: "{#MyAppAumid}"
Name: "{group}\Movies, TV shows and Jellyfin (RustFin)"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustfin.ico"; Comment: "RustFin: movie and TV show player for Jellyfin and Ferrofin, library, episodes and downloads"; AppUserModelID: "{#MyAppAumid}"
Name: "{group}\Películas, series y Jellyfin (RustFin)"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustfin.ico"; Comment: "RustFin: reproductor de películas y series de Jellyfin y Ferrofin, biblioteca, episodios y descargas"; AppUserModelID: "{#MyAppAumid}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"; IconFilename: "{app}\rustfin.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustfin.ico"; Comment: "RustFin: filmes e séries do seu servidor Jellyfin ou Ferrofin no PC"; AppUserModelID: "{#MyAppAumid}"; Tasks: desktopicon

[Registry]
; Segunda via da identidade da notificação, igual ao Perin:
; AUMID registrado com nome e ícone em HKCU. Some na desinstalação.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#MyAppAumid}"; ValueType: string; ValueName: "DisplayName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#MyAppAumid}"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\rustfin.ico"

[UninstallDelete]
; O Inno já remove o que instalou; isto garante que a pasta de
; licenças e restos de atualização não fiquem para trás.
Type: filesandordirs; Name: "{app}\licencas-libmpv"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
