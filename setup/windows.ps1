param(
    [switch]$Uninstall,
    [switch]$Help
)

$ErrorActionPreference = "Stop"
$Repo = "sadid56/HyperVault"
$DisplayName = "HyperVault"

function Show-Help {
    Write-Host "HyperVault Windows Installer Script"
    Write-Host "Usage:"
    Write-Host "  setup\windows.ps1 [-Uninstall] [-Help]"
    Write-Host ""
    Write-Host "Options:"
    Write-Host "  (default)    Install or update to the latest Windows release"
    Write-Host "  -Uninstall   Uninstall HyperVault"
    Write-Host "  -Help        Show this help message"
}

function Uninstall-HyperVault {
    Write-Host "Uninstalling $DisplayName from Windows..."
    $regPaths = @(
        "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
        "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
        "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*"
    )

    $entry = $null
    foreach ($path in $regPaths) {
        $match = Get-ItemProperty -Path $path -ErrorAction SilentlyContinue |
            Where-Object { $_.DisplayName -like "$DisplayName*" } |
            Select-Object -First 1
        if ($match) {
            $entry = $match
            break
        }
    }

    if (-not $entry) {
        Write-Host "$DisplayName does not appear to be installed."
        return
    }

    $cmd = if ($entry.QuietUninstallString) { $entry.QuietUninstallString } else { $entry.UninstallString }
    if (-not $cmd) {
        throw "Found $DisplayName entry in Registry, but no uninstall command is registered."
    }

    if ($cmd -match "msiexec\.exe") {
        $guidMatch = [regex]::Match($cmd, "\{[0-9A-Fa-f-]+\}")
        if ($guidMatch.Success) {
            Start-Process -FilePath "msiexec.exe" -ArgumentList "/x $($guidMatch.Value) /qn" -Wait
        } else {
            Start-Process -FilePath "cmd.exe" -ArgumentList "/c $cmd" -Wait
        }
    } else {
        $exePath = $cmd.Trim('"').Split('"')[0]
        if (Test-Path $exePath) {
            Start-Process -FilePath $exePath -ArgumentList "/S" -Wait
        } else {
            Start-Process -FilePath "cmd.exe" -ArgumentList "/c $cmd /S" -Wait
        }
    }

    Write-Host "$DisplayName uninstalled successfully!"
}

function Install-HyperVault {
    Write-Host "Checking latest releases of $DisplayName on GitHub..."
    $headers = @{ "Accept" = "application/vnd.github+json"; "User-Agent" = "HyperVault-Setup" }
    $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=10" -Headers $headers

    $selectedAsset = $null
    $selectedVersion = $null

    foreach ($rel in $releases) {
        if ($rel.draft -or $rel.prerelease) { continue }
        $exeAsset = $rel.assets | Where-Object { $_.name -match "\.exe$" } | Select-Object -First 1
        if ($exeAsset) {
            $selectedAsset = $exeAsset
            $selectedVersion = $rel.tag_name
            break
        }
        $msiAsset = $rel.assets | Where-Object { $_.name -match "\.msi$" } | Select-Object -First 1
        if ($msiAsset) {
            $selectedAsset = $msiAsset
            $selectedVersion = $rel.tag_name
            break
        }
    }

    if (-not $selectedAsset) {
        throw "Could not find a Windows (.exe or .msi) release asset on GitHub."
    }

    Write-Host "Installing $DisplayName $selectedVersion ($($selectedAsset.name))..."
    $tempPath = Join-Path $env:TEMP $selectedAsset.name
    Invoke-WebRequest -Uri $selectedAsset.browser_download_url -OutFile $tempPath -UseBasicParsing

    if (-not (Test-Path $tempPath) -or (Get-Item $tempPath).Length -eq 0) {
        throw "Failed to download installer package."
    }

    try {
        $running = Get-Process -Name "HyperVault" -ErrorAction SilentlyContinue
        if ($running) {
            Write-Host "Closing running HyperVault instance before updating..."
            $running | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep -Milliseconds 600
        }

        if ($selectedAsset.name -match "\.msi$") {
            $proc = Start-Process -FilePath "msiexec.exe" -ArgumentList "/i `"$tempPath`" /passive" -Wait -PassThru
        } else {
            $proc = Start-Process -FilePath $tempPath -ArgumentList "/S" -Wait -PassThru
        }
        if ($proc.ExitCode -ne 0) {
            throw "Installer exited with code $($proc.ExitCode)."
        }
    } finally {
        Remove-Item -Path $tempPath -Force -ErrorAction SilentlyContinue
    }

    Write-Host "$DisplayName $selectedVersion installed/updated successfully on Windows!"
}

if ($Help) {
    Show-Help
} elseif ($Uninstall) {
    Uninstall-HyperVault
} else {
    Install-HyperVault
}
