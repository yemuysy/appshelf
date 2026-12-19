$ErrorActionPreference = 'Stop'
$results = foreach ($item in ($env:PORTABLE_JSON | ConvertFrom-Json)) {
    $path = $item.path
    $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($path).ProductVersion
    $dir = Join-Path ([IO.Path]::GetDirectoryName($path)) 'Versions'
    $previous = $false
    if (!$item.readOnly -and (Test-Path -LiteralPath $dir -PathType Container)) {
        $previous = [bool](Get-ChildItem -LiteralPath $dir -File -Filter '*.exe' | Where-Object { $_.Name -match '^\d{21}-[0-9a-f]{64}\.exe$' } | Select-Object -First 1)
    }
    [pscustomobject]@{version=$version;rollback=$previous}
}
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
ConvertTo-Json -InputObject @($results) -Compress
