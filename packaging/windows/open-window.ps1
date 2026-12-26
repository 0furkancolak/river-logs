# Opens the window of a program for some seconds and saves a picture of the screen.
# Fails when the program ends early or has no window.
param(
    [Parameter(Mandatory)] [string] $Program,
    [Parameter(Mandatory)] [string] $Picture,
    [string[]] $Arguments = @('--gui'),
    [int] $Seconds = 15
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

# The screen of a GitHub machine starts smaller than the window.
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
    Set-DisplayResolution -Width 1920 -Height 1080 -Force
}

$process = Start-Process -FilePath $Program -ArgumentList $Arguments -PassThru
Start-Sleep -Seconds $Seconds
$process.Refresh()
if ($process.HasExited) { throw "the program ended with status $($process.ExitCode)" }

$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$image = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
$graphics = [System.Drawing.Graphics]::FromImage($image)
$graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
$image.Save((Join-Path $PWD $Picture))
Write-Output "window: '$($process.MainWindowTitle)', memory: $([int]($process.WorkingSet64 / 1MB)) MiB"

$hasWindow = $process.MainWindowHandle -ne 0
Stop-Process -Id $process.Id
if (-not $hasWindow) { throw 'the program has no window' }
