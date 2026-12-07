# What localix-twin's Windows image does without (docs/CONTRACT.md T61): search indexing, which
# reads the whole disk after every start and makes a clone's first minutes slow. Runs through the
# twin's agent, elevated. It can run again.
$ErrorActionPreference = 'Stop'
Write-Output 'lean: search indexing off'
Stop-Service -Name WSearch -Force -ErrorAction SilentlyContinue
Set-Service -Name WSearch -StartupType Disabled
