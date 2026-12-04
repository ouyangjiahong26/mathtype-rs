; mathtype-rs 的 Windows 安装包。由 ci/release/package-windows.ps1 用 ISCC 编译，
; 三个 define 由命令行传入：
;   Version    工作区版本，例如 0.8.0
;   StageDir   已暂存的发布树，包含四个组件与 install.ps1
;   OutputDir  安装包输出目录
;
; 所有文件按用户安装到 %LOCALAPPDATA%\Programs\mathtype-rs，注册在 HKCU。
; 用户数据在 %APPDATA%\mathtype-rs，卸载默认保留，交互卸载结束时询问是否删除。
; 宿主检测与注册交给 install.ps1，安装包只负责落文件、建快捷方式与调用它。
; 开始菜单与桌面各建一个快捷方式，桌面项列在附加任务里并默认勾选。

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef StageDir
  #define StageDir "..\..\release-out\windows-stage"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\release-out"
#endif

[Setup]
AppId={{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}
AppName=mathtype-rs
AppVersion={#Version}
AppVerName=mathtype-rs {#Version}
AppPublisher=cislunarspace
AppPublisherURL=https://github.com/ouyangjiahong26/mathtype-rs
DefaultDirName={localappdata}\Programs\mathtype-rs
DefaultGroupName=mathtype-rs
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#OutputDir}
OutputBaseFilename=mathtype-rs-{#Version}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\mathtype-rs.exe
; 安装程序与卸载项自己的图标。相对路径以本文件所在目录为基准。
SetupIconFile=..\..\assets\brand\icon.ico
WizardStyle=modern
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务："

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\install.ps1"; DestDir: "{app}"; Flags: ignoreversion; AfterInstall: RunConfiguration

[Icons]
Name: "{autoprograms}\mathtype-rs"; Filename: "{app}\mathtype-rs.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\mathtype-rs"; Filename: "{app}\mathtype-rs.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\mathtype-rs.exe"; Description: "启动 mathtype-rs"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
function RunPowerShell(Extra: String): Boolean;
var
  Code: Integer;
  Args: String;
begin
  Args := '-NoProfile -ExecutionPolicy Bypass -File "' +
    ExpandConstant('{app}\install.ps1') + '"';
  if Extra <> '' then
    Args := Args + ' ' + Extra;
  Code := -1;
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      Args, '', SW_HIDE, ewWaitUntilTerminated, Code) then
  begin
    Result := False;
    exit;
  end;
  Result := Code = 0;
end;

procedure RunConfiguration;
begin
  // 在文件复制阶段的 AfterInstall 里执行，RaiseException 会让 Inno 回滚并
  // 以非零退出。CurStepChanged(ssPostInstall) 里抛出的异常只记日志，安装仍会
  // 报告成功。
  if not RunPowerShell('') then
    RaiseException('配置 Word、WPS 与 LibreOffice 加载项失败。安装日志见 ' +
      ExpandConstant('{app}\install-log.txt') + '。');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    if not RunPowerShell('-Uninstall') then
      Log('清理加载项返回非零，继续卸载');
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{userappdata}\mathtype-rs');
    // 静默卸载不询问，直接保留用户数据。
    if (not UninstallSilent) and DirExists(DataDir) then
    begin
      if SuppressibleMsgBox('是否同时删除用户数据（公式库、设置与最近文件）？' + #13#10 +
          DataDir, mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
        DelTree(DataDir, True, True, True);
    end;
  end;
end;
