# Tries the setup, run by .github/workflows/release.yml on a fresh machine with administrator rights:
# over the MSI 0.2.3, over the MSI for all users, over a newer version and as an update, and removes it each time.
param([Parameter(Mandatory)] $setup, [Parameter(Mandatory)] $newer, [Parameter(Mandatory)] $version)
$ErrorActionPreference = 'Stop'
$msi = "$env:RUNNER_TEMP\old.msi"
Invoke-WebRequest 'https://github.com/DcBexter/MetaboliteDetector/releases/download/v0.2.3/MetaboliteDetector-0.2.3-windows-x64.msi' -OutFile $msi
if ((Get-FileHash $msi).Hash -ne '8e66049947700325334cbddd6f7df04193600f924b72df154e080b71397f52c7') { throw 'The MSI 0.2.3 is not the published one' }
$user = "$env:LOCALAPPDATA\Programs\MetaboliteDetector"
$all = "$env:ProgramFiles\MetaboliteDetector"
$settings = "$env:APPDATA\MetaboliteDetector\update.txt"

function Invoke-Checked($file, $arguments) {
  $process = Start-Process $file $arguments -Wait -PassThru
  if ($process.ExitCode) { throw "$file $arguments ended with $($process.ExitCode)" }
}
function Get-Installed {
  'HKCU:', 'HKLM:' | ForEach-Object { Get-ItemProperty "$_\Software\Microsoft\Windows\CurrentVersion\Uninstall\*" -ErrorAction Ignore } |
    Where-Object DisplayName -eq 'MetaboliteDetector'
}
function Assert-Installed($dir, $wanted, $what) {
  $found = @(Get-Installed)
  $found | Format-List PSChildName, DisplayVersion, InstallLocation | Out-String | Write-Host
  if ($found.Count -ne 1 -or $found[0].DisplayVersion -ne $wanted) { throw "${what}: not exactly one entry with $wanted" }
  foreach ($file in 'metabolite-detector.exe', 'md-cli.exe', 'README.md', 'LICENSE.txt', 'LIZENZEN.txt') {
    if (!(Test-Path "$dir\$file")) { throw "${what}: missing $dir\$file" }
  }
  if ((Get-FileHash "$dir\metabolite-detector.exe").Hash -ne (Get-FileHash 'target\release\metabolite-detector.exe').Hash) { throw "${what}: still the old program" }
  if ((Get-Content $settings -Raw) -notlike 'auto=0*') { throw "${what}: the settings changed" }
}
function Uninstall-Setup($dir) {
  Start-Process "$dir\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -Wait
  # it deletes itself only after it has ended
  for ($i = 0; $i -lt 20 -and (Test-Path $dir); $i++) { Start-Sleep 1 }
  if (Test-Path $dir) { throw "Left behind: $((Get-ChildItem $dir -Recurse).FullName)" }
  if (Get-Installed) { throw 'Still listed as installed' }
  if (!(Test-Path $settings)) { throw 'The settings are gone' }
}
$silent = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'

# no search for updates while the program runs here
$null = New-Item $settings -Force -Value "auto=0`n"

Write-Host '--- a setup that fails leaves the previous version as it was'
Invoke-Checked msiexec.exe "/i `"$msi`" /qn /norestart"
$before = (Get-FileHash "$user\metabolite-detector.exe").Hash
$lock = [IO.File]::Open("$user\md-cli.exe", 'Open', 'Read', 'Read')
$process = Start-Process $setup "$silent /CURRENTUSER /NOCLOSEAPPLICATIONS" -Wait -PassThru
$lock.Close()
if (!$process.ExitCode) { throw 'The setup should have failed: md-cli.exe was in use' }
if (@(Get-Installed).DisplayVersion -ne '0.2.3' -or (Get-FileHash "$user\metabolite-detector.exe").Hash -ne $before) { throw 'The failed setup changed the previous version' }

Write-Host '--- over the MSI, as the app does it there'
Invoke-Checked $setup '/SILENT /CURRENTUSER /NORESTART'
Assert-Installed $user $version 'Over the MSI'
foreach ($place in 'Desktop', 'Programs') {
  $link = Join-Path ([Environment]::GetFolderPath($place)) 'MetaboliteDetector.lnk'
  if (!(Test-Path $link)) { throw "Missing: $link" }
}
$app = Start-Process "$user\metabolite-detector.exe" -PassThru
$null = $app.Handle # or ExitCode stays empty
for ($i = 0; $i -lt 60 -and !$app.HasExited -and $app.MainWindowTitle -notlike 'MetaboliteDetector*'; $i++) { Start-Sleep 1; $app.Refresh() }
if ($app.HasExited) { throw "The program ended with $($app.ExitCode)" }
if ($app.MainWindowTitle -notlike 'MetaboliteDetector*') { $app.Kill(); throw 'The program shows no window' }
Start-Sleep 5
$null = $app.CloseMainWindow()
if (!$app.WaitForExit(30000)) { $app.Kill(); throw 'The program does not close' }
& "$user\md-cli.exe" --help
if ($LASTEXITCODE) { throw "md-cli ended with $LASTEXITCODE" }

Write-Host '--- back from a newer version'
Invoke-Checked $newer "$silent /CURRENTUSER"
Invoke-Checked $setup "$silent /CURRENTUSER"
Assert-Installed $user $version 'Over a newer version'

Write-Host '--- as the app does it from now on: every option is known, so nobody has to click'
$process = Start-Process $setup '/UPDATE=1 /CURRENTUSER /NORESTART' -PassThru
$null = $process.Handle # or ExitCode stays empty
if (!$process.WaitForExit(90000)) { $process.Kill(); throw 'The update waits for someone' }
if ($process.ExitCode) { throw "The update ended with $($process.ExitCode)" }
Assert-Installed $user $version 'As an update'
Get-ChildItem $user -Recurse -Include *.exe.alt, *.dll.alt | Remove-Item # the app does this after its start
Uninstall-Setup $user

Write-Host '--- over the MSI for all users'
Invoke-Checked msiexec.exe "/i `"$msi`" ALLUSERS=1 /qn /norestart"
$process = Start-Process $setup "$silent /CURRENTUSER" -Wait -PassThru
if (!$process.ExitCode) { throw 'Without administrator rights the setup must not touch an installation for all users' }
if ((Test-Path $user) -or @(Get-Installed).DisplayVersion -ne '0.2.3') { throw 'The installation for all users changed' }
Invoke-Checked $setup "$silent /ALLUSERS"
Assert-Installed $all $version 'Over the MSI for all users'
Uninstall-Setup $all
