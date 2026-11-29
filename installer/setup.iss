; Установщик «Искры» + опциональная установка Tailscale для связи через интернет.
; Собирается командой: ISCC.exe setup.iss

#define MyAppName "Iskra"
#define MyAppNameRu "Искра"
#define MyAppVersion "0.2.0"
#define MyAppPublisher "Iskra contributors"
#define MyAppExeName "Iskra.exe"
#define TailscaleUrl "https://pkgs.tailscale.com/stable/tailscale-setup-latest-amd64.msi"

[Setup]
AppId={{D32EA5FE-D641-4FEF-9855-695EA1848EA8}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Iskra
DefaultGroupName={#MyAppNameRu}
OutputDir=..\installer_output
OutputBaseFilename=Iskra-Setup-{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
UninstallDisplayIcon={app}\{#MyAppExeName}
SetupIconFile=..\assets\iskra.ico

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "tailscale"; Description: "Установить Tailscale — доступ к мессенджеру через интернет"; GroupDescription: "Дополнительные компоненты:"

[Files]
Source: "..\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\Искра.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\Сервер Искры.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "install_tailscale.ps1"; DestDir: "{tmp}"; Flags: dontcopy

[Icons]
Name: "{group}\{#MyAppNameRu}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Сервер Искры"; Filename: "{app}\Сервер Искры.bat"
Name: "{autodesktop}\{#MyAppNameRu}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{tmp}\install_tailscale.ps1"""; Tasks: tailscale; Flags: runhidden waituntilterminated; StatusMsg: "Установка Tailscale..."
Filename: "{commonpf}\Tailscale\tailscale.exe"; Parameters: "login"; Tasks: tailscale; Flags: nowait skipifsilent skipifdoesntexist; Description: "Войти в Tailscale (откроется браузер)"
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppNameRu}}"; Flags: nowait postinstall skipifsilent
