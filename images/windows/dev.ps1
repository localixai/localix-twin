# The developer's tools of localix-twin's Windows image (docs/CONTRACT.md T61): Git and Node.js
# (LTS), installed for the machine through winget with no question asked. Runs through the twin's
# agent, elevated, with the network open. A package already there is left as it is.
$ErrorActionPreference = 'Stop'
foreach ($id in 'Git.Git', 'OpenJS.NodeJS.LTS') {
  Write-Output "dev: $id"
  winget install --id $id --exact --silent --scope machine --accept-package-agreements `
    --accept-source-agreements --disable-interactivity
  # 0 installed; -1978335189 (no newer version) and -1978335135 (already installed) there.
  if ($LASTEXITCODE -notin 0, -1978335189, -1978335135) {
    throw "winget install $id exited $LASTEXITCODE"
  }
}
