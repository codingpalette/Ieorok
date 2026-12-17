[Setup]
AppId=app.ieorok.script
AppName=Ieorok
SetupIconFile=..\src\windows\ieorok.ico
AppVersion={#AppVersion}
AppPublisher=Ieorok
AppPublisherURL=https://github.com/codingpalette/Ieorok
DefaultDirName={localappdata}\Programs\Ieorok
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\dist
OutputBaseFilename=Ieorok-{#AppVersion}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\Ieorok.exe
CloseApplications=no
RestartApplications=no
SetupLogging=yes

[Files]
Source: "..\target\release\ieorok.exe"; DestDir: "{app}"; DestName: "Ieorok.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Ieorok"; Filename: "{app}\Ieorok.exe"
Name: "{userdesktop}\Ieorok"; Filename: "{app}\Ieorok.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Run]
Filename: "{app}\Ieorok.exe"; Description: "{cm:LaunchProgram,Ieorok}"; Flags: nowait postinstall skipifsilent
