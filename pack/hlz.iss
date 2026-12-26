; ============================================================
;  RaperB (话痨熊) Rust / Tauri 2 installer script -- Inno Setup 6
;  只封装主程序；不包含 speech engine、模型或用户数据。
;  文件系统与 Windows 显示名一律 RaperB（纯英文）；中文「话痨熊」只保留在程序界面内。
;  由 build.ps1 调用：ISCC.exe hlz.iss
; ============================================================

#ifndef AppVersion
  #define AppVersion "1.0.1"
#endif

#ifndef AppExe
  #define AppExe "..\..\tmp\target\release\hlz-desktop.exe"
#endif

#ifndef AppArch
  #define AppArch "x64"
#endif
#ifndef ArchAllowed
  #define ArchAllowed "x64compatible"
#endif
#ifndef ArchInstallMode
  #define ArchInstallMode "x64compatible"
#endif
#ifndef OutputDir
  #define OutputDir "..\out"
#endif
#ifndef OutputBaseFilename
  #define OutputBaseFilename "RaperB-Setup-v{#AppVersion}"
#endif
#ifndef WebView2Bootstrapper
  #define WebView2Bootstrapper ""
#endif
#ifdef TestInstall
  #define MyAppName      "RaperB-QA"
  #define MyAppId        "{{7E6D4D7A-3C1E-4B11-9F3B-2C24E0B7A9D1}"
#else
  #define MyAppName      "RaperB"
  #define MyAppId        "{{ABF55298-6036-40D3-A624-12912710F6DD}"
#endif
#define MyAppExeName     "RaperB.exe"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#AppVersion}
AppVerName={#MyAppName} {#AppVersion}
AppPublisher={#MyAppName}
VersionInfoVersion={#AppVersion}.0
VersionInfoProductVersion={#AppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppName}
VersionInfoDescription={#MyAppName} Setup ({#AppArch})
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
AllowNoIcons=yes
UsePreviousAppDir=no
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchInstallMode}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
SetupIconFile=..\apps\hlz-app\icons\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no
#ifdef UseSignTool
SignTool=raperb
SignedUninstaller=yes
#endif
#ifdef UnsignedForCI
; GitHub Actions builds this package without a certificate; SignPath signs
; RaperB.exe / RaperB-Core.exe and this setup afterwards. Do not publish as-is.
OutputDir={#OutputDir}
#endif

[Languages]
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; 只安装主程序；可执行文件与快捷方式均为英文名 RaperB。
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
; Tauri 依赖 WebView2 运行库。默认不内嵌任何第三方引导器：安装包只含本项目自己的程序。
; 需要离线兜底时传入 -WebView2Bootstrapper；它是微软签名的上游引导器，不交给 SignPath 签名。
#ifdef IncludeWebView2
Source: "{#WebView2Bootstrapper}"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView2
#endif

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
#ifdef IncludeWebView2
Filename: "{tmp}\MicrosoftEdgeWebView2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "正在安装 Microsoft WebView2 运行库…"; Flags: waituntilterminated runhidden; Check: NeedsWebView2
#endif
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[Code]
{ WebView2 Evergreen Runtime 的客户端注册键。Evergreen 的 pv 为实际版本号，
  0.0.0.0 视为未安装。 }
function HasWebView2Runtime(): Boolean;
var
  V: String;
begin
  Result :=
    (RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', V) and (V <> '') and (V <> '0.0.0.0')) or
    (RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', V) and (V <> '') and (V <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', V) and (V <> '') and (V <> '0.0.0.0'));
end;

function NeedsWebView2(): Boolean;
begin
  Result := not HasWebView2Runtime();
end;
