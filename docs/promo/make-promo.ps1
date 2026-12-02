
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = "$env:USERPROFILE\Documents\eqctl"
$out = "$root\docs\promo"
New-Item -ItemType Directory -Force -Path $out | Out-Null

$reg = New-Object System.Drawing.Text.PrivateFontCollection
$reg.AddFontFile("$root\assets\fonts\Inter-Regular.ttf")
$semiC = New-Object System.Drawing.Text.PrivateFontCollection
$semiC.AddFontFile("$root\assets\fonts\Inter-SemiBold.ttf")
$dispC = New-Object System.Drawing.Text.PrivateFontCollection
$dispC.AddFontFile("$root\assets\fonts\InterDisplay-Bold.ttf")

$F_REG = $reg.Families[0]
$F_SEMI = $semiC.Families[0]
$F_DISP = $dispC.Families[0]

$W = 1920; $H = 1080
$BG = [Drawing.Color]::FromArgb(255, 9, 11, 16)
$CYAN = [Drawing.Color]::FromArgb(255, 34, 211, 238)
$WHITE = [Drawing.Color]::FromArgb(255, 240, 245, 250)
$MUTED = [Drawing.Color]::FromArgb(255, 132, 147, 166)
$DIM = [Drawing.Color]::FromArgb(255, 88, 102, 120)

function New-Canvas {
  $bmp = New-Object Drawing.Bitmap $W, $H
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $g.TextRenderingHint = 'AntiAliasGridFit'
  $g.Clear($BG)
  # glow
  $glow = New-Object Drawing.Drawing2D.GraphicsPath
  $glow.AddEllipse(200, -300, 1500, 1100)
  $pgb = New-Object Drawing.Drawing2D.PathGradientBrush $glow
  $pgb.CenterColor = [Drawing.Color]::FromArgb(30, 34, 211, 238)
  $pgb.SurroundColors = @([Drawing.Color]::FromArgb(0, 34, 211, 238))
  $g.FillPath($pgb, $glow)
  $pgb.Dispose(); $glow.Dispose()
  return @($bmp, $g)
}

function Add-RoundRect($g, $x, $y, $w, $h, $r, $fill) {
  $p = New-Object Drawing.Drawing2D.GraphicsPath
  $d = $r * 2
  $p.AddArc([single]$x, [single]$y, [single]$d, [single]$d, [single]180, [single]90)
  $p.AddArc([single]($x + $w - $d), [single]$y, [single]$d, [single]$d, [single]270, [single]90)
  $p.AddArc([single]($x + $w - $d), [single]($y + $h - $d), [single]$d, [single]$d, [single]0, [single]90)
  $p.AddArc([single]$x, [single]($y + $h - $d), [single]$d, [single]$d, [single]90, [single]90)
  $p.CloseFigure()
  $b = New-Object Drawing.SolidBrush $fill
  $g.FillPath($b, $p)
  $b.Dispose(); $p.Dispose()
  return $p
}

function Draw-Text($g, $s, $font, $x, $y, $color, $w = 0) {
  $br = New-Object Drawing.SolidBrush $color
  if ($w -gt 0) {
    $fmt = New-Object Drawing.StringFormat
    $fmt.Trimming = 'Word'
    $rect = New-Object Drawing.RectangleF $x, $y, $w, ($H - $y)
    $g.DrawString($s, $font, $br, $rect, $fmt)
    $fmt.Dispose()
  } else {
    $sz = $g.MeasureString($s, $font)
    $g.DrawString($s, $font, $br, $x, $y)
  }
  $br.Dispose()
}

function New-Font($fam, $size, $style = [Drawing.FontStyle]::Regular) {
  return New-Object Drawing.Font $fam, $size, $style, ([Drawing.GraphicsUnit]::Pixel)
}

# ---------- scene 1: title ----------
$c = New-Canvas; $bmp = $c[0]; $g = $c[1]
$fBig = New-Font $F_DISP 132
$fSub = New-Font $F_REG 40
$fChip = New-Font $F_SEMI 26
$t = 'Mic Shield'
$sz = $g.MeasureString($t, $fBig)
$tx = ($W - $sz.Width) / 2
# shield mark
$sx = [single]($W/2 - 190); $sy = 236
$shield = New-Object Drawing.Drawing2D.GraphicsPath
$shield.AddLine($sx, $sy, ($sx + 64), $sy)
$shield.AddLine(($sx + 64), $sy, ($sx + 64), ($sy + 40))
$shield.AddBezier(($sx + 64), ($sy + 40), ($sx + 64), ($sy + 62), ($sx + 46), ($sy + 78), ($sx + 32), ($sy + 86))
$shield.AddBezier(($sx + 32), ($sy + 86), ($sx + 18), ($sy + 78), $sx, ($sy + 62), $sx, ($sy + 40))
$shield.CloseFigure()
$b = New-Object Drawing.SolidBrush $CYAN
$g.FillPath($b, $shield); $b.Dispose(); $shield.Dispose()

Draw-Text $g $t $fBig $tx 360 $WHITE
$sub = 'Your mic, cleaned up.'
$sz2 = $g.MeasureString($sub, $fSub)
Draw-Text $g $sub $fSub (($W - $sz2.Width)/2) 540 $MUTED

$chips = @('Best / Light / Off', 'Real noise measurement', 'Open source')
$cw = 360; $gap = 28
$total = $cw * 3 + $gap * 2
$cx = ($W - $total) / 2
foreach ($ch in $chips) {
  Add-RoundRect $g $cx 680 $cw 64 32 ([Drawing.Color]::FromArgb(255, 20, 26, 34)) | Out-Null
  $szc = $g.MeasureString($ch, $fChip)
  Draw-Text $g $ch $fChip ($cx + ($cw - $szc.Width)/2) 696 $WHITE
  $cx += $cw + $gap
}
$bmp.Save("$out\s1.png", [Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()

# ---------- scenes 2-4: feature screens ----------
$scenes = @(
  @('01', 'One switch.', 'Protection runs inside Windows audio, so every app gets the clean mic.', 'protection.png'),
  @('02', 'See the difference.', 'A 12-second check measures how much quieter your microphone gets.', 'noise-check.png'),
  @('03', 'Know what is missing.', 'Setup checks the engine, both filters and write permission - live.', 'setup.png')
)

$shotW = 960
$shotH = [int]($shotW * 620 / 1060)

foreach ($s in $scenes) {
  $c = New-Canvas; $bmp = $c[0]; $g = $c[1]
  $fKick = New-Font $F_SEMI 26
  $fHead = New-Font $F_DISP 76
  $fBody = New-Font $F_REG 30

  Draw-Text $g $s[0] $fKick 130 300 $CYAN
  $headFontH = 88
  Draw-Text $g $s[1] $fHead 130 330 $WHITE -w 620
  Draw-Text $g $s[2] $fBody 130 580 $MUTED -w 600

  # screenshot with shadow
  $img = [Drawing.Image]::FromFile("$root\docs\screenshots\$($s[3])")
  $px = $W - $shotW - 140; $py = 250
  for ($i = 6; $i -ge 1; $i--) {
    Add-RoundRect $g ($px - $i*2) ($py + $i*3) $shotW $shotH 18 ([Drawing.Color]::FromArgb(12, 0, 0, 0)) | Out-Null
  }
  $clip = New-Object Drawing.Drawing2D.GraphicsPath
  $d = 36
  $clip.AddArc($px, $py, $d, $d, 180, 90)
  $clip.AddArc($px + $shotW - $d, $py, $d, $d, 270, 90)
  $clip.AddArc($px + $shotW - $d, $py + $shotH - $d, $d, $d, 0, 90)
  $clip.AddArc($px, $py + $shotH - $d, $d, $d, 90, 90)
  $clip.CloseFigure()
  $g.SetClip($clip)
  $g.DrawImage($img, $px, $py, $shotW, $shotH)
  $g.ResetClip()
  $pen = New-Object Drawing.Pen ([Drawing.Color]::FromArgb(255, 48, 52, 58), 1)
  $g.DrawPath($pen, $clip)
  $pen.Dispose(); $clip.Dispose(); $img.Dispose()

  $bmp.Save("$out\s2_$($s[0]).png", [Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
}

# ---------- scene 5: CTA ----------
$c = New-Canvas; $bmp = $c[0]; $g = $c[1]
$fBig = New-Font $F_DISP 96
$fSub = New-Font $F_REG 38
$fUrl = New-Font $F_SEMI 44
Draw-Text $g 'Free and open source.' $fBig 0 380 $WHITE
# centre manually
$g.Dispose(); $bmp.Dispose()
$bmp2 = New-Object Drawing.Bitmap $W, $H
$g2 = [Drawing.Graphics]::FromImage($bmp2)
$g2.SmoothingMode = 'AntiAlias'
$g2.TextRenderingHint = 'AntiAliasGridFit'
$g2.Clear($BG)
$glow = New-Object Drawing.Drawing2D.GraphicsPath
$glow.AddEllipse(300, 200, 1300, 700)
$pgb = New-Object Drawing.Drawing2D.PathGradientBrush $glow
$pgb.CenterColor = [Drawing.Color]::FromArgb(28, 34, 211, 238)
$pgb.SurroundColors = @([Drawing.Color]::FromArgb(0, 34, 211, 238))
$g2.FillPath($pgb, $glow)

$t1 = 'Free and open source.'
$w1 = $g2.MeasureString($t1, $fBig).Width
Draw-Text $g2 $t1 $fBig (($W - $w1)/2) 400 $WHITE
$t2 = 'GPL-3.0  -  Rust + egui  -  no Electron'
$w2 = $g2.MeasureString($t2, $fSub).Width
Draw-Text $g2 $t2 $fSub (($W - $w2)/2) 540 $MUTED
$t3 = 'github.com/1khvled/micshield'
$w3 = $g2.MeasureString($t3, $fUrl).Width
Draw-Text $g2 $t3 $fUrl (($W - $w3)/2) 660 $CYAN
$bmp2.Save("$out\s5.png", [Drawing.Imaging.ImageFormat]::Png)
$g2.Dispose(); $bmp2.Dispose()

Write-Output "scenes written:"
Get-ChildItem $out -Filter *.png | Select-Object Name, @{n='KB';e={[math]::Round($_.Length/1KB)}} | Format-Table -AutoSize | Out-String


