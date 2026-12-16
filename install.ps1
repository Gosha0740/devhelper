& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $release = 'https://github.com/Gosha0740/devhelper/releases/latest/download'
    $folder = Join-Path $env:LOCALAPPDATA 'devhelper'
    $download = Join-Path ([IO.Path]::GetTempPath()) "devhelper-$([guid]::NewGuid())"
    New-Item -ItemType Directory -Force $folder, $download | Out-Null

    try {
        $exe = Join-Path $download 'devhelper.exe'
        $sums = Join-Path $download 'SHA256SUMS'
        Write-Host 'Downloading devhelper...'
        Invoke-WebRequest "$release/devhelper.exe" -OutFile $exe -UseBasicParsing
        Invoke-WebRequest "$release/SHA256SUMS" -OutFile $sums -UseBasicParsing

        $expected = (Select-String -Path $sums -Pattern '^([0-9a-fA-F]{64})\s+devhelper\.exe\s*$').Matches.Groups[1].Value
        if ((Get-FileHash $exe -Algorithm SHA256).Hash -ne $expected) {
            throw 'Checksum mismatch, nothing was installed'
        }

        $installed = Join-Path $folder 'devhelper.exe'
        Copy-Item $exe $installed -Force
        & $installed --install
        if ($LASTEXITCODE -ne 0) { throw 'Could not add the commands' }

        if (($env:Path -split ';') -notcontains $folder) { $env:Path += ";$folder" }
        Write-Host 'Done. Type dh to start.'
    }
    finally {
        Remove-Item $download -Recurse -Force
    }
}
