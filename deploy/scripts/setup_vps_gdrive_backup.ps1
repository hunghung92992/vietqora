<#
.SYNOPSIS
  Thiết lập tự động sao lưu Google Drive (rclone remote `gdrive:`) lên VPS VIETQORA chỉ trong 1 bước.
  Chạy hoàn toàn cục bộ trên máy Windows của bạn — Client Secret & OAuth Token không bao giờ đi qua chat hay lưu vào Git.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File E:\HUNG\Newapp\vietqora\deploy\scripts\setup_vps_gdrive_backup.ps1
#>

param(
  [string]$VpsHost = "140.245.52.38",
  [int]$VpsPort = 23765,
  [string]$VpsUser = "root"
)

$ErrorActionPreference = "Stop"

$rcloneCmd = Get-Command rclone -ErrorAction SilentlyContinue
$rcloneExe = if ($rcloneCmd) {
  $rcloneCmd.Source
} else {
  Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Rclone*" -Recurse -Filter "rclone.exe" -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
}
if (-not $rcloneExe) {
  Write-Error "Chua tim thay rclone.exe. Chay: winget install Rclone.Rclone"
  exit 1
}

Write-Host "=== Thiet lap Google Drive (rclone gdrive:) cho VPS VIETQORA ===" -ForegroundColor Cyan
$clientId = (Read-Host "1. Dan OAuth Client ID (tu Google Cloud -> Clients -> rclone-vietqora)").Trim()
$secSecret = Read-Host "2. Dan OAuth Client Secret (an ky tu khi nhap)" -AsSecureString
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secSecret)
try {
  $clientSecret = [Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr).Trim()
} finally {
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
}

if ([string]::IsNullOrWhiteSpace($clientId) -or [string]::IsNullOrWhiteSpace($clientSecret)) {
  Write-Error "Client ID va Client Secret khong duoc de trong."
  exit 1
}

Write-Host ""
Write-Host "3. Dang mo trinh duyet Google de cap quyen drive.file..." -ForegroundColor Yellow
Write-Host "   (Neu Google canh bao chua xac minh, bam: Nang cao / Advanced -> Di toi vietqora-backup -> Cho phep)" -ForegroundColor Gray

$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
$authOut = & $rcloneExe authorize "drive" $clientId $clientSecret --drive-scope "drive.file"
$authExit = $LASTEXITCODE
$ErrorActionPreference = $prevEap

if ($authExit -ne 0) {
  $authOut | ForEach-Object { Write-Host $_ }
  Write-Error "rclone authorize that bai (exit $authExit)."
  exit 1
}

$tokenLine = ($authOut | ForEach-Object { "$_".Trim() } | Where-Object { $_ -match '^\{.*"access_token".*\}$' } | Select-Object -Last 1)
if (-not $tokenLine) {
  $joined = ($authOut -join "`n")
  if ($joined -match '(\{"access_token"[^\r\n]+\})') {
    $tokenLine = $Matches[1]
  }
}
if (-not $tokenLine) {
  $authOut | ForEach-Object { Write-Host $_ }
  Write-Error "Khong trich xuat duoc JSON token tu ket qua rclone authorize."
  exit 1
}

Write-Host "4. Da nhan OAuth token thanh cong! Dang cau hinh remote [gdrive] tren VPS..." -ForegroundColor Cyan

$rcloneIni = @"
[gdrive]
type = drive
client_id = $clientId
client_secret = $clientSecret
scope = drive.file
token = $tokenLine
team_drive =
"@

$b64Conf = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($rcloneIni + "`n"))
$remoteScript = @"
set -euo pipefail
mkdir -p /root/.config/rclone
chmod 700 /root/.config/rclone
if [ -f /root/.config/rclone/rclone.conf ]; then
  awk '/^\[gdrive\]/{skip=1;next} /^\[/{skip=0} !skip' /root/.config/rclone/rclone.conf > /root/.config/rclone/rclone.conf.tmp
  mv /root/.config/rclone/rclone.conf.tmp /root/.config/rclone/rclone.conf
fi
echo '$b64Conf' | base64 -d >> /root/.config/rclone/rclone.conf
chmod 600 /root/.config/rclone/rclone.conf
echo "GDRIVE_REMOTE_SAVED"
/opt/vietqora/deploy/scripts/backup_vps_local.sh
echo "--- Files tren Google Drive (gdrive:VIETQORA_BACKUPS) ---"
rclone ls gdrive:VIETQORA_BACKUPS
"@

$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
$remoteScript | & ssh -o BatchMode=yes -p $VpsPort "${VpsUser}@${VpsHost}" "tr -d '\r' | bash -s"
$sshExit = $LASTEXITCODE
$ErrorActionPreference = $prevEap
if ($sshExit -ne 0) {
  Write-Error "Cau hinh hoac chay backup len Google Drive that bai (exit $sshExit)."
  exit 1
}

Write-Host ""
Write-Host "HOAN TAT 100%: VPS da tu dong sao luu ma hoa AES-256 len Google Drive moi 4 gio!" -ForegroundColor Green
