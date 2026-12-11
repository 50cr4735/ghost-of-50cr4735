# Ghost of 50cr4735'i derler ve gönderilmeye hazır klasörü oluşturur: dagitim\Ghost50cr4735\
#   Ghost50cr4735.exe     grafik arayüz (tek başına da çalışır)
#   mokoko-cli.exe        komut satırı sürümü
#   lisanslar\            üçüncü taraf lisansları (DeepFilterNet)
# cargo ilerlemeyi stderr'e yazar; Windows PowerShell 5.1 bunu "Stop" altında hata sayar, o yüzden
# yalnızca dosya işlemleri için durdurucu hata kullanılır.
$PSDefaultParameterValues["*:ErrorAction"] = "Stop"
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "derleme başarısız" }
cargo build --release -p mokoko-gui
if ($LASTEXITCODE -ne 0) { throw "arayüz derlemesi başarısız" }

$out = Join-Path $PSScriptRoot "dagitim\Ghost50cr4735"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item target\release\Ghost50cr4735.exe, target\release\mokoko-cli.exe $out
Copy-Item -Recurse lisanslar $out

$mb = [math]::Round((Get-ChildItem -Recurse $out | Measure-Object Length -Sum).Sum / 1MB)
"Hazır: $out ($mb MB). Klasörü olduğu gibi (zip'leyip) gönder."
