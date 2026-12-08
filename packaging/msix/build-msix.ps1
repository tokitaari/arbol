<#
Builds the Microsoft Store MSIX package (unsigned; the Store signs it).

  pwsh packaging/msix/build-msix.ps1 -Version 0.1.0 -BinDir bin -OutDir dist `
       -IdentityName 12345Publisher.Arbol -Publisher "CN=..." `
       -PublisherDisplayName "Nils" [-NoElevation]

The identity values come from Partner Center (Product identity page).
#>
param(
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $BinDir,
  [Parameter(Mandatory)] [string] $OutDir,
  [Parameter(Mandatory)] [string] $IdentityName,
  [Parameter(Mandatory)] [string] $Publisher,
  [Parameter(Mandatory)] [string] $PublisherDisplayName,
  [switch] $NoElevation
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot

# MSIX versions have four numeric parts and the last must be 0 for the Store.
$core = ($Version -split '[-+]')[0]
$parts = @($core.Split('.')) + @('0', '0', '0')
$msixVersion = ($parts[0..2] -join '.') + '.0'

$stage = Join-Path ([IO.Path]::GetTempPath()) ("arbol-msix-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item (Join-Path $BinDir 'arbol-gui.exe'), (Join-Path $BinDir 'arbol.exe') $stage
Copy-Item (Join-Path $here 'Assets') (Join-Path $stage 'Assets') -Recurse
Copy-Item (Join-Path $here '..\..\LICENSE') $stage

function Escape([string] $s) { [Security.SecurityElement]::Escape($s) }
$manifest = Get-Content (Join-Path $here 'AppxManifest.xml') -Raw
$manifest = $manifest.Replace('@IDENTITY_NAME@', (Escape $IdentityName))
$manifest = $manifest.Replace('@PUBLISHER@', (Escape $Publisher))
$manifest = $manifest.Replace('@PUBLISHER_DISPLAY_NAME@', (Escape $PublisherDisplayName))
$manifest = $manifest.Replace('@VERSION@', $msixVersion)
if ($NoElevation) {
  $manifest = $manifest -replace '\s*<rescap:Capability Name="allowElevation" />', ''
}
Set-Content -Path (Join-Path $stage 'AppxManifest.xml') -Value $manifest -Encoding UTF8

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
  Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw 'makeappx.exe not found (install the Windows SDK)' }

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$out = Join-Path $OutDir "arbol-v$Version-windows-x64.msix"
& $makeappx.FullName pack /d $stage /p $out /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with $LASTEXITCODE" }
Remove-Item $stage -Recurse -Force
Write-Host "Built $out (MSIX version $msixVersion)"
