# Assemble the self-contained Athena release bundle:
#   Athena.exe
#   dlls/       game/server/client DLLs
#   runtime/    Syndicate backend, matchmaker, node_modules, bundled Node + MongoDB, seed Server data
param(
  [string]$DistDir = "dist",
  [string]$DllsDir = "",
  [string]$ExePath = "",
  [string]$MongoDir = "",
  [string]$NodeExe = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
function Resolve-PathArg([string]$value, [string]$fallback) {
  if (-not $value) { $value = $fallback }
  if ([IO.Path]::IsPathRooted($value)) { return [IO.Path]::GetFullPath($value) }
  return [IO.Path]::GetFullPath((Join-Path (Get-Location).Path $value))
}

$dist = Resolve-PathArg $DistDir "dist"
if (-not $DllsDir) { $DllsDir = Join-Path $dist "dlls" }
$dlls = Resolve-PathArg $DllsDir ""
if (-not $ExePath) { $ExePath = Join-Path $repoRoot "src\launcher\target\release\athena.exe" }
$exe = Resolve-PathArg $ExePath ""
if (-not $MongoDir) { $MongoDir = Join-Path $dist "mongodb" }
$mongo = Resolve-PathArg $MongoDir ""
if (-not $NodeExe) {
  $nodeCmd = Get-Command node.exe -ErrorAction SilentlyContinue
  if (-not $nodeCmd) { throw "node.exe not found; pass -NodeExe" }
  $NodeExe = $nodeCmd.Source
}
$node = Resolve-PathArg $NodeExe ""

$backend = Join-Path $repoRoot "src\syndicate\SyndicateClassic\backend"
$stage = Join-Path $dist "bundle"
if (Test-Path $stage) { Remove-Item -Path $stage -Recurse -Force }
$runtime = Join-Path $stage "runtime"
$dllStage = Join-Path $stage "dlls"
New-Item -ItemType Directory -Force -Path $runtime, $dllStage | Out-Null

Write-Host "Staging backend source..."
Copy-Item (Join-Path $backend "package.json") (Join-Path $runtime "package.json")
Copy-Item (Join-Path $backend "package-lock.json") (Join-Path $runtime "package-lock.json")
Copy-Item (Join-Path $backend "src") (Join-Path $runtime "src") -Recurse
Copy-Item (Join-Path $backend "Matchmaker") (Join-Path $runtime "Matchmaker") -Recurse
Copy-Item (Join-Path $backend "Server") (Join-Path $runtime "Server") -Recurse
Get-ChildItem -Path $runtime -Recurse -File -Include "*.icicle-backup", "*.athena-backup", "*.log" | Remove-Item -Force
# Never ship local player data or secrets even if someone ran the backend from the repo.
foreach ($userDir in "Database", "UserData", "locker", "telemetry") {
  $p = Join-Path $runtime "Server\$userDir"
  if (Test-Path $p) { Remove-Item -Path $p -Recurse -Force }
}
foreach ($secret in "tokens.json", "jwt.secret") {
  $p = Join-Path $runtime $secret
  if (Test-Path $p) { Remove-Item -Path $p -Force }
}
New-Item -ItemType Directory -Force -Path (Join-Path $runtime "Server\UserData"), (Join-Path $runtime "Server\locker") | Out-Null

Write-Host "Installing runtime dependencies..."
$npmCmd = Get-Command npm.cmd -ErrorAction SilentlyContinue
if (-not $npmCmd) {
  $candidate = Join-Path (Split-Path $node) "npm.cmd"
  if (-not (Test-Path $candidate)) { throw "npm.cmd not found; install Node/npm or pass a node.exe next to npm.cmd" }
  $npmExe = $candidate
} else {
  $npmExe = $npmCmd.Source
}
Push-Location $runtime
try {
  & $npmExe ci --omit=dev --no-audit --no-fund
  if ($LASTEXITCODE) { throw "npm ci failed ($LASTEXITCODE)" }
} finally {
  Pop-Location
}

Write-Host "Bundling Node and MongoDB..."
$nodeDest = Join-Path $runtime "Dependencies\Node"
New-Item -ItemType Directory -Force -Path $nodeDest | Out-Null
Copy-Item $node (Join-Path $nodeDest "node.exe") -Force

$mongod = Get-ChildItem -Path $mongo -Recurse -Filter "mongod.exe" -File | Select-Object -First 1
if (-not $mongod) { throw "mongod.exe not found under $mongo" }
$mongoDest = Join-Path $runtime "Dependencies\MongoDB"
New-Item -ItemType Directory -Force -Path $mongoDest | Out-Null
$mongoFiles = @("mongod.exe", "msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll", "LICENSE-Community.txt", "THIRD-PARTY-NOTICES", "MPL-2")
foreach ($name in $mongoFiles) {
  $source = Join-Path $mongod.DirectoryName $name
  if (-not (Test-Path $source)) {
    $found = Get-ChildItem -Path $mongo -Recurse -File -Filter $name | Select-Object -First 1
    if ($found) { $source = $found.FullName }
  }
  if (Test-Path $source) { Copy-Item $source (Join-Path $mongoDest $name) -Force }
}
if (-not (Test-Path (Join-Path $mongoDest "mongod.exe"))) { throw "mongod.exe was not staged" }

Write-Host "Bundling launcher and DLLs..."
if (-not (Test-Path $exe)) { throw "launcher exe not found at $exe" }
Copy-Item $exe (Join-Path $stage "Athena.exe") -Force

$requiredDlls = @(
  "Erbium.dll",
  "cobalt.dll",
  "SyndicateClient.dll",
  "SyndicatePadAssist.dll",
  "SyndicateConsoleRecovery.dll",
  "SyndicateMenu.dll",
  "Syndicate1040.dll",
  "SyndicateStudio.dll"
)
foreach ($name in $requiredDlls) {
  $srcDll = Get-ChildItem -Path $dlls -File | Where-Object { $_.Name -ieq $name } | Select-Object -First 1
  if (-not $srcDll) { throw "missing $name in $dlls" }
  Copy-Item $srcDll.FullName (Join-Path $dllStage $name) -Force
}

$requiredFiles = @(
  "Athena.exe",
  "dlls\Erbium.dll",
  "dlls\cobalt.dll",
  "dlls\SyndicateClient.dll",
  "dlls\SyndicatePadAssist.dll",
  "runtime\src\index.js",
  "runtime\Matchmaker\index.js",
  "runtime\node_modules\express\package.json",
  "runtime\Server\ltm-slots.json",
  "runtime\Dependencies\Node\node.exe",
  "runtime\Dependencies\MongoDB\mongod.exe"
)
foreach ($rel in $requiredFiles) {
  $full = Join-Path $stage $rel
  if (-not (Test-Path $full)) { throw "bundle is missing $rel" }
}

$licenseDir = Join-Path $stage "licenses"
New-Item -ItemType Directory -Force -Path $licenseDir | Out-Null
$licenseFiles = @{
  "Syndicate-LICENSE" = "src\syndicate\LICENSE"
  "SyndicateClassic-LICENSE" = "src\syndicate\SyndicateClassic\LICENSE"
  "Cobalt-LICENSE" = "src\cobalt\LICENSE"
  "Erbium-LICENSE" = "src\erbium\LICENSE"
}
foreach ($entry in $licenseFiles.GetEnumerator()) {
  $source = Join-Path $repoRoot $entry.Value
  if (Test-Path $source) { Copy-Item $source (Join-Path $licenseDir $entry.Key) -Force }
}
$readmeText = @"
Athena bundle

1. Extract this folder anywhere and run Athena.exe.
2. In Library choose your own Fortnite Chapter 1/2 build folder.
3. Updates are offered in the launcher (Settings > Launcher > Updates). Install replaces Athena.exe,
   the game DLLs and the runtime while keeping your players, settings, ltm-slots.json and exported
   cosmetics/challenge data.

`r`nThird-party licenses are in the licenses folder and under runtime/Dependencies.
"@
Set-Content -Path (Join-Path $stage "README.txt") -Value $readmeText -Encoding ASCII

Write-Host "Writing Athena.zip..."
$zip = Join-Path $dist "Athena.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [System.IO.Compression.CompressionLevel]::Fastest, $false)

Copy-Item (Join-Path $stage "Athena.exe") (Join-Path $dist "Athena.exe") -Force
function Write-Sha256([string]$path, [string]$name) {
  $hash = (Get-FileHash -Path $path -Algorithm SHA256).Hash.ToLowerInvariant()
  Set-Content -Path (Join-Path $dist "$name.sha256") -Value "$hash  $name" -Encoding ASCII
  Write-Host ("{0}  {1}" -f $hash, $name)
}
Write-Sha256 (Join-Path $dist "Athena.exe") "Athena.exe"
Write-Sha256 $zip "Athena.zip"

$sizeMb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "Bundle ready: $zip ($sizeMb MB)"
