; BCF - BIOS Creator and Fixer - Inno Setup installer script
; Build (from repo root, after `cargo build --release`):
;   ISCC.exe /DMyAppVersion=1.2.0 packaging\windows\bcf.iss
; Override the output folder with /O<dir> on the ISCC command line.
; The CI release workflow builds this automatically (passing absolute
; paths for the source files).

#ifndef MyAppVersion
  #define MyAppVersion "1.2.0"
#endif
#ifndef MySourceExe
  #define MySourceExe "..\..\target\release\bcf.exe"
#endif
#ifndef MyIconFile
  #define MyIconFile "..\..\assets\bcf.ico"
#endif
#ifndef MyLicenseFile
  #define MyLicenseFile "..\..\LICENSE"
#endif
#ifndef MyReadmeFile
  #define MyReadmeFile "..\..\README.md"
#endif
#ifndef MyNotesFile
  #define MyNotesFile "installer-notes.txt"
#endif

#define MyAppName "BCF - BIOS Creator and Fixer"
#define MyAppExeName "bcf.exe"

[Setup]
; NOTE: The value of AppId uniquely identifies this application. Do not use
; the same AppId value in installers for other applications.
AppId={{77F36B3A-B0F3-4884-8E62-2C8CCEC3735C}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=BCF contributors
AppPublisherURL=https://github.com/mohaaw/bcf
AppSupportURL=https://github.com/mohaaw/bcf/issues
AppUpdatesURL=https://github.com/mohaaw/bcf/releases
DefaultDirName={localappdata}\Programs\BCF
DefaultGroupName=BCF
DisableProgramGroupPage=yes
InfoBeforeFile={#MyNotesFile}
; Per-user install: no administrator rights needed.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist-installer
OutputBaseFilename=bcf-{#MyAppVersion}-windows-x64-setup
SetupIconFile={#MyIconFile}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MySourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MyLicenseFile}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MyReadmeFile}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\BCF"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent unchecked
