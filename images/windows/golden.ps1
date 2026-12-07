# localix-twin's golden Windows image: the settings every twin starts with, the macOS and Linux
# images' counterpart (docs/CONTRACT.md T61). Runs through the twin's agent (elevated, in the
# signed-in user's session) with the network open, the lab's wallpaper put in beside it as
# C:\Windows\Web\Wallpaper\localix\localix.jpg. Dark; the wallpaper set by policy, as an
# unactivated Windows allows; Windows Update paused to 2035 and never restarting while a user is
# signed in; consumer content and suggestions off; Edge's first run off. It can run again: every
# step sets a value.
$ErrorActionPreference = 'Stop'
function Say($what) { Write-Output "golden: $what" }
function Set-Value($key, $name, $value, $type = 'DWord') {
  if (-not (Test-Path $key)) { New-Item -Path $key -Force | Out-Null }
  New-ItemProperty -Path $key -Name $name -Value $value -PropertyType $type -Force | Out-Null
}

Say 'dark'
$personalize = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
Set-Value $personalize AppsUseLightTheme 0
Set-Value $personalize SystemUsesLightTheme 0

Say 'the wallpaper, by policy'
$policy = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\System'
Set-Value $policy Wallpaper 'C:\Windows\Web\Wallpaper\localix\localix.jpg' 'String'
Set-Value $policy WallpaperStyle '10' 'String'

Say 'Windows Update paused to 2035, no restart while signed in'
$ux = 'HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings'
$now = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
$until = '2035-01-01T00:00:00Z'
foreach ($kind in 'Feature', 'Quality') {
  Set-Value $ux "Pause${kind}UpdatesStartTime" $now 'String'
  Set-Value $ux "Pause${kind}UpdatesEndTime" $until 'String'
}
Set-Value $ux PauseUpdatesStartTime $now 'String'
Set-Value $ux PauseUpdatesExpiryTime $until 'String'
Set-Value 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU' NoAutoRebootWithLoggedOnUsers 1

Say 'no consumer content, no suggestions'
$cloud = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\CloudContent'
foreach ($name in 'DisableWindowsConsumerFeatures', 'DisableConsumerAccountStateContent', 'DisableSoftLanding') {
  Set-Value $cloud $name 1
}
$cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
foreach ($name in 'SystemPaneSuggestionsEnabled', 'SilentInstalledAppsEnabled', 'SoftLandingEnabled',
  'SubscribedContent-338388Enabled', 'SubscribedContent-338389Enabled', 'SubscribedContent-353694Enabled',
  'SubscribedContent-353696Enabled') {
  Set-Value $cdm $name 0
}

Say "Edge's first run off"
Set-Value 'HKLM:\SOFTWARE\Policies\Microsoft\Edge' HideFirstRunExperience 1
