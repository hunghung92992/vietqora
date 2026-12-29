<#
.SYNOPSIS
  Đồng bộ toàn bộ bản sao lưu VIETQORA (CSDL mã hóa + auth + kho tệp MinIO) từ VPS trực tiếp về máy tính cá nhân Windows qua SFTP/rclone.
  Dùng `rclone copy` (chỉ tải thêm, KHÔNG bao giờ xóa bản cũ trên máy cá nhân) — 0đ, không cần Cloudflare R2 hay thẻ ngân hàng.

.EXAMPLE
  # Chạy kéo backup ngay từ remote SFTP `vpsbackup` về E:\HUNG\VIETQORA_BACKUPS
  powershell -ExecutionPolicy Bypass -File E:\HUNG\Newapp\vietqora\deploy\scripts\sync_backups_to_pc.ps1

.EXAMPLE
  # Đăng ký chạy tự động khi mở máy và lặp lại mỗi 4 giờ bằng Windows Task Scheduler
  powershell -ExecutionPolicy Bypass -File E:\HUNG\Newapp\vietqora\deploy\scripts\sync_backups_to_pc.ps1 -InstallTask
#>

param(
  [string]$TargetDir = "E:\HUNG\VIETQORA_BACKUPS",
  [string]$RcloneRemote = "vpsbackup",
  [string]$RemoteBackupPath = "/var/backups/vietqora-vps",
  [int]$IntervalHours = 4,
  [switch]$InstallTask
)

$ErrorActionPreference = "Stop"

if ($InstallTask) {
  $scriptPath = $MyInvocation.MyCommand.Path
  $taskName = "VIETQORA_Sync_Backups_To_PC"
  $cmd = "powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$scriptPath`" -TargetDir `"$TargetDir`" -RcloneRemote `"$RcloneRemote`" -RemoteBackupPath `"$RemoteBackupPath`""
  & schtasks.exe /Create /F /SC HOURLY /MO $IntervalHours /TN $taskName /TR $cmd | Out-Null
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  Write-Host "Da cai dat lich tu dong '$taskName': lap lai moi $IntervalHours gio -> $TargetDir"
  exit 0
}

$rcloneCmd = Get-Command rclone -ErrorAction SilentlyContinue
$rcloneExe = if ($rcloneCmd) {
  $rcloneCmd.Source
} else {
  Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Rclone*" -Recurse -Filter "rclone.exe" -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
}
if (-not $rcloneExe) {
  Write-Error "Chua cai rclone tren Windows. Chay lenh sau trong PowerShell roi thu lai: winget install Rclone.Rclone"
  exit 1
}

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$logFile = Join-Path $TargetDir "sync.log"
$stamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
"[$stamp] START SFTP sync from ${RcloneRemote}:${RemoteBackupPath} -> ${TargetDir}" | Out-File -FilePath $logFile -Append -Encoding utf8

Write-Host "Dang keo toan bo ban sao luu ma hoa (db + minio) tu VPS ve ${TargetDir}..."
& $rcloneExe copy "${RcloneRemote}:${RemoteBackupPath}" "$TargetDir" --transfers 4 --checkers 8 --log-file "$logFile" --log-level INFO
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$endStamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
"[$endStamp] OK sync completed" | Out-File -FilePath $logFile -Append -Encoding utf8
Write-Host "HOAN TAT: Da dong bo an toan ve $TargetDir (xem log: $logFile)"
