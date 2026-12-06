; mathtype-rs 的 Windows 安装包。由 ci/release/package-windows.ps1 用 ISCC 编译，
; 四个 define 由命令行传入：
;   Version       工作区版本，例如 0.8.0
;   Architecture  x64 或 arm64，默认 x64
;   StageDir      已暂存的发布树，包含四个组件与 install.ps1
;   OutputDir     安装包输出目录
;
; 两种安装模式，启动时由 Inno 的模式对话框选择，静默安装用 /ALLUSERS 或 /CURRENTUSER：
;   完整模式  提权装到 Program Files，OLE 对象服务器用机器级注册，Word 可插入与双击编辑。
;   精简模式  装到 %LOCALAPPDATA%\Programs\mathtype-rs，不注册 OLE，Word 内嵌公式不可用。
; 用户数据在 %APPDATA%\mathtype-rs，卸载默认保留，交互卸载结束时询问是否删除。
; 宿主检测与注册交给 install.ps1，安装包只负责落文件、建快捷方式与调用它。
; 开始菜单与桌面各建一个快捷方式，桌面项列在附加任务里并默认勾选。
;
; ARM64 包里编辑器是 ARM64，Word 加载项与 OLE 对象服务器是 x64，因此安装包要求
; 同时具备 ARM64 与 x64 模拟能力，只落在 ARM64 Windows 11 上。

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Architecture
  #define Architecture "x64"
#endif
#ifndef StageDir
  #define StageDir "..\..\release-out\windows-stage"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\release-out"
#endif

#if Architecture == "arm64"
  #define ArchitecturesAllowed "arm64 and x64compatible"
  #define ArchitecturesInstallIn64BitMode "arm64"
#else
  #define ArchitecturesAllowed "x64compatible"
  #define ArchitecturesInstallIn64BitMode "x64compatible"
#endif

[Setup]
AppId={{7E2C4B19-8A63-4D52-9C41-3F86B0D5E7A2}
AppName=mathtype-rs
AppVersion={#Version}
AppVerName=mathtype-rs {#Version}
AppPublisher=cislunarspace
AppPublisherURL=https://github.com/ouyangjiahong26/mathtype-rs
DefaultDirName={autopf}\mathtype-rs
DefaultGroupName=mathtype-rs
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
OutputDir={#OutputDir}
OutputBaseFilename=mathtype-rs-{#Version}-windows-{#Architecture}-setup
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed={#ArchitecturesAllowed}
ArchitecturesInstallIn64BitMode={#ArchitecturesInstallIn64BitMode}
UninstallDisplayIcon={app}\mathtype-rs.exe
; 安装程序与卸载项自己的图标。相对路径以本文件所在目录为基准。
SetupIconFile=..\..\assets\brand\icon.ico
WizardStyle=modern
SetupLogging=yes
; 界面文字按 Windows 显示语言选语言（见 [Languages]）。不弹语言选择对话框，
; 也不用上次安装记录的语言，每次安装都按当前显示语言判定。
ShowLanguageDialog=no
UsePreviousLanguage=no

[Languages]
; 第一项是兜底：显示语言与两个条目都不匹配时用英文。Inno 的匹配规则是先比
; 完整语言标识，再比主语言标识，主语言是 zh（0x04）且两侧默认代码页同为 936
; 的（zh-CN、zh-SG 等简体变体）得到中文。Inno 还排除简繁混选：繁体中文
; Windows（0x0404、0x0C04 等，代码页 950）不会匹配简体条目，落到英文。
; 简体中文语言文件取自 jrsoftware/issrc 标签 is-6_7_1 的
; Files/Languages/Unofficial/ChineseSimplified.isl，未做修改。Inno Setup 的
; 官方安装包不带它：6.7.4 的 Languages 目录只有 29 种语言，没有简体中文。
; CI 用 chocolatey 装的也是官方安装包，所以随仓库分发。
; 该文件按 Inno Setup License 授权，维护者是 Zhenghan Yang，许可原文在
; third-party-licenses/Inno-Setup-License.txt。
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[CustomMessages]
; 向导里项目自己的界面文字。不带前缀的条目对所有语言生效，作为英文文案，
; chinesesimplified. 前缀的条目只对简体中文生效，两种语言的条目一一对应。
AdditionalTasks=Additional tasks:
chinesesimplified.AdditionalTasks=附加任务：
CreateDesktopShortcut=Create a desktop shortcut
chinesesimplified.CreateDesktopShortcut=创建桌面快捷方式
LaunchMathtypeRs=Launch mathtype-rs
chinesesimplified.LaunchMathtypeRs=启动 mathtype-rs
ConfigureAddinsFailed=Failed to configure the Word, WPS and LibreOffice add-ins. See the installation log at %1.
chinesesimplified.ConfigureAddinsFailed=配置 Word、WPS 与 LibreOffice 加载项失败。安装日志见 %1。
LiteModeNotice=Lite mode registers only the per-user add-ins and not the OLE object server, so embedded equations in Word documents cannot be inserted or opened for editing. For full functionality, run the installer again and choose "Install for all users".
chinesesimplified.LiteModeNotice=精简模式只注册当前用户的加载项，不注册 OLE 对象服务器，Word 文档里的内嵌公式不能插入或双击编辑。需要完整功能请重新运行安装包并选择“为所有用户安装”。
DeleteUserDataPrompt=Also delete user data (equation libraries, settings and recent files)?
chinesesimplified.DeleteUserDataPrompt=是否同时删除用户数据（公式库、设置与最近文件）？

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopShortcut}"; GroupDescription: "{cm:AdditionalTasks}"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\install.ps1"; DestDir: "{app}"; Flags: ignoreversion; AfterInstall: RunConfiguration

[Icons]
Name: "{autoprograms}\mathtype-rs"; Filename: "{app}\mathtype-rs.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\mathtype-rs"; Filename: "{app}\mathtype-rs.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\mathtype-rs.exe"; Description: "{cm:LaunchMathtypeRs}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
var
  LiteNoticeShown: Boolean;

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
var
  Scope: String;
begin
  // 在文件复制阶段的 AfterInstall 里执行，RaiseException 会让 Inno 回滚并
  // 以非零退出。CurStepChanged(ssPostInstall) 里抛出的异常只记日志，安装仍会
  // 报告成功。完整模式注册机器级 OLE，精简模式只注册当前用户加载项。
  if IsAdminInstallMode then
    Scope := 'Machine'
  else
    Scope := 'Lite';
  if not RunPowerShell('-Scope ' + Scope) then
    // Inno 把以“[”起头的行一律当成节标记，[Code] 里也不例外，所以参数列表不另起一行。
    RaiseException(
      FmtMessage(CustomMessage('ConfigureAddinsFailed'), [ExpandConstant('{app}\install-log.txt')]));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpSelectDir) and (not IsAdminInstallMode) and (not LiteNoticeShown) then
  begin
    LiteNoticeShown := True;
    SuppressibleMsgBox(CustomMessage('LiteModeNotice'),
      mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
  Scope: String;
begin
  if IsAdminInstallMode then
    Scope := 'Machine'
  else
    Scope := 'Lite';
  if CurUninstallStep = usUninstall then
  begin
    if not RunPowerShell('-Uninstall -Scope ' + Scope) then
      Log('清理加载项返回非零，继续卸载');
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{userappdata}\mathtype-rs');
    // 静默卸载不询问，直接保留用户数据。
    if (not UninstallSilent) and DirExists(DataDir) then
    begin
      if SuppressibleMsgBox(CustomMessage('DeleteUserDataPrompt') + #13#10 +
          DataDir, mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
        DelTree(DataDir, True, True, True);
    end;
  end;
end;
