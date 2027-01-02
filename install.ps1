$ErrorActionPreference = 'Stop'
$game = Join-Path ([Environment]::GetFolderPath('Desktop')) 'RiseOfFighters.exe'
$download = "$game.download"

Write-Host 'Downloading Rise of Fighters to your desktop...'
Write-Host 'What the game stores and sends: https://github.com/pankajyadav-blitz/rise-of-fighters/blob/main/PRIVACY.md'
curl.exe -fL --retry 3 -o $download https://github.com/pankajyadav-blitz/rise-of-fighters/releases/latest/download/RiseOfFighters-windows.exe
if ($LASTEXITCODE -ne 0) {
    Remove-Item $download -ErrorAction SilentlyContinue
    Write-Host 'The download failed. Check your internet and run the command again.' -ForegroundColor Red
    return
}

try {
    Move-Item $download $game -Force
} catch {
    Write-Host 'Close Rise of Fighters first, then run the command again.' -ForegroundColor Red
    return
}

try {
    $programs = [Environment]::GetFolderPath('Programs')
    # The game had another name before version 5.
    Remove-Item (Join-Path ([Environment]::GetFolderPath('Desktop')) 'ShadowPowers.exe') -ErrorAction SilentlyContinue
    Remove-Item (Join-Path $programs 'Shadow Powers.lnk') -ErrorAction SilentlyContinue
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $programs 'Rise of Fighters.lnk'))
    $shortcut.TargetPath = $game
    $shortcut.Save()
} catch {
    Write-Host 'The Start menu entry could not be made. The game on your desktop works all the same.' -ForegroundColor Yellow
}

try {
    Start-Process $game
    Write-Host 'Done. Next time, open RiseOfFighters on your desktop or Rise of Fighters in the Start menu.' -ForegroundColor Green
} catch {
    Write-Host "Windows did not start the game: $($_.Exception.Message)" -ForegroundColor Yellow
    Write-Host 'Help: https://github.com/pankajyadav-blitz/rise-of-fighters#windows-blocks-the-game'
}
