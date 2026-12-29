[Setup]
AppName=Céfiro
AppVersion=1.0.0
AppPublisher=OwTin
DefaultDirName={autopf}\Cefiro
DefaultGroupName=Céfiro
UninstallDisplayIcon={app}\Cefiro.exe
SetupIconFile=C:\Users\Admin\Desktop\cefiro.ico
OutputDir=C:\Users\Admin\Desktop
OutputBaseFilename=Cefiro-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el Escritorio"; GroupDescription: "Accesos directos:"

[Files]
Source: "C:\Users\Admin\Desktop\Cefiro.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "C:\Users\Admin\Desktop\cefiro.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "C:\Users\Admin\.gemini\antigravity\scratch\rust-mini-browser\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Céfiro"; Filename: "{app}\Cefiro.exe"; IconFilename: "{app}\cefiro.ico"
Name: "{autodesktop}\Céfiro"; Filename: "{app}\Cefiro.exe"; IconFilename: "{app}\cefiro.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\Cefiro.exe"; Description: "Abrir Céfiro ahora"; Flags: nowait postinstall skipifsilent
