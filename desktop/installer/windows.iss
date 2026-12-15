[Setup]
AppId=NekoStream.Desktop
AppName=NekoStream Desktop
AppVersion={#AppVersion}
AppPublisher=nekoo-moe
AppPublisherURL=https://github.com/nekoo-moe/NekoStream-CLI
DefaultDirName={localappdata}\Programs\NekoStream Desktop
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableDirPage=auto
UninstallDisplayIcon={app}\nekostream-desktop.exe
SetupIconFile={#IconPath}
OutputDir={#OutputPath}
OutputBaseFilename=nekostream-desktop-win32-x64-setup
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}.0

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#BundlePath}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\NekoStream Desktop"; Filename: "{app}\nekostream-desktop.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\NekoStream Desktop"; Filename: "{app}\nekostream-desktop.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\nekostream-desktop.exe"; Description: "{cm:LaunchProgram,NekoStream Desktop}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\.desktop-update.lock"
