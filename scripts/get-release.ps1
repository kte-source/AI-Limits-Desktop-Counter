# Downloads the newest Windows release of the widget from GitHub into bin\ of this folder.
# Used by Setup.cmd and Update-Stable.cmd (main): no Node.js, Rust or C++ tools needed.
# Checks the download against the release's .sha256 file, closes a running widget from this
# folder, puts the new executable in place and starts it again if it was running.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\get-release.ps1 [-Start]
#
# Exit code 0: installed or already current. 1: failed (reason on screen and in update.log).
param([switch]$Start)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'kte-source/AI-Limits-Desktop-Counter'
$ExeName = 'ai-limits-desktop-counter.exe'
$Root = Split-Path -Parent $PSScriptRoot
$Bin = Join-Path $Root 'bin'
$Exe = Join-Path $Bin $ExeName
$Marker = Join-Path $Bin 'release.txt'
$Log = Join-Path $Root 'update.log'

function Say([string]$Text) {
  Write-Host $Text
  Add-Content -LiteralPath $Log -Value $Text -Encoding UTF8
}

function Widget-Processes {
  $paths = @($Exe, (Join-Path $Root "target\release\$ExeName"))
  Get-Process -Name ($ExeName -replace '\.exe$', '') -ErrorAction SilentlyContinue |
    Where-Object { $paths -contains $_.Path }
}

try {
  Say "Asking GitHub for the newest release..."
  $headers = @{ 'User-Agent' = 'ai-limits-desktop-counter-setup'; 'Accept' = 'application/vnd.github+json' }
  try {
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $headers -TimeoutSec 30
  } catch {
    if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
      throw 'No release is published on GitHub yet.'
    }
    throw "GitHub could not be reached. Check the internet connection. ($($_.Exception.Message))"
  }
  $tag = [string]$release.tag_name
  $exeAsset = $release.assets | Where-Object { $_.name -eq $ExeName } | Select-Object -First 1
  $shaAsset = $release.assets | Where-Object { $_.name -eq "$ExeName.sha256" } | Select-Object -First 1
  if (-not $exeAsset -or -not $shaAsset) { throw "Release $tag has no $ExeName or no .sha256 file." }

  $installed = if (Test-Path -LiteralPath $Marker) { (Get-Content -LiteralPath $Marker -Raw).Trim() } else { '' }
  if ($installed -eq $tag -and (Test-Path -LiteralPath $Exe)) {
    Say "Already at $tag. Nothing to do."
    if ($Start -and -not (Widget-Processes)) { Start-Process -FilePath $Exe; Say 'Started the widget.' }
    exit 0
  }

  New-Item -ItemType Directory -Force -Path $Bin | Out-Null
  $download = "$Exe.download"
  Say "Downloading $tag ($([math]::Round($exeAsset.size / 1MB, 1)) MB)..."
  $shaText = (Invoke-WebRequest -Uri $shaAsset.browser_download_url -Headers @{ 'User-Agent' = $headers['User-Agent'] } -UseBasicParsing -TimeoutSec 60).Content
  if ($shaText -is [byte[]]) { $shaText = [Text.Encoding]::ASCII.GetString($shaText) }
  $expected = ([string]$shaText).Trim().Split(' ')[0].ToLowerInvariant()
  Invoke-WebRequest -Uri $exeAsset.browser_download_url -Headers @{ 'User-Agent' = $headers['User-Agent'] } -UseBasicParsing -TimeoutSec 600 -OutFile $download
  $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $download).Hash.ToLowerInvariant()
  if ($actual -ne $expected) {
    Remove-Item -LiteralPath $download -Force -ErrorAction SilentlyContinue
    throw "The download is damaged (SHA-256 $actual, expected $expected). Try again."
  }

  $running = @(Widget-Processes)
  if ($running.Count -gt 0) {
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 800
    Say 'Closed the running widget.'
  }
  Move-Item -LiteralPath $download -Destination $Exe -Force
  Set-Content -LiteralPath $Marker -Value $tag -Encoding ASCII
  $from = if ($installed) { $installed } else { 'nothing' }
  Say "$from -> $tag"
  if ($running.Count -gt 0 -or $Start) {
    Start-Process -FilePath $Exe
    Say 'Started the widget.'
  }
  exit 0
} catch {
  Say ''
  Say "Download failed: $($_.Exception.Message)"
  Add-Content -LiteralPath $Log -Value ($_ | Out-String) -Encoding UTF8
  exit 1
}
