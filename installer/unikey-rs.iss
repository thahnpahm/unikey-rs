#ifndef SourceExe
  #define SourceExe "..\target\x86_64-pc-windows-msvc\release\unikey-rs.exe"
#endif

[Setup]
AppId={{8D6B2A1E-7E4C-4B9A-9D5F-2C1B8A6E4F01}}
AppName=UniKey-RS
AppVersion=1.1.0
AppVerName=UniKey-RS 1.1.0
AppPublisher=thahnpahm
AppPublisherURL=https://github.com/thahnpahm/unikey-rs
AppSupportURL=https://github.com/thahnpahm/unikey-rs/issues
AppUpdatesURL=https://github.com/thahnpahm/unikey-rs/releases
DefaultDirName={localappdata}\Programs\UniKey-RS
DefaultGroupName=UniKey-RS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
UninstallDisplayIcon={app}\unikey-rs.exe
UninstallDisplayName=UniKey-RS
SetupIconFile=..\assets\app.ico
OutputDir=..\dist
OutputBaseFilename=UniKey-RS-Setup-x64
Compression=lzma2/ultra64
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
CloseApplications=yes
AppMutex=Local\UniKeyRsSingleInstanceMutex

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Tạo biểu tượng trên màn hình Desktop"; GroupDescription: "Tùy chọn thêm:"
Name: "autostart"; Description: "Khởi động UniKey-RS cùng Windows (chạy ẩn dưới khay hệ thống)"; GroupDescription: "Tùy chọn thêm:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "unikey-rs.exe"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\UniKey-RS"; Filename: "{app}\unikey-rs.exe"; IconFilename: "{app}\unikey-rs.exe"
Name: "{group}\Gỡ cài đặt UniKey-RS"; Filename: "{uninstallexe}"
Name: "{autodesktop}\UniKey-RS"; Filename: "{app}\unikey-rs.exe"; IconFilename: "{app}\unikey-rs.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "UniKeyRS"; ValueData: """{app}\unikey-rs.exe"" --minimized"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\unikey-rs.exe"; Description: "Khởi chạy UniKey-RS ngay bây giờ"; Flags: nowait postinstall skipifsilent