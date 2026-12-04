Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.SendKeys]::SendWait('%+o')
Write-Output "sent Alt+Shift+O"
