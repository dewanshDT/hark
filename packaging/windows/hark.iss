#ifndef AppVersion
  #error Pass /DAppVersion=<version>
#endif
#ifndef SourceDir
  #error Pass /DSourceDir=<unpacked windows zip>
#endif

#ifndef NumVersion
  #define NumVersion "0.0.0.0"
#endif

[Setup]
AppId=Hark
AppName=Hark
AppVersion={#AppVersion}
AppPublisher=Dewansh Singh Thakur
AppPublisherURL=https://github.com/dewanshDT/hark
DefaultDirName={localappdata}\Programs\Hark
PrivilegesRequired=lowest
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\app\windows\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\hark-agent.exe
UninstallDisplayName=Hark
VersionInfoCompany=Dewansh Singh Thakur
VersionInfoDescription=Hark Setup
VersionInfoProductName=Hark
VersionInfoVersion={#NumVersion}
VersionInfoProductVersion={#NumVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoCopyright=Copyright (c) 2026 Dewansh Singh Thakur
VersionInfoOriginalFileName=Hark-{#AppVersion}-windows-x64-setup.exe
OutputBaseFilename=Hark-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Tasks]
Name: "autostart"; Description: "Start Hark when Windows starts"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{userprograms}\Hark"; Filename: "{app}\hark-agent.exe"; WorkingDir: "{app}"; Comment: "Hark: dictate anywhere"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Hark"; ValueData: """{app}\hark-agent.exe"" --login"; Flags: uninsdeletevalue; Tasks: autostart
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Hark"; Flags: deletevalue; Tasks: not autostart
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark"; Flags: dontcreatekey deletekey

[Run]
Filename: "{app}\hark-agent.exe"; Description: "Launch Hark"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
procedure StopHark;
var
  rc: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM hark-agent.exe /IM hark-worker.exe /IM hark_settings.exe /IM hark-rs.exe', '', SW_HIDE, ewWaitUntilTerminated, rc);
  Sleep(800);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := PageID = wpWelcome;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopHark;
  Result := '';
end;

function InitializeUninstall: Boolean;
begin
  StopHark;
  Result := True;
end;

function WantsPurge: Boolean;
var
  i: Integer;
begin
  Result := False;
  for i := 1 to ParamCount do
    if CompareText(ParamStr(i), '/PURGE') = 0 then Result := True;
end;

procedure RemoveDir(const Path: String);
begin
  if DirExists(Path) then DelTree(Path, True, True, True);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  roaming, local: String;
  purge: Boolean;
begin
  if CurUninstallStep <> usPostUninstall then Exit;
  roaming := ExpandConstant('{userappdata}\Hark');
  local := ExpandConstant('{localappdata}\Hark');
  if not (DirExists(roaming) or DirExists(local)) then Exit;
  purge := WantsPurge;
  if (not purge) and (not UninstallSilent) then
    purge := MsgBox('Also delete your Hark settings, history, vocabulary and downloaded models?'#13#10#13#10 + roaming + #13#10 + local, mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  if purge then
  begin
    RemoveDir(roaming);
    RemoveDir(local);
  end;
end;
