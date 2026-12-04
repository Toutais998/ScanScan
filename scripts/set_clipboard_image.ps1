param(
    [Parameter(Mandatory = $true)][string]$Path
)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$resolved = (Resolve-Path $Path).Path
$img = [System.Drawing.Image]::FromFile($resolved)
[System.Windows.Forms.Clipboard]::SetImage($img)
Write-Output "clipboard image set: $resolved"
