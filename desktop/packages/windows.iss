; The installer for Windows, for Inno Setup 6. package.py gives the version and the folders.
[Setup]
AppId={{6F5C1A6E-8C0E-4B0E-9B0B-5F7C6B0D2A41}
AppName=GrandMath
AppVersion={#Version}
AppPublisher=Gaussian
AppPublisherURL=https://github.com/rismanmattotorang/grandmath
; Each person installs it for themselves, so it can update itself and needs no administrator.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\GrandMath
DisableProgramGroupPage=yes
LicenseFile={#Files}\GPL-3.0-or-later.txt
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\grandmath.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
WizardStyle=modern
OutputDir={#Out}
OutputBaseFilename={#Name}

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\GrandMath"; Filename: "{app}\grandmath.exe"
Name: "{autodesktop}\GrandMath"; Filename: "{app}\grandmath.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\grandmath.exe"; Description: "{cm:LaunchProgram,GrandMath}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What an update of GrandMath itself put there.
Type: filesandordirs; Name: "{app}"
