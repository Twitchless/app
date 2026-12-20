param(
  [Parameter(Mandatory = $true)][string]$Archive,
  [Parameter(Mandatory = $true)][string]$VersionFile
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
$headers = @{ 'User-Agent' = 'twitchless-setup'; 'Accept' = 'application/vnd.github+json' }
$api = 'https://api.github.com/repos/zhongfly/mpv-winbuild/releases/latest'

$release = $null
for ($i = 1; $i -le 3; $i++) {
  try { $release = Invoke-RestMethod -Uri $api -Headers $headers -TimeoutSec 60; break }
  catch {
    if ($i -eq 3) { throw "the release list could not be read: $($_.Exception.Message)" }
    Start-Sleep -Seconds 3
  }
}
if (-not $release -or -not $release.tag_name) { throw 'the release list is empty' }

$asset = $release.assets | Where-Object { $_.name -match '^mpv-dev-x86_64-20\d{6}-git-[0-9a-f]+\.7z$' } | Select-Object -First 1
if (-not $asset) { throw "release $($release.tag_name) has no 64-bit video engine build" }

for ($i = 1; $i -le 3; $i++) {
  try {
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $Archive -UseBasicParsing -TimeoutSec 600
    break
  } catch {
    if ($i -eq 3) { throw "the download failed: $($_.Exception.Message)" }
    Start-Sleep -Seconds 3
  }
}

$digest = [string]$asset.digest
if ($digest -like 'sha256:*') {
  $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $Archive).Hash.ToLowerInvariant()
  if (('sha256:' + $actual) -ne $digest.ToLowerInvariant()) {
    throw 'the downloaded file does not match the published checksum'
  }
} else {
  Write-Output 'warning: the release published no checksum'
}

[IO.File]::WriteAllText($VersionFile, [string]$release.tag_name)
Write-Output ("video engine {0} ({1:N0} bytes)" -f $release.tag_name, (Get-Item -LiteralPath $Archive).Length)
