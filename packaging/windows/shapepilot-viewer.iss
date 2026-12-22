; ShapePilot Viewer – Windows-Setup (Inno Setup, 1.19.3). Übersetzt im Build-Workflow:
;   ISCC /DAppVersion=1.19.3 /DSourceDir=…\viewsetup /DIconFile=…\shapepilot-viewer.ico /O…\dist shapepilot-viewer.iss
; Der Viewer ist dasselbe Programm wie ShapePilot, als shapepilot-viewer.exe: daran erkennt es,
; dass es der Viewer ist. .spdx-Dateien öffnet er nur dann von selbst, wenn sie nicht schon
; ShapePilot gehören; sonst steht er unter „Öffnen mit“.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{4F7A2C93-1B6E-4D58-9A30-6E2C8B5D7F14}
AppName=ShapePilot Viewer
AppVersion={#AppVersion}
AppVerName=ShapePilot Viewer {#AppVersion}
AppPublisher=NEA1971
AppPublisherURL=https://github.com/NEA1971/ShapePilot
AppSupportURL=https://github.com/NEA1971/ShapePilot/issues
AppUpdatesURL=https://github.com/NEA1971/ShapePilot/releases
DefaultDirName={autopf}\ShapePilot Viewer
DefaultGroupName=ShapePilot Viewer
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputBaseFilename=ShapePilot-Viewer-{#AppVersion}-windows-x64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\shapepilot-viewer.ico
UninstallDisplayName=ShapePilot Viewer
ChangesAssociations=yes
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
LicenseFile={#SourceDir}\LICENSE-MIT

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
de.AssocTask=ShapePilot-Zeichnungen (.spdx) mit dem Viewer öffnen, wenn ShapePilot nicht installiert ist (sonst unter „Öffnen mit“)
en.AssocTask=Open ShapePilot drawings (.spdx) with the Viewer when ShapePilot is not installed (else under "Open with")
de.AssocGroup=Dateitypen:
en.AssocGroup=File types:
de.TypeDrawing=ShapePilot-Zeichnung
en.TypeDrawing=ShapePilot drawing

[Tasks]
Name: "fileassoc"; Description: "{cm:AssocTask}"; GroupDescription: "{cm:AssocGroup}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Registry]
; Der Viewer als eigener Dateityp-Eintrag, immer unter „Öffnen mit“
Root: HKA; Subkey: "Software\Classes\ShapePilotViewer.Drawing"; ValueType: string; ValueName: ""; ValueData: "{cm:TypeDrawing}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilotViewer.Drawing\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot-viewer.ico"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilotViewer.Drawing\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot-viewer.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.spdx\OpenWithProgids"; ValueType: none; ValueName: "ShapePilotViewer.Drawing"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot-viewer.exe\SupportedTypes"; ValueType: string; ValueName: ".spdx"; ValueData: ""; Flags: uninsdeletekey; Tasks: fileassoc
; Nur ohne ShapePilot: .spdx öffnet von selbst mit dem Viewer
Root: HKA; Subkey: "Software\Classes\.spdx"; ValueType: string; ValueName: ""; ValueData: "ShapePilotViewer.Drawing"; Flags: uninsdeletevalue; Tasks: fileassoc; Check: NotShapePilot

[Icons]
Name: "{autoprograms}\ShapePilot Viewer"; Filename: "{app}\shapepilot-viewer.exe"; IconFilename: "{app}\shapepilot-viewer.ico"
Name: "{autodesktop}\ShapePilot Viewer"; Filename: "{app}\shapepilot-viewer.exe"; IconFilename: "{app}\shapepilot-viewer.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\shapepilot-viewer.exe"; Description: "{cm:LaunchProgram,ShapePilot Viewer}"; Flags: nowait postinstall skipifsilent

[Code]
{ .spdx gehört schon ShapePilot (dessen Setup hat den Dateityp ShapePilot.Drawing eingetragen). }
function NotShapePilot: Boolean;
var
  Current: String;
begin
  Result := True;
  if RegQueryStringValue(HKA, 'Software\Classes\.spdx', '', Current) then
    Result := CompareText(Current, 'ShapePilot.Drawing') <> 0;
end;
