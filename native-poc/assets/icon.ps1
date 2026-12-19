# Rebuild the multi-resolution Windows icon from its vector paths.
Add-Type -AssemblyName PresentationCore,WindowsBase
$ErrorActionPreference='Stop'
$visual=[Windows.Media.DrawingVisual]::new()
$dc=$visual.RenderOpen()
function Draw-Shape($color, $path) {
    $dc.DrawGeometry(([Windows.Media.BrushConverter]::new()).ConvertFromString($color),$null,[Windows.Media.Geometry]::Parse($path))
}
Draw-Shape '#1355B8' 'M 5,26 Q 5,11 20,11 L 80,11 Q 95,11 95,26 L 95,81 Q 95,96 80,96 L 20,96 Q 5,96 5,81 Z'
Draw-Shape '#2681EA' 'M 5,32 L 5,26 Q 5,11 20,11 L 80,11 Q 95,11 95,26 L 95,32 Z'
Draw-Shape '#FFF9EC' 'M 10,32 H 90 V 80 Q 90,90 80,90 H 20 Q 10,90 10,80 Z'
foreach ($x in 25,65) {
    $dc.DrawRoundedRectangle([Windows.Media.Brushes]::MidnightBlue,$null,[Windows.Rect]::new($x,3,10,20),5,5)
}
Draw-Shape '#EF681D' 'M 46,83 C 20,83 13,64 21,49 C 29,34 49,36 52,49 C 54,60 42,66 36,58 C 42,59 44,52 39,51 C 30,49 28,66 44,67 Q 47,66 49,62 Q 55,64 57,74 L 56,83 Z'
Draw-Shape '#163C80' 'M 41,83 Q 39,68 55,59 C 50,53 54,42 58,37 L 66,45 Q 74,45 81,55 Q 80,62 68,63 L 66,68 Q 73,69 75,65 Q 78,74 67,75 L 70,79 Q 77,79 77,83 Z'
$dc.DrawEllipse([Windows.Media.Brushes]::White,$null,[Windows.Point]::new(68,54),2.7,2.7)
$dc.Close()
$sizes=16,20,24,32,40,48,64,128,256
$stream=[IO.MemoryStream]::new()
$writer=[IO.BinaryWriter]::new($stream)
$writer.Write([uint16]0)
$writer.Write([uint16]1)
$writer.Write([uint16]$sizes.Count)
$offset=6+16*$sizes.Count
$images=@()
foreach ($n in $sizes) {
    $visual.Transform=[Windows.Media.ScaleTransform]::new($n/100,$n/100)
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new($n,$n,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($visual)
    $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $png=[IO.MemoryStream]::new()
    $encoder.Save($png)
    $images+=,($png.ToArray())
    $writer.Write([byte]($n%256))
    $writer.Write([byte]($n%256))
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([int]$png.Length)
    $writer.Write([int]$offset)
    $offset+=$png.Length
}
foreach ($bytes in $images) {$writer.Write([byte[]]$bytes)}
[IO.File]::WriteAllBytes("$PSScriptRoot/calendar.ico",$stream.ToArray())
[IO.File]::WriteAllBytes("$PSScriptRoot/calendar.png",$images[-1])
