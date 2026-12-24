$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:USERPROFILE '.local\lib\surco-beta'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$temp = Join-Path $dir ('.soloist-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    $zip = Join-Path $temp 'soloist.zip'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip' -OutFile $zip -TimeoutSec 180
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $temp 'files')
    $exe = Get-ChildItem -LiteralPath (Join-Path $temp 'files') -Filter soloist.exe -Recurse | Select-Object -First 1
    if (-not $exe) { throw 'El archivo oficial no contiene Soloist.' }
    & $exe.FullName --version
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo ejecutar Soloist.' }
    Copy-Item -LiteralPath $exe.FullName -Destination (Join-Path $dir 'soloist.exe') -Force
    Get-ChildItem -LiteralPath $exe.Directory.FullName -Filter '*.dll' | Copy-Item -Destination $dir -Force
    Get-ChildItem -LiteralPath (Join-Path $temp 'files') -Filter '*LICENSE*' -Recurse | Copy-Item -Destination $dir -Force
} finally { Remove-Item -LiteralPath $temp -Recurse -Force }
