# Installs the latest fak release (Windows).
#
#   irm https://raw.githubusercontent.com/theCat69/fefou-ai-kit/main/install.ps1 | iex
#
# Installs to %LOCALAPPDATA%\Programs\fak, or to $env:FAK_INSTALL_DIR if set, and adds that
# folder to your user PATH unless $env:FAK_NO_MODIFY_PATH is set. Afterwards,
# `fak self-update` keeps it up to date.
#
# Works with Windows PowerShell 5.1 and PowerShell 7. Errors are thrown, never `exit`: under
# `iex` that would close the user's terminal.

# In a script block, so a partial download runs nothing and no setting leaks into the session.
& {
    $ErrorActionPreference = 'Stop'
    # The progress bar makes downloads very slow in Windows PowerShell 5.1.
    $ProgressPreference = 'SilentlyContinue'
    # 5.1 may not offer TLS 1.2 by default, and GitHub requires it.
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'theCat69/fefou-ai-kit'
    # The only Windows build. Windows 11 on ARM runs it too, through emulation.
    $asset = 'fak-x86_64-pc-windows-msvc.exe'
    # FAK_DOWNLOAD_URL is for this script's tests.
    $base = if ($env:FAK_DOWNLOAD_URL) { $env:FAK_DOWNLOAD_URL }
        else { "https://github.com/$repo/releases/latest/download" }
    $installDir = if ($env:FAK_INSTALL_DIR) { $env:FAK_INSTALL_DIR }
        else { Join-Path $env:LOCALAPPDATA 'Programs\fak' }
    # A full path, as it goes to PATH: `.\bin` or `~\bin` would mean nothing there.
    $installDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($installDir)

    $tmp = Join-Path ([IO.Path]::GetTempPath()) "fak-install-$([guid]::NewGuid())"
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Write-Host "Downloading $base/$asset"
        $download = Join-Path $tmp 'fak.exe'
        Invoke-WebRequest -UseBasicParsing "$base/$asset" -OutFile $download
        Invoke-WebRequest -UseBasicParsing "$base/$asset.sha256" -OutFile "$download.sha256"

        $expected = ((Get-Content -Raw "$download.sha256").Trim() -split '\s+')[0]
        $actual = (Get-FileHash -Algorithm SHA256 $download).Hash
        if ($expected -ne $actual) { # -ne ignores case
            throw "fak: checksum mismatch (expected $expected, got $actual); nothing installed"
        }

        New-Item -ItemType Directory -Force -Path $installDir | Out-Null
        $target = Join-Path $installDir 'fak.exe'
        try {
            Move-Item -Force $download $target
        } catch {
            throw "fak: cannot write $target (is fak running?): $_"
        }
        Write-Host "Installed fak to $target"
    } finally {
        Remove-Item -Recurse -Force $tmp
    }

    if ($env:FAK_NO_MODIFY_PATH) { return }

    # Through the registry: [Environment]::GetEnvironmentVariable expands entries such as
    # %USERPROFILE%\bin, and writing them back would freeze them.
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try {
        $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        $known = $path -split ';' |
            ForEach-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') }
        if ($known -notcontains $installDir.TrimEnd('\')) {
            $new = (@($path.TrimEnd(';'), $installDir) | Where-Object { $_ }) -join ';'
            $key.SetValue('Path', $new, 'ExpandString')
            # Setting any variable this way tells running programs to reload the environment;
            # writing to the registry does not.
            [Environment]::SetEnvironmentVariable('FAK_INSTALL_REFRESH', '1', 'User')
            [Environment]::SetEnvironmentVariable('FAK_INSTALL_REFRESH', $null, 'User')
            Write-Host "Added $installDir to your PATH (terminals already open need a restart)"
        }
    } finally {
        $key.Close()
    }
    # This session too, so `fak` works right away.
    if (($env:Path -split ';') -notcontains $installDir) { $env:Path += ";$installDir" }
}
