# GOS sponsorlarını günceller. Haftalık kullanım:
#   1. sponsorlar\liste.txt dosyasını düzenle, yeni görselleri sponsorlar\kaynak\ klasörüne koy
#   2. .\sponsor.ps1
# Betik görselleri küçültür, listeyi senin anahtarınla imzalar (imzala.rs), SPONSORS.md ile README'lerdeki
# sponsor tablolarını yeniler, sonra sorar ve onay verirsen commit edip GitHub'a gönderir.
# Uygulamalar yeni listeyi en geç birkaç saat içinde (parşömen açılınca) görür; yeni sürüm gerekmez.
#
#   .\sponsor.ps1 -Gonderme    imzalar ama commit etmez ve göndermez (önce bakmak için)

param([switch]$Gonderme)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
Add-Type -AssemblyName System.Drawing

$d = Join-Path $PSScriptRoot "sponsorlar"
$kaynak = Join-Path $d "kaynak"
$readme = Join-Path $d "readme"
New-Item -ItemType Directory -Force $readme | Out-Null

# Halka renkleri: koyu, açık, orta, parlak
$renk = @{
  altin = @("#8b6508", "#ffe28a", "#b8860b", "#fff6cf")
  gumus = @("#5f666d", "#eef1f4", "#8e959c", "#ffffff")
  bronz = @("#6b3a14", "#f0b27a", "#a0602a", "#ffd9b3")
}

function Get-Kare([string]$yol, [int]$boyut) {
  $kaynakResim = [System.Drawing.Image]::FromFile($yol)
  try {
    $k = [Math]::Min($kaynakResim.Width, $kaynakResim.Height)
    $kesit = New-Object System.Drawing.Rectangle ([int](($kaynakResim.Width - $k) / 2)), ([int](($kaynakResim.Height - $k) / 2)), $k, $k
    $b = New-Object System.Drawing.Bitmap $boyut, $boyut, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.DrawImage($kaynakResim, (New-Object System.Drawing.Rectangle 0, 0, $boyut, $boyut), $kesit, [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose()
    return $b
  } finally { $kaynakResim.Dispose() }
}

# README için: yuvarlak kesilmiş görsel + kademe renginde metal halka
function Save-Halkali($kare, [string]$kademe, [string]$hedef) {
  $n = 256
  $b = New-Object System.Drawing.Bitmap $n, $n, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $ic = 22
  $yol = New-Object System.Drawing.Drawing2D.GraphicsPath
  $yol.AddEllipse($ic, $ic, $n - 2 * $ic, $n - 2 * $ic)
  $g.SetClip($yol)
  $g.DrawImage($kare, $ic, $ic, $n - 2 * $ic, $n - 2 * $ic)
  $g.ResetClip()
  $r = $renk[$kademe] | ForEach-Object { [System.Drawing.ColorTranslator]::FromHtml($_) }
  $alan = New-Object System.Drawing.Rectangle 0, 0, $n, $n
  $firca = New-Object System.Drawing.Drawing2D.LinearGradientBrush $alan, $r[0], $r[1], 45.0
  $harman = New-Object System.Drawing.Drawing2D.ColorBlend
  $harman.Colors = @($r[0], $r[1], $r[2], $r[3], $r[2], $r[1], $r[0])
  $harman.Positions = @(0.0, 0.18, 0.36, 0.5, 0.64, 0.82, 1.0)
  $firca.InterpolationColors = $harman
  $kalem = New-Object System.Drawing.Pen $firca, 18
  $g.DrawEllipse($kalem, 12, 12, $n - 24, $n - 24)
  $koyu = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(150, $r[0].R / 2, $r[0].G / 2, $r[0].B / 2)), 2
  $g.DrawEllipse($koyu, 3, 3, $n - 6, $n - 6)
  $g.DrawEllipse($koyu, 21, 21, $n - 42, $n - 42)
  $g.Dispose()
  $b.Save($hedef, [System.Drawing.Imaging.ImageFormat]::Png)
  $b.Dispose()
}

# ── 1. Listeyi oku ───────────────────────────────────────────────────────────
$satirlar = Get-Content (Join-Path $d "liste.txt") -Encoding UTF8 | ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $_.StartsWith("#") }
$kademeler = @()
foreach ($s in $satirlar) {
  $p = $s.Split("|") | ForEach-Object { $_.Trim() }
  if ($p.Count -ne 4) { throw "liste.txt: '$s' satırı 'kademe | ad | bağlantı | görsel' biçiminde olmalı" }
  $kademe, $ad, $baglanti, $gorsel = $p
  if ($renk.Keys -notcontains $kademe) { throw "liste.txt: '$kademe' kademesi yok (altin, gumus ya da bronz)" }
  if ($kademeler -contains $kademe) { throw "liste.txt: '$kademe' kademesi iki kez yazılmış" }
  if (-not $baglanti.StartsWith("https://")) { throw "liste.txt: '$ad' için bağlantı https:// ile başlamalı" }
  $src = Join-Path $kaynak $gorsel
  if (-not (Test-Path $src)) { throw "Görsel bulunamadı: sponsorlar\kaynak\$gorsel" }
  $kademeler += $kademe

  # ── 2. Görseli hazırla: 256×256 PNG, adı içeriğinin özetiyle ─────────────
  $kare = Get-Kare $src 256
  $gecici = Join-Path $d "gecici.png"
  $kare.Save($gecici, [System.Drawing.Imaging.ImageFormat]::Png)
  $ozet = (Get-FileHash $gecici -Algorithm SHA256).Hash.ToLower().Substring(0, 10)
  $isim = "$kademe-$ozet.png"
  Get-ChildItem $d -Filter "$kademe-*.png" | Where-Object Name -ne $isim | Remove-Item
  Get-ChildItem $readme -Filter "$kademe-*.png" | Where-Object Name -ne $isim | Remove-Item
  Move-Item $gecici (Join-Path $d $isim) -Force
  Save-Halkali $kare $kademe (Join-Path $readme $isim)
  $kare.Dispose()
  Write-Host ("  {0,-6} {1}  ->  {2}" -f $kademe, $ad, $baglanti)
}
# Listeden çıkan kademelerin görselleri
foreach ($k in $renk.Keys) {
  if ($kademeler -notcontains $k) {
    Get-ChildItem $d -Filter "$k-*.png" | Remove-Item
    Get-ChildItem $readme -Filter "$k-*.png" | Remove-Item
  }
}

# ── 3. İmzala, SPONSORS.md ve README'leri yenile ──────────────────────────
$eskiTercih = $ErrorActionPreference
$ErrorActionPreference = "Continue"   # cargo ilerlemeyi stderr'e yazar
cargo run --release --quiet -p mokoko-gui --example imzala -- sponsor
$kod = $LASTEXITCODE
$ErrorActionPreference = $eskiTercih
if ($kod -ne 0) { throw "İmzalama başarısız oldu (yukarıdaki hataya bak). Hiçbir şey gönderilmedi." }

# ── 4. Gönder ─────────────────────────────────────────────────────────────
git add -- sponsorlar SPONSORS.md README.md README.tr.md README.de.md README.ru.md README.zh.md
Write-Host ""
git --no-pager diff --cached --stat
if ($Gonderme) { Write-Host "`nİmzalandı; -Gonderme verildiği için commit edilmedi ve gönderilmedi."; exit 0 }
$cevap = Read-Host "`nBu değişiklikler commit edilip GitHub'a gönderilsin mi? (E/H)"
if ($cevap -notmatch '^[EeYy]') { Write-Host "Gönderilmedi. Değişiklikler hazır bekliyor (git status)."; exit 0 }
git commit -m "Update sponsors ($(Get-Date -Format yyyy-MM-dd))" -- sponsorlar SPONSORS.md README.md README.tr.md README.de.md README.ru.md README.zh.md
if ($LASTEXITCODE -ne 0) { throw "Commit edilemedi." }
git push
if ($LASTEXITCODE -ne 0) { throw "GitHub'a gönderilemedi." }
Write-Host "`nTamam. Uygulamalar yeni sponsorları parşömen açılınca görecek (en geç ~6 saat)."
