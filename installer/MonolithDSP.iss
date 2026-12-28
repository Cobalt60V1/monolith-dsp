#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{8F3A2B1C-4D5E-4F6A-9B8C-7D6E5F4A3B2C}
AppName=MONOLITH DSP
AppVersion={#AppVersion}
AppPublisher=MONOLITH DSP
DefaultDirName={localappdata}\Programs\MonolithDSP
DefaultGroupName=MONOLITH DSP
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=MonolithDSP-Setup-v{#AppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\monolith-app.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
CloseApplicationsFilter=monolith-app.exe
RestartApplications=yes
DisableProgramGroupPage=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "Автозапуск с Windows / Start with Windows"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\monolith-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}\assets"; Flags: ignoreversion

[Icons]
Name: "{group}\MONOLITH DSP"; Filename: "{app}\monolith-app.exe"; IconFilename: "{app}\assets\icon.ico"
Name: "{group}\Удалить MONOLITH DSP"; Filename: "{uninstallexe}"
Name: "{autodesktop}\MONOLITH DSP"; Filename: "{app}\monolith-app.exe"; IconFilename: "{app}\assets\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MonolithDSP"; ValueData: """{app}\monolith-app.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\monolith-app.exe"; Description: "{cm:LaunchProgram,MONOLITH DSP}"; Flags: nowait postinstall