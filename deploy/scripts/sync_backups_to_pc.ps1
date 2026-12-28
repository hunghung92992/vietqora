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
  $action = New-ScheduledTaskAction -Execute "powershell.exe" -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$scriptPath`" -TargetDir `"$TargetDir`" -RcloneRemote `"$RcloneRemote`" -RemoteBackupPath `"$RemoteBackupPath`""
  $triggerLogon = New-ScheduledTaskTrigger -AtLogOn
  $triggerRepeat = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(2) -RepetitionInterval (New-TimeSpan -Hours $IntervalHours) -RepetitionDuration (New-TimeSpan -Days 3650)
  $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
  Register-ScheduledTask -TaskName $taskName -Action $action -Trigger @($triggerLogon, $triggerRepeat) -Settings $settings -Description "Tu dong keo ban sao luu ma hoa (CSDL + auth + MinIO) cua VIETQORA tu VPS ve may tinh ca nhan qua SFTP." -Force | Out-Null
  Write-Host "Da cai dat lich tu dong '$taskName': chay khi dang nhap va lap lai moi $IntervalHours gio -> $TargetDir"
  exit 0
}

$rcloneCmd = Get-Command rclone -ErrorAction SilentlyContinue
if (-not $rcloneCmd) {
  Write-Error "Chua cai rclone tren Windows. Chay lenh sau trong PowerShell roi thu lai: winget install Rclone.Rclone"
  exit 1
}

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$logFile = Join-Path $TargetDir "sync.log"
$stamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
"[$stamp] START SFTP sync from ${RcloneRemote}:${RemoteBackupPath} -> ${TargetDir}" | Out-File -FilePath $logFile -Append -Encoding utf8

Write-Host "Dang keo toan bo ban sao luu ma hoa (db + minio) tu VPS ve ${TargetDir}..."
& rclone copy "${RcloneRemote}:${RemoteBackupPath}" "$TargetDir" --transfers 4 --checkers 8 --log-file "$logFile" --log-level INFO
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$endStamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
"[$endStamp] OK sync completed" | Out-File -FilePath $logFile -Append -Encoding utf8
Write-Host "HOAN TAT: Da dong bo an toan ve $TargetDir (xem log: $logFile)"
