; TURMO (Rust) installer, Inno Setup 6. Build: ISCC.exe /DAppVersion=v0.4.1.18 turmo.iss
; One product, one name: "TURMO Display Control", one folder, the AppId of v3 (an install over v3 is an upgrade, one Windows entry).
; The first v0.4 builds used their own entry and folder "... v4": PrepareToInstall removes that install (settings stay).
; Layout: turmo-gui.exe, turmo-monitor.exe and themes\ together (the lookup order both exes use without env vars); the helper in helper\.

#ifndef AppVersion
  #define AppVersion "v0.4.1.18"
#endif

[Setup]
AppId={{B6E1D9C4-6C0F-4B7A-9E54-2F7A1D3C8B05}
AppName=TURMO Display Control
AppVersion={#AppVersion}
AppPublisher=TURMO
DefaultDirName={autopf}\TURMO Display Control
DefaultGroupName=TURMO Display Control
UninstallDisplayIcon={app}\turmo-logo.ico
SetupIconFile=turmo.ico
LicenseFile=..\LICENSE
InfoBeforeFile=info_before.txt
WizardImageFile=wizard_side.bmp
WizardSmallImageFile=wizard_small.bmp
OutputDir=..\dist
OutputBaseFilename=TURMO-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
; Per-machine: the CPU helper task needs admin.
PrivilegesRequired=admin
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
CloseApplicationsFilter=turmo-*.exe
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "Desktop shortcut"; Flags: unchecked
Name: "startup"; Description: "Start TURMO with Windows (hidden in the tray, starts the Monitor)"

[Files]
Source: "..\turmo-gui\target\release\turmo-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\turmo-monitor\target\release\turmo-monitor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\turmo-helper\target\release\turmo-helper.exe"; DestDir: "{app}\helper"; Flags: ignoreversion
Source: "..\themes\*"; DestDir: "{app}\themes"; Flags: ignoreversion recursesubdirs
; installed under a new name: Windows keeps the picture of an icon file by its path, and showed the old one
Source: "turmo.ico"; DestDir: "{app}"; DestName: "turmo-logo.ico"; Flags: ignoreversion
Source: "..\turmo-gui\assets\turmo_icon.png"; DestDir: "{app}"; DestName: "turmo-logo.png"; Flags: ignoreversion
Source: "helper_task.ps1"; DestDir: "{app}\installer"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{autodesktop}\TURMO Display Control v4.lnk"
; leftovers of the v3 (PyInstaller) install in the same folder
Type: files; Name: "{app}\TURMO-Display-Control.exe"
Type: filesandordirs; Name: "{app}\_internal"
Type: filesandordirs; Name: "{app}\TURMO-Monitor"
Type: filesandordirs; Name: "{app}\TURMO-CpuTempHelper"
Type: filesandordirs; Name: "{app}\TURMO-CpuTempHelper-rs"
Type: files; Name: "{app}\turmo.ico"

[Icons]
Name: "{group}\TURMO Display Control"; Filename: "{app}\turmo-gui.exe"; IconFilename: "{app}\turmo-logo.ico"; AppUserModelID: "TURMO.DisplayControl"
Name: "{autodesktop}\TURMO"; Filename: "{app}\turmo-gui.exe"; IconFilename: "{app}\turmo-logo.ico"; Tasks: desktopicon; AppUserModelID: "TURMO.DisplayControl"

[Registry]
; Name shown on the tray notifications (the GUI writes the same key at start, for a portable copy).
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\TURMO.DisplayControl"; ValueType: string; ValueName: "DisplayName"; ValueData: "TURMO Display Control"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\TURMO.DisplayControl"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\turmo-logo.png"
; Same entry as the Settings switch (value TURMO), so it replaces the v3 entry. Removed again on uninstall.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "TURMO"; ValueData: """{app}\turmo-gui.exe"" --startup"; Tasks: startup; Flags: uninsdeletevalue

[Run]
; Registers the elevated CPU temperature task (replaces the v3 task of the same name). No driver is installed here.
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\installer\helper_task.ps1"" -Action install -Dir ""{app}\helper"""; Flags: runhidden waituntilterminated; StatusMsg: "Enabling CPU temperature..."
Filename: "{app}\turmo-gui.exe"; Description: "Start TURMO Display Control"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\installer\helper_task.ps1"" -Action remove -Dir ""{app}\helper"""; Flags: runhidden waituntilterminated; RunOnceId: "RemoveTurmoHelperTask"

[UninstallDelete]
; Everything the app made at run time goes too (the files Inno installed are already removed). The app folder only when its
; name is the default one: a user who picked "Documents" (or "TURMO-photos") as the folder must not lose it.
Type: filesandordirs; Name: "{app}"; Check: AppFolderIsOurs
Type: filesandordirs; Name: "{localappdata}\TURMO"

[Code]
const OldV4Key = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{5D2F7A38-1C4E-4B9A-8E63-A7C0B4D91E24}_is1';

// The first v0.4 builds were a separate install ("TURMO Display Control v4"): uninstall it silently (its uninstaller keeps the
// settings when silent) so that only the one install remains.
procedure RemoveOldV4;
var
  Cmd: String;
  Code, Waited: Integer;
begin
  if not RegQueryStringValue(HKLM, OldV4Key, 'UninstallString', Cmd) then Exit;
  Cmd := RemoveQuotes(Cmd);
  if not FileExists(Cmd) then Exit;
  Exec(Cmd, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code);
  while RegKeyExists(HKLM, OldV4Key) and (Waited < 60) do begin Sleep(500); Waited := Waited + 1; end;
end;

// The helper runs elevated at every logon: its folder must be one only an administrator can write to. In a folder like
// C:\Users\x\TURMO any program of the user could replace turmo-helper.exe and get administrator rights with no prompt.
function UnderProgramFiles(Dir: String): Boolean;
var
  D: String;
begin
  D := AddBackslash(LowerCase(ExpandFileName(Dir)));
  Result := (Pos(AddBackslash(LowerCase(ExpandConstant('{pf}'))), D) = 1) or (Pos(AddBackslash(LowerCase(ExpandConstant('{pf32}'))), D) = 1);
end;

const NeedProgramFiles = 'TURMO must be installed in a folder under Program Files: its CPU temperature helper runs with administrator rights, so the folder must not be writable by normal programs.';

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and not UnderProgramFiles(WizardDirValue) then begin
    MsgBox(NeedProgramFiles, mbError, MB_OK);
    Result := False;
  end;
end;

// Upgrade over a running copy: the elevated helper holds its file open. Remove its task and stop it by exact path first
// (also frees port 18234 from a v3 helper); [Run] registers the task again. GUI and Monitor are closed by Restart Manager.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Script: String;
begin
  // also for /SILENT and /DIR=: NextButtonClick does not run there
  if not UnderProgramFiles(ExpandConstant('{app}')) then begin Result := NeedProgramFiles; Exit; end;
  Result := '';
  RemoveOldV4;
  Script := ExpandConstant('{app}\installer\helper_task.ps1');
  if FileExists(Script) then
    Exec('powershell.exe', '-NoProfile -ExecutionPolicy Bypass -File "' + Script + '" -Action remove -Dir "' +
      ExpandConstant('{app}\helper') + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function AppFolderIsOurs: Boolean;
begin
  Result := CompareText(ExtractFileName(RemoveBackslash(ExpandConstant('{app}'))), 'TURMO Display Control') = 0;
end;

// Uninstall: stop the GUI and Monitor of this install by exact path, then ask whether to delete settings (default: keep;
// %APPDATA%\TURMO is kept by default; silent: deleted). Run-time leftovers are removed by [UninstallDelete].
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
  RunValue: String;
begin
  if CurUninstallStep = usUninstall then
    Exec('powershell.exe', '-NoProfile -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\installer\helper_task.ps1') +
      '" -Action stop-app -Dir "' + ExpandConstant('{app}') + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if CurUninstallStep = usPostUninstall then begin
    // The Settings switch writes this value even when the installer task was not ticked, so the uninstaller removes it too.
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'TURMO', RunValue) and (Pos('turmo-gui.exe', LowerCase(RunValue)) > 0) then
      RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'TURMO');
    // Settings and custom themes: asked (default No); a silent uninstall deletes them too, as asked for a full removal.
    if UninstallSilent or (MsgBox('Also delete your settings and custom themes (%APPDATA%\TURMO)?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES) then
      DelTree(ExpandConstant('{userappdata}\TURMO'), True, True, True);
  end;
end;
