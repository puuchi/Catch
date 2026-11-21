param([switch]$SeedOnly)
$ErrorActionPreference='Stop'
$catchRoot=Split-Path $PSScriptRoot -Parent
$catchFixture=Join-Path $catchRoot 'crates\catch-app\tests\fixtures\v3-profile\profile'
if (!(Test-Path -LiteralPath $catchFixture)) { throw 'Acceptance fixture not found.' }
$catchDestination=Join-Path $catchRoot ('artifacts\acceptance\'+[guid]::NewGuid().ToString('N')+'\profile')
New-Item -ItemType Directory -Path $catchDestination -ErrorAction Stop | Out-Null
Get-ChildItem -LiteralPath $catchFixture -File | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination $catchDestination -ErrorAction Stop
}
Write-Output "Isolated acceptance data: $catchDestination"
if (!$SeedOnly) {
    $catchBinary=Join-Path $catchRoot 'artifacts\tauri-next-target\release\catch-next.exe'
    if (!(Test-Path -LiteralPath $catchBinary)) { throw 'Run tools/desktop.ps1 -Action build first.' }
    $catchPreviousDirectory=$env:CATCH_DATA_DIR
    try {
        $env:CATCH_DATA_DIR=$catchDestination
        $catchProcess=Start-Process -FilePath $catchBinary -WindowStyle Hidden -PassThru
        Write-Output "Catch PID: $($catchProcess.Id)"
    } finally { $env:CATCH_DATA_DIR=$catchPreviousDirectory }
}
