; ISCC /DVersion=X.Y.Z packaging\windows.iss, built by .github/workflows/release.yml.
; The part all programs share is https://github.com/DcBexter/rust-bausteine (installer/basis.iss), expected in .gemeinsam:
; git clone https://github.com/DcBexter/rust-bausteine .gemeinsam. Here is only what is special about MetaboliteDetector.
#define Id "0F1BAA10-409F-4E31-9643-8003B9458FCC"
#define Name "MetaboliteDetector"
#define Programm "metabolite-detector"
#define Exe "metabolite-detector.exe"
#define Repo "MetaboliteDetector"
; Up to 0.2.3 there was an MSI. Its UpgradeCode finds every version of it.
#define MsiUpgradeCode "{2E75E840-1C36-4010-9049-025727FAE50E}"

[Setup]
; For all users: MetaboliteDetector-Setup.exe /ALLUSERS
PrivilegesRequiredOverridesAllowed=commandline
; Once the MSI is gone, cancelling would leave no version at all.
AllowCancelDuringInstall=no

[Dirs]
; Over the MSI the folder is there already, and the setup would leave it behind when it is removed.
Name: "{app}"; Flags: uninsalwaysuninstall

[Files]
; The first file, so the MSI goes once running programs are closed and before anything new is written.
Source: "..\target\release\md-cli.exe"; DestDir: "{app}"; Flags: ignoreversion; BeforeInstall: RemoveMsi
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

#include "..\.gemeinsam\installer\basis.iss"

[CustomMessages]
en.ForAllUsers=MetaboliteDetector is installed for all users of this computer. Replacing it needs administrator rights. Continue as an administrator?
de.ForAllUsers=MetaboliteDetector ist für alle Benutzer dieses Computers installiert. Zum Ersetzen sind Administratorrechte nötig. Als Administrator fortfahren?
en.MsiStays=The previous version of MetaboliteDetector could not be removed (error %1). Please remove it under Settings, Apps, then start this setup again.
de.MsiStays=Die bisherige Version von MetaboliteDetector ließ sich nicht entfernen (Fehler %1). Bitte entfernen Sie sie unter Einstellungen, Apps und starten Sie dieses Setup dann erneut.

[Code]
function MsiEnumRelatedProducts(UpgradeCode: String; Reserved, Index: Cardinal; Product: String): Cardinal;
  external 'MsiEnumRelatedProductsW@msi.dll stdcall';
function MsiGetProductInfo(Product, Name, Value: String; var Size: Cardinal): Cardinal;
  external 'MsiGetProductInfoW@msi.dll stdcall';

// The installed MSI number Index, false if there is none.
function MsiProduct(Index: Cardinal; var Product: String): Boolean;
begin
  // 38 characters and the zero at the end
  Product := StringOfChar(' ', 39);
  Result := MsiEnumRelatedProducts('{#MsiUpgradeCode}', 0, Index, Product) = 0;
  Product := Copy(Product, 1, 38);
end;

function IsForAllUsers(Product: String): Boolean;
var
  Value: String;
  Size: Cardinal;
begin
  Size := 10;
  Value := StringOfChar(' ', Size);
  Result := (MsiGetProductInfo(Product, 'AssignmentType', Value, Size) = 0) and (Copy(Value, 1, Size) = '1');
end;

function InstalledForAllUsers: Boolean;
var
  Product: String;
  Index: Cardinal;
begin
  Result := RegKeyExists(HKLM64, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#Id}}_is1');
  Index := 0;
  while not Result and MsiProduct(Index, Product) do
  begin
    Result := IsForAllUsers(Product);
    Index := Index + 1;
  end;
end;

// Without administrator rights an installation for all users stays as it is: a second one beside it would only confuse.
function InitializeSetup: Boolean;
var
  Code: Integer;
begin
  Result := IsAdminInstallMode or not InstalledForAllUsers;
  if Result then
    exit;
  Log('Installed for all users, needs /ALLUSERS');
  if not WizardSilent and (MsgBox(CustomMessage('ForAllUsers'), mbConfirmation, MB_YESNO) = IDYES) then
    ShellExec('runas', ExpandConstant('{srcexe}'), '/ALLUSERS', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

// Opens the file for writing, which fails while it is in use.
procedure CheckNotInUse(FileName: String);
begin
  if FileExists(FileName) then
    TFileStream.Create(FileName, fmOpenReadWrite or fmShareExclusive).Free;
end;

procedure RemoveMsi;
var
  Product: String;
  Code: Integer;
begin
  // Once the MSI is gone, a setup that fails could not bring it back. So nothing may be in the way before.
  CheckNotInUse(ExpandConstant('{app}\{#Exe}'));
  CheckNotInUse(ExpandConstant('{app}\md-cli.exe'));
  while MsiProduct(0, Product) do
  begin
    Log('Removing the MSI ' + Product);
    if not Exec(ExpandConstant('{sys}\msiexec.exe'), '/x ' + Product + ' /qn /norestart', '', SW_HIDE, ewWaitUntilTerminated, Code)
      or ((Code <> 0) and (Code <> 3010)) then
      RaiseException(FmtMessage(CustomMessage('MsiStays'), [IntToStr(Code)]));
  end;
end;
