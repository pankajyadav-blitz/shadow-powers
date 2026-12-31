$ErrorActionPreference = 'Stop'
$game = Join-Path ([Environment]::GetFolderPath('Desktop')) 'ShadowPowers.exe'
$download = "$game.download"

Write-Host 'Downloading Shadow Powers to your desktop...'
curl.exe -fL --retry 3 -o $download https://github.com/pankajyadav-blitz/shadow-powers/releases/latest/download/ShadowPowers-windows.exe
if ($LASTEXITCODE -ne 0) {
    Remove-Item $download -ErrorAction SilentlyContinue
    Write-Host 'The download failed. Check your internet and run the command again.' -ForegroundColor Red
    return
}

try {
    Move-Item $download $game -Force
} catch {
    Write-Host 'Close Shadow Powers first, then run the command again.' -ForegroundColor Red
    return
}

try {
    Start-Process $game
    Write-Host 'Done. Next time, open ShadowPowers on your desktop.' -ForegroundColor Green
} catch {
    Write-Host "Windows did not start the game: $($_.Exception.Message)" -ForegroundColor Yellow
    Write-Host 'Help: https://github.com/pankajyadav-blitz/shadow-powers#windows-blocks-the-game'
}
