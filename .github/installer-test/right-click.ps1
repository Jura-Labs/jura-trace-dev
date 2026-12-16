# Checks the "Check with Jura Trace" right-click entry that the NSIS
# installer hooks write (src-tauri/installer-hooks.nsi, W48-17, v1.3.1).
#
#   -Mode snapshot  record the current opener for each image type
#   -Mode present   the entry is there for every type, its command runs
#                   -Exe with --check "%1", and the openers are unchanged
#   -Mode absent    the entry is gone for every type, nothing is left
#                   behind that was not there before, and the openers are
#                   unchanged
#
# "Opener" means the default value of HKCU\Software\Classes\.<ext>, the
# merged HKEY_CLASSES_ROOT\.<ext>, and the user's UserChoice ProgId. A
# value that was absent before must still be absent.
param(
  [Parameter(Mandatory)][ValidateSet('snapshot', 'present', 'absent')][string]$Mode,
  [string]$Exe,
  [string]$Snapshot = 'artefacts/right-click-before.json'
)
$ErrorActionPreference = 'Stop'

$types = @('jpg', 'jpeg', 'png', 'tif', 'tiff', 'webp', 'avif', 'heic', 'heif')
$verb = 'JuraTrace.Check'
$sfa = 'HKCU:\Software\Classes\SystemFileAssociations'

function Get-DefaultValue([string]$path) {
  $key = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
  if ($null -eq $key) { return '<no key>' }
  $v = $key.GetValue('')
  if ($null -eq $v) { return '<no value>' }
  return [string]$v
}

function Get-OpenerState {
  $state = [ordered]@{}
  foreach ($t in $types) {
    $choice = Get-ItemProperty -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.$t\UserChoice" -ErrorAction SilentlyContinue
    $state[$t] = [ordered]@{
      hkcu       = Get-DefaultValue "HKCU:\Software\Classes\.$t"
      hkcr       = Get-DefaultValue "Registry::HKEY_CLASSES_ROOT\.$t"
      userChoice = if ($choice) { [string]$choice.ProgId } else { '<none>' }
      sfaKey     = Test-Path -LiteralPath "$sfa\.$t"
      sfaShell   = Test-Path -LiteralPath "$sfa\.$t\shell"
    }
  }
  return $state
}

$now = Get-OpenerState
Write-Host "cmd assoc .jpg: $(cmd /c assoc .jpg 2>&1)"

if ($Mode -eq 'snapshot') {
  New-Item -ItemType Directory -Force -Path (Split-Path $Snapshot) | Out-Null
  $now | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 $Snapshot
  Get-Content $Snapshot
  exit 0
}

$before = Get-Content $Snapshot -Raw | ConvertFrom-Json
$failures = @()

foreach ($t in $types) {
  foreach ($field in 'hkcu', 'hkcr', 'userChoice') {
    $was = [string]$before.$t.$field
    $is = [string]$now[$t][$field]
    if ($was -ne $is) { $failures += ".$t ${field}: was '$was', now '$is' (the default opener changed)" }
  }

  $verbKey = "HKCU\Software\Classes\SystemFileAssociations\.$t\shell\$verb"
  $out = & reg.exe query $verbKey /s 2>&1
  $found = ($LASTEXITCODE -eq 0)
  Write-Host "reg query $verbKey -> exit $LASTEXITCODE"
  $out | ForEach-Object { Write-Host "  $_" }

  if ($Mode -eq 'present') {
    if (-not $found) { $failures += ".${t}: $verbKey is missing"; continue }
    $label = Get-DefaultValue "$sfa\.$t\shell\$verb"
    if ($label -ne 'Check with Jura Trace') { $failures += ".${t}: label is '$label'" }
    $cmd = Get-DefaultValue "$sfa\.$t\shell\$verb\command"
    $want = "`"$Exe`" --check `"%1`""
    if ($cmd -ne $want) { $failures += ".${t}: command is '$cmd', expected '$want'" }
    # The shell key must not name a default verb: that would change what
    # a double-click does.
    $shellDefault = Get-DefaultValue "$sfa\.$t\shell"
    if ($shellDefault -ne '<no value>') { $failures += ".${t}: shell key has a default value '$shellDefault'" }
  }
  else {
    if ($found) { $failures += ".${t}: $verbKey is still there after uninstall" }
    foreach ($field in 'sfaKey', 'sfaShell') {
      if ([bool]$before.$t.$field -ne [bool]$now[$t][$field]) {
        $failures += ".${t}: $field was $($before.$t.$field) before install and is $($now[$t][$field]) after uninstall"
      }
    }
  }
}

if ($failures.Count -gt 0) {
  $failures | ForEach-Object { Write-Host "::error::$_" }
  exit 1
}
Write-Host "OK: right-click entry $Mode for $($types.Count) image types; default openers unchanged."
exit 0
