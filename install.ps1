$ErrorActionPreference = 'Stop'
$game = Join-Path ([Environment]::GetFolderPath('Desktop')) 'ShadowPowers.exe'
$download = "$game.download"

Write-Host 'Downloading Shadow Powers to your desktop...'
Write-Host 'What the game stores and sends: https://github.com/pankajyadav-blitz/shadow-powers/blob/main/PRIVACY.md'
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
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Shadow Powers.lnk'))
    $shortcut.TargetPath = $game
    $shortcut.Save()
} catch {
    Write-Host 'The Start menu entry could not be made. The game on your desktop works all the same.' -ForegroundColor Yellow
}

try {
    Start-Process $game
    Write-Host 'Done. Next time, open ShadowPowers on your desktop or in the Start menu.' -ForegroundColor Green
} catch {
    Write-Host "Windows did not start the game: $($_.Exception.Message)" -ForegroundColor Yellow
    Write-Host 'Help: https://github.com/pankajyadav-blitz/shadow-powers#windows-blocks-the-game'
}
