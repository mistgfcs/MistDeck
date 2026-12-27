#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#ifndef OutputBaseFilename
  #define OutputBaseFilename "mist-deck-setup"
#endif

#ifndef ExePath
  #define ExePath "..\target\release\mist-deck.exe"
#endif

#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{8E3C6B74-4F92-4D31-9B1A-5E7A2C9D4F10}}
AppName=Mist Deck
AppVersion={#MyAppVersion}
AppPublisher=mistgfcs
AppPublisherURL=https://github.com/mistgfcs/MistDeck
AppSupportURL=https://github.com/mistgfcs/MistDeck/issues
AppUpdatesURL=https://github.com/mistgfcs/MistDeck/releases
DefaultDirName={autopf}\Mist Deck
DefaultGroupName=Mist Deck
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\assets\app-icon.ico
UninstallDisplayIcon={app}\mist-deck.exe
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Mist Deck"; Filename: "{app}\mist-deck.exe"
Name: "{autodesktop}\Mist Deck"; Filename: "{app}\mist-deck.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\mist-deck.exe"; Description: "{cm:LaunchProgram,Mist Deck}"; Flags: nowait postinstall skipifsilent
