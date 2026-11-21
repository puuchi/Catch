param([switch]$SeedOnly, [string]$ExecutablePath='', [ValidateSet('','note','tasks','view')][string]$CompanionMode='', [string]$ProfilePath='')
$ErrorActionPreference='Stop'
$catchRoot=Split-Path $PSScriptRoot -Parent
if (!$SeedOnly -and (Get-Process -Name 'catch-next','Catch','Catch-acceptance' -ErrorAction SilentlyContinue)) {
    throw 'Exit existing Catch instances before isolated acceptance; single-instance forwarding would use their data.'
}
$catchFixture=Join-Path $catchRoot 'crates\catch-app\tests\fixtures\v3-profile\profile'
if (!(Test-Path -LiteralPath $catchFixture)) { throw 'Acceptance fixture not found.' }
$catchAcceptanceRoot=[IO.Path]::GetFullPath((Join-Path $catchRoot 'artifacts\acceptance'))
if($ProfilePath){
    $catchDestination=(Resolve-Path -LiteralPath $ProfilePath -ErrorAction Stop).ProviderPath
    $catchAcceptancePrefix=$catchAcceptanceRoot+[IO.Path]::DirectorySeparatorChar
    $catchRelative=if($catchDestination.StartsWith($catchAcceptancePrefix,[StringComparison]::OrdinalIgnoreCase)){$catchDestination.Substring($catchAcceptancePrefix.Length)}else{''}
    if($catchRelative -notmatch '^[0-9a-fA-F]{32}[\\/]profile$' -or !(Test-Path -LiteralPath $catchDestination -PathType Container)){
        throw 'ProfilePath must be an existing artifacts/acceptance/<GUID>/profile created by this script.'
    }
}else{
    $catchDestination=Join-Path $catchAcceptanceRoot ([guid]::NewGuid().ToString('N')+'\profile')
    New-Item -ItemType Directory -Path $catchDestination -ErrorAction Stop | Out-Null
    Get-ChildItem -LiteralPath $catchFixture -File | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $catchDestination -ErrorAction Stop
    }
}
Write-Output "Isolated acceptance data: $catchDestination"
if (!$SeedOnly) {
    $catchBinary=if($ExecutablePath){[IO.Path]::GetFullPath($ExecutablePath)}else{Join-Path $catchRoot 'artifacts\tauri-next-target\release\catch-next.exe'}
    if (!(Test-Path -LiteralPath $catchBinary)) { throw 'Run tools/desktop.ps1 -Action build first.' }
    $catchPreviousDirectory=$env:CATCH_DATA_DIR
    $catchPreviousMode=$env:CATCH_ACCEPTANCE_COMPANION_MODE
    try {
        $env:CATCH_DATA_DIR=$catchDestination
        $env:CATCH_ACCEPTANCE_COMPANION_MODE=$CompanionMode
        $catchProcess=Start-Process -FilePath $catchBinary -WindowStyle Hidden -PassThru
        Write-Output "Catch PID: $($catchProcess.Id)"
    } finally {
        $env:CATCH_DATA_DIR=$catchPreviousDirectory
        $env:CATCH_ACCEPTANCE_COMPANION_MODE=$catchPreviousMode
    }
}
