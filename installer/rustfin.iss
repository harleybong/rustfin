; Instalador Windows do RustFin PC (Inno Setup 6).
;
; Pergunta o escopo, padrão dele de 2026-12-24: só para o usuário
; atual, em %LOCALAPPDATA%\Programs\RustFin sem administrador, ou
; para todos os usuários, em Program Files pedindo administrador.
; Pasta, atalhos, registro do AppUserModelID, desinstalador e
; atualização seguem o escopo escolhido. O RustFin.exe e o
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
; nos atalhos e registrado em HKA, HKCU no escopo do usuário e
; HKLM no escopo de todos, para a notificação sair como
; RustFin com ícone, nunca com nome genérico. O programa precisa
; usar o mesmo AUMID ao abrir, ver scripts/pc/EMPACOTAMENTO.md.
;
; Desinstalar remove programa, atalhos e registro. Os dados do
; usuário em %APPDATA%\RustFin ficam, de propósito, como nos
; outros apps: sessão e preferências não somem numa reinstalação.

#ifndef MyAppVersion
#define MyAppVersion "1.2.13"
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
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
UsePreviousAppDir=yes
; Escopo perguntado na instalação, nos três idiomas abaixo:
; usuário atual sem administrador ou todos os usuários com
; administrador. {autopf}, {group}, {autodesktop} e HKA seguem o
; escopo, e o desinstalador fica no mesmo escopo. Atualização por
; cima respeita o escopo já instalado, sem trocar em silêncio nem
; duplicar instalação.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Fecha o RustFin aberto antes de trocar os arquivos, pelo mutex
; de instância única que o app cria e pelo Restart Manager.
AppMutex=RustFin-instancia-unica
CloseApplications=yes
; Reabre o app depois da atualização silenciosa que o fechou para
; trocar os arquivos. Na instalação interativa quem manda é o
; postinstall abaixo, que continua skipifsilent.
RestartApplications=yes
SetupIconFile=rustfin.ico
UninstallDisplayIcon={app}\rustfin.ico
UninstallDisplayName={#MyAppName}
OutputDir=..\dist-pc
OutputBaseFilename=RustFin-{#MyAppVersion}-windows-instalador
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Messages]
; Textos da pergunta de escopo nos três idiomas, para não depender
; da versão dos arquivos de idioma do Inno instalado.
brazilianportuguese.PrivilegesRequiredOverrideTitle=Escolha o modo de instalação
brazilianportuguese.PrivilegesRequiredOverrideInstruction=Instalar o RustFin só para você ou para todos os usuários deste computador?
brazilianportuguese.PrivilegesRequiredOverrideAllUsers=Instalar para &todos os usuários (requer administrador)
brazilianportuguese.PrivilegesRequiredOverrideCurrentUserRecommended=Instalar só para &mim (recomendado)
english.PrivilegesRequiredOverrideTitle=Choose installation mode
english.PrivilegesRequiredOverrideInstruction=Install RustFin only for you or for all users of this computer?
english.PrivilegesRequiredOverrideAllUsers=Install for &all users (requires administrator)
english.PrivilegesRequiredOverrideCurrentUserRecommended=Install only for &me (recommended)
spanish.PrivilegesRequiredOverrideTitle=Elige el modo de instalación
spanish.PrivilegesRequiredOverrideInstruction=¿Instalar RustFin solo para ti o para todos los usuarios de este equipo?
spanish.PrivilegesRequiredOverrideAllUsers=Instalar para &todos los usuarios (requiere administrador)
spanish.PrivilegesRequiredOverrideCurrentUserRecommended=Instalar solo para &mí (recomendado)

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
; Sidecar da tailnet embutida opcional, ao lado do executável, e os
; avisos de terceiros do tsnet que vai dentro dele.
Source: "{#StagingDir}\rustfin-tailnet.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\THIRD_PARTY_NOTICES-tailnet.md"; DestDir: "{app}"; Flags: ignoreversion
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
; AUMID registrado com nome e ícone em HKA, no escopo escolhido.
; Some na desinstalação.
Root: HKA; Subkey: "Software\Classes\AppUserModelId\{#MyAppAumid}"; ValueType: string; ValueName: "DisplayName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AppUserModelId\{#MyAppAumid}"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\rustfin.ico"

[UninstallDelete]
; O Inno já remove o que instalou; isto garante que a pasta de
; licenças e restos de atualização não fiquem para trás.
Type: filesandordirs; Name: "{app}\licencas-libmpv"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
