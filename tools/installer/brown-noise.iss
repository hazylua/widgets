#define Program "brown-noise.exe"
#define Settings "{userappdata}\brown-noise-widget"
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
AppId={{25B531A0-CA84-400F-A6D0-E8E1F24EAF18}
AppName=Brown noise
AppVersion={#Version}
AppVerName=Brown noise {#Version}
AppPublisher=hazylua
AppPublisherURL=https://github.com/hazylua/widgets
AppUpdatesURL=https://github.com/hazylua/widgets/releases
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={autopf}\Brown noise
DisableDirPage=no
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
UninstallDisplayIcon={app}\{#Program}
UninstallDisplayName=Brown noise
Uninstallable=not IsPortable
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
OutputDir=..\..\target\package
OutputBaseFilename=brown-noise-{#Version}-installer

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl,locales\en.isl"

[Tasks]
Name: desktop; Description: "{cm:AddDesktopShortcut}"; Flags: unchecked; Check: not IsPortable

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Brown noise"; Filename: "{app}\{#Program}"; Check: not IsPortable
Name: "{autodesktop}\Brown noise"; Filename: "{app}\{#Program}"; Tasks: desktop

[Run]
Filename: "{app}\{#Program}"; Description: "{cm:StartBrownNoise}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{#Settings}\settings.toml"
Type: files; Name: "{#Settings}\window.ron"
Type: files; Name: "{#Settings}\running.lock"
Type: files; Name: "{#Settings}\show-window"
Type: files; Name: "{#Settings}\quit"
Type: files; Name: "{#Settings}\update.log"
Type: filesandordirs; Name: "{#Settings}\update"
Type: dirifempty; Name: "{#Settings}"

[Code]
function IsPortable: Boolean;
begin
  Result := ExpandConstant('{param:PORTABLE|no}') = 'yes';
end;

procedure DeinitializeSetup;
var
  Folder, Options: String;
  Code: Integer;
begin
  Folder := ExpandConstant('{param:DIR}');
  Options := ExpandConstant('{param:START}');
  if (Folder <> '') and (Options <> '') then
    Exec(AddBackslash(Folder) + '{#Program}', Options, Folder, SW_SHOWNORMAL, ewNoWait, Code);
end;

function QuitBrownNoise: Boolean;
var
  Path: String;
  Code: Integer;
begin
  Path := ExpandConstant('{app}\{#Program}');
  Result := not FileExists(Path)
    or (Exec(Path, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not QuitBrownNoise then
    Result := CustomMessage('CantUpdate');
end;

function InitializeUninstall: Boolean;
begin
  Result := QuitBrownNoise;
  if not Result then
    SuppressibleMsgBox(CustomMessage('CantUninstall'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if (Step = usUninstall)
    and RegQueryStringValue(HKCU, '{#RunKey}', 'brown-noise-widget', Command)
    and (Pos(Uppercase(ExpandConstant('"{app}\{#Program}"')), Uppercase(Command)) = 1) then
    RegDeleteValue(HKCU, '{#RunKey}', 'brown-noise-widget');
end;
