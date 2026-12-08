; Inno Setup script for the Arbol Windows installer.
; Built by the Release workflow:
;   ISCC /DAppVersion=0.1.0 /DSourceDir=..\bin /DOutputDir=..\dist installer\arbol.iss
; Supports silent install (/VERYSILENT /SUPPRESSMSGBOXES /NORESTART) for the
; Microsoft Store and winget.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{6F0C7B1E-3A52-4D8B-9E21-A7B0C4D5E901}
AppName=Arbol
AppVersion={#AppVersion}
AppVerName=Arbol {#AppVersion}
AppPublisher=Arbol contributors
AppPublisherURL=https://github.com/tokitaari/arbol
AppSupportURL=https://github.com/tokitaari/arbol/issues
AppUpdatesURL=https://github.com/tokitaari/arbol/releases
VersionInfoProductName=Arbol
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\Arbol
DefaultGroupName=Arbol
DisableProgramGroupPage=yes
; Per-user install by default (no admin prompt); admins may choose all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\assets\arbol.ico
UninstallDisplayIcon={app}\arbol-gui.exe
UninstallDisplayName=Arbol
OutputDir={#OutputDir}
OutputBaseFilename=arbol-v{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\arbol-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\arbol.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Arbol"; Filename: "{app}\arbol-gui.exe"
Name: "{group}\Uninstall Arbol"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Arbol"; Filename: "{app}\arbol-gui.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\arbol-gui.exe"; Description: "{cm:LaunchProgram,Arbol}"; Flags: nowait postinstall skipifsilent
