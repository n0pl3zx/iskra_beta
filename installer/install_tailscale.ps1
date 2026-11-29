# Тихая установка официального Tailscale. Вызывается установщиком Искры.
# Если интернета нет или установка не удалась — приложение всё равно остаётся рабочим.
$ErrorActionPreference = 'Stop'
$url = 'https://pkgs.tailscale.com/stable/tailscale-setup-latest-amd64.msi'
$msi = Join-Path $env:TEMP 'iskra-tailscale-setup.msi'

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest -Uri $url -OutFile $msi -UseBasicParsing -TimeoutSec 600

    $args = '/i "{0}" /quiet /norestart' -f $msi
    $proc = Start-Process -FilePath 'msiexec.exe' -ArgumentList $args -Wait -PassThru
    if ($proc.ExitCode -ne 0 -and $proc.ExitCode -ne 3010) {
        Write-Warning ('Tailscale: код завершения установки ' + $proc.ExitCode)
    }
} catch {
    Write-Warning ('Не удалось установить Tailscale: ' + $_.Exception.Message)
    Write-Warning 'Продолжайте без него: Искра работает в локальной сети.'
} finally {
    Remove-Item $msi -Force -ErrorAction SilentlyContinue
}
