; ShapePilot – Windows-Setup (Inno Setup, wie PanePilot). Übersetzt im Build-Workflow:
;   ISCC /DAppVersion=0.8.7 /DSourceDir=…\out /DIconFile=…\shapepilot.ico /O…\dist shapepilot.iss
; Die Dateitypen .spdx, .sptx und .spss werden für alle Benutzer zugeordnet (Häkchen, an);
; Visio-Dateien (.vsdx, .vssx) bekommen ShapePilot nur unter „Öffnen mit“.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{9C2E7B41-5A3D-4F18-B6E2-3D7A1C4F8E25}
AppName=ShapePilot
AppVersion={#AppVersion}
AppVerName=ShapePilot {#AppVersion}
AppPublisher=NEA1971
AppPublisherURL=https://github.com/NEA1971/ShapePilot
AppSupportURL=https://github.com/NEA1971/ShapePilot/issues
AppUpdatesURL=https://github.com/NEA1971/ShapePilot/releases
DefaultDirName={autopf}\ShapePilot
DefaultGroupName=ShapePilot
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputBaseFilename=ShapePilot-{#AppVersion}-windows-x64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\shapepilot.exe
UninstallDisplayName=ShapePilot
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
de.AssocTask=Dateitypen .spdx, .sptx und .spss mit ShapePilot öffnen (Visio-Dateien unter „Öffnen mit“)
en.AssocTask=Open .spdx, .sptx and .spss files with ShapePilot (Visio files under "Open with")
de.AssocGroup=Dateitypen:
en.AssocGroup=File types:
de.TypeDrawing=ShapePilot-Zeichnung
en.TypeDrawing=ShapePilot drawing
de.TypeTemplate=ShapePilot-Vorlage
en.TypeTemplate=ShapePilot template
de.TypeStencil=ShapePilot-Schablone
en.TypeStencil=ShapePilot stencil

[Tasks]
Name: "fileassoc"; Description: "{cm:AssocTask}"; GroupDescription: "{cm:AssocGroup}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
; Der Schablonenordner im Dokumente-Ordner (bleibt bei der Deinstallation); ShapePilot legt die
; mitgelieferten Schablonen beim ersten Start hinein.
Name: "{userdocs}\ShapePilot\Schablonen"; Flags: uninsneveruninstall

[InstallDelete]
; Seit 1.22.19 nicht mehr mitgeliefert
Type: files; Name: "{app}\stencils\de\Architektur und Bl*.spss"
Type: files; Name: "{app}\stencils\en\Architecture and bl*.spss"

[Files]
; Enthält die Datei PACKAGE mit „winsetup“: ShapePilot erkennt daran die Setup-Installation.
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Registry]
Root: HKA; Subkey: "Software\Classes\.spdx"; ValueType: string; ValueName: ""; ValueData: "ShapePilot.Drawing"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Drawing"; ValueType: string; ValueName: ""; ValueData: "{cm:TypeDrawing}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Drawing\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"",-2"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Drawing\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.sptx"; ValueType: string; ValueName: ""; ValueData: "ShapePilot.Template"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Template"; ValueType: string; ValueName: ""; ValueData: "{cm:TypeTemplate}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Template\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"",-3"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Template\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.spss"; ValueType: string; ValueName: ""; ValueData: "ShapePilot.Stencil"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Stencil"; ValueType: string; ValueName: ""; ValueData: "{cm:TypeStencil}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Stencil\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"",-4"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Stencil\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"" ""%1"""; Tasks: fileassoc
; Visio-Dateien: nur „Öffnen mit“
Root: HKA; Subkey: "Software\Classes\ShapePilot.Visio"; ValueType: string; ValueName: ""; ValueData: "Visio (ShapePilot)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Visio\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"",0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\ShapePilot.Visio\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\shapepilot.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.vsdx\OpenWithProgids"; ValueType: none; ValueName: "ShapePilot.Visio"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.vssx\OpenWithProgids"; ValueType: none; ValueName: "ShapePilot.Visio"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot.exe\SupportedTypes"; ValueType: string; ValueName: ".spdx"; ValueData: ""; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot.exe\SupportedTypes"; ValueType: string; ValueName: ".sptx"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot.exe\SupportedTypes"; ValueType: string; ValueName: ".spss"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot.exe\SupportedTypes"; ValueType: string; ValueName: ".vsdx"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\shapepilot.exe\SupportedTypes"; ValueType: string; ValueName: ".vssx"; ValueData: ""; Tasks: fileassoc

[Icons]
Name: "{autoprograms}\ShapePilot"; Filename: "{app}\shapepilot.exe"
Name: "{autodesktop}\ShapePilot"; Filename: "{app}\shapepilot.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\shapepilot.exe"; Description: "{cm:LaunchProgram,ShapePilot}"; Flags: nowait postinstall skipifsilent
