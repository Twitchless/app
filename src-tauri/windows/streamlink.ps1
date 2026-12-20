param(
  [Parameter(Mandatory = $true)][string]$Archive,
  [Parameter(Mandatory = $true)][string]$VersionFile,
  [Parameter(Mandatory = $true)][string]$ExtractDir,
  [Parameter(Mandatory = $true)][string]$InstalledDir
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
$headers = @{ 'User-Agent' = 'twitchless-setup'; 'Accept' = 'application/vnd.github+json' }
$api = 'https://api.github.com/repos/streamlink/windows-builds/releases/latest'
$fallbackTag = '8.6.3-1'
$fallbackUrl = 'https://github.com/streamlink/windows-builds/releases/download/8.6.3-1/streamlink-8.6.3-1-py315-x86_64.zip'
$fallbackSha = 'sha256:3b1f1470d4b135080a8107ca2917379ca3ff5acadbcdc215568b79eea1450497'

$release = $null
for ($i = 1; $i -le 3; $i++) {
  try { $release = Invoke-RestMethod -Uri $api -Headers $headers -TimeoutSec 60; break }
  catch {
    if ($i -eq 3) { break }
    Start-Sleep -Seconds 3
  }
}

$tag = $fallbackTag
$url = $fallbackUrl
$digest = $fallbackSha
if ($release -and $release.tag_name) {
  $asset = $release.assets | Where-Object { $_.name -match '^streamlink-.+-x86_64\.zip$' } | Select-Object -First 1
  if ($asset) {
    $tag = [string]$release.tag_name
    $url = [string]$asset.browser_download_url
    $digest = [string]$asset.digest
  } else {
    Write-Output "warning: release $($release.tag_name) has no streamlink x86_64 zip; using $fallbackTag"
  }
} else {
  Write-Output "warning: the streamlink release list could not be read; using $fallbackTag"
}

$current = ''
$installedVersionFile = Join-Path $InstalledDir '.tl-version'
if (Test-Path -LiteralPath $installedVersionFile) {
  $current = (Get-Content -LiteralPath $installedVersionFile -TotalCount 1).Trim()
}
if ($current -eq $tag -and (Test-Path -LiteralPath (Join-Path $InstalledDir 'bin\streamlink.exe'))) {
  [IO.File]::WriteAllText($VersionFile, $tag)
  Write-Output "streamlink $tag is already installed"
  exit 2
}

$downloaded = $false
for ($i = 1; $i -le 3; $i++) {
  try {
    Invoke-WebRequest -Uri $url -OutFile $Archive -UseBasicParsing -TimeoutSec 600
    $downloaded = $true
    break
  } catch {
    if ($i -eq 3) { throw "the download failed: $($_.Exception.Message)" }
    Start-Sleep -Seconds 3
  }
}
if (-not $downloaded) { throw 'the download failed' }

if ($digest -like 'sha256:*') {
  $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $Archive).Hash.ToLowerInvariant()
  if (('sha256:' + $actual) -ne $digest.ToLowerInvariant()) {
    throw 'the downloaded file does not match the published checksum'
  }
} else {
  Write-Output 'warning: the release published no checksum'
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) ('twitchless-sl-' + [guid]::NewGuid().ToString('N'))
try {
  Expand-Archive -LiteralPath $Archive -DestinationPath $tmp -Force
  $exe = Get-ChildItem -LiteralPath $tmp -Recurse -Filter 'streamlink.exe' |
    Where-Object { $_.Directory.Name -eq 'bin' } |
    Select-Object -First 1
  if (-not $exe) { throw 'the package does not contain bin\streamlink.exe' }
  $root = $exe.Directory.Parent.FullName
  if (Test-Path -LiteralPath $ExtractDir) {
    Remove-Item -LiteralPath $ExtractDir -Recurse -Force
  }
  New-Item -ItemType Directory -Path $ExtractDir -Force | Out-Null
  Copy-Item -LiteralPath $root -Destination (Join-Path $ExtractDir 'streamlink') -Recurse -Force
} finally {
  Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

[IO.File]::WriteAllText($VersionFile, $tag)
Write-Output ("streamlink {0} ({1:N0} bytes)" -f $tag, (Get-Item -LiteralPath $Archive).Length)
exit 0
