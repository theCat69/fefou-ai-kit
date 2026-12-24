# Tests install.ps1 against a local server, with a real fak.exe as the release.
#
#   tests/install/install.test.ps1 <path to fak.exe>
#
# Run in CI only: it changes the user's PATH (and puts it back). Needs Python for the server.
param([Parameter(Mandatory)][string]$Fak)
$ErrorActionPreference = 'Stop'

function Assert($condition, $message) {
    if (-not $condition) { throw "FAILED: $message" }
    Write-Host "ok - $message"
}
function UserPath {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    try { [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames') } finally { $key.Close() }
}
function SetUserPath($value) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try { $key.SetValue('Path', $value, 'ExpandString') } finally { $key.Close() }
}
# As users run it: the text of the script, through iex.
function Install { Get-Content -Raw "$PSScriptRoot/../../install.ps1" | Invoke-Expression }

$root = Join-Path ([IO.Path]::GetTempPath()) "fak-test-$([guid]::NewGuid())"
$release = Join-Path $root 'release'
New-Item -ItemType Directory $release | Out-Null
$asset = Join-Path $release 'fak-x86_64-pc-windows-msvc.exe'
Copy-Item $Fak $asset
$sum = (Get-FileHash -Algorithm SHA256 $asset).Hash.ToLower()

$port = 8765
$server = Start-Process python -PassThru -NoNewWindow -RedirectStandardError "$root/server.log" `
    -ArgumentList '-m', 'http.server', $port, '--bind', '127.0.0.1', '--directory', "`"$release`""
$savedPath = UserPath
try {
    $env:FAK_DOWNLOAD_URL = "http://127.0.0.1:$port"
    $env:FAK_INSTALL_DIR = Join-Path $root 'bin dir'
    $exe = Join-Path $env:FAK_INSTALL_DIR 'fak.exe'
    foreach ($i in 1..50) {
        try { Invoke-WebRequest -UseBasicParsing $env:FAK_DOWNLOAD_URL | Out-Null; break }
        catch { Start-Sleep -Milliseconds 200 }
    }

    Set-Content "$asset.sha256" "$('0' * 64)  fak.exe"
    $message = ''
    try { Install } catch { $message = "$_" }
    Assert ($message -like '*checksum mismatch*') 'a wrong checksum is refused'
    Assert (-not (Test-Path $exe)) 'and nothing is installed'

    Set-Content "$asset.sha256" "$sum  fak.exe"
    SetUserPath '%USERPROFILE%\fak-test-entry'
    Install
    Assert ((& $exe --version) -like 'fak *') 'the installed fak runs'
    Assert ((UserPath) -eq "%USERPROFILE%\fak-test-entry;$env:FAK_INSTALL_DIR") `
        'its folder is added to PATH, other entries are kept as written'
    Assert ((Get-Command fak).Source -eq $exe) 'fak is found in the current session'

    Install
    Assert (((UserPath) -split ';').Count -eq 2) 'installing again adds nothing to PATH'

    SetUserPath 'C:\only'
    $savedDir = $env:FAK_INSTALL_DIR
    $env:FAK_INSTALL_DIR = '.\relative'
    Push-Location $root
    try { Install } finally { Pop-Location }
    Assert (Test-Path (Join-Path $root 'relative\fak.exe')) 'a relative folder is from the current one'
    Assert ((UserPath) -eq "C:\only;$(Join-Path $root 'relative')") 'and goes to PATH in full'
    $env:FAK_INSTALL_DIR = $savedDir

    SetUserPath 'C:\only'
    $env:FAK_NO_MODIFY_PATH = '1'
    Install
    Assert ((UserPath) -eq 'C:\only') 'FAK_NO_MODIFY_PATH leaves PATH alone'
} finally {
    SetUserPath $savedPath
    Stop-Process -Id $server.Id
    Wait-Process -Id $server.Id -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
