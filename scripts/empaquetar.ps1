# Empaqueta Redes para Windows: binarios, demos (la cadena ya horneada), recetas de Blender con sus
# pilotos, skills, documentos y licencia en un zip portable.
#
#   powershell -File scripts/empaquetar.ps1              # compila en release y empaqueta
#   powershell -File scripts/empaquetar.ps1 -SinCompilar # usa lo que haya en target/release

param(
    [switch]$SinCompilar,
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Continue"
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

if (-not $SinCompilar) {
    Write-Host "Compilando en release..." -ForegroundColor Cyan
    & cargo build --release -p redes-app -p redes-cli
    if ($LASTEXITCODE -ne 0) {
        Write-Host "La compilacion fallo; no se empaqueta." -ForegroundColor Red
        exit 1
    }
}

$destino = Join-Path $raiz ("out/paquete/redes-" + $Version + "-windows-x64")
if (Test-Path $destino) { Remove-Item $destino -Recurse -Force }
New-Item -ItemType Directory -Force $destino | Out-Null
New-Item -ItemType Directory -Force (Join-Path $destino "demo") | Out-Null
New-Item -ItemType Directory -Force (Join-Path $destino "docs") | Out-Null

foreach ($b in @("target/release/redes-app.exe", "target/release/redes.exe")) {
    if (Test-Path $b) {
        Copy-Item $b $destino -Force
    } else {
        Write-Host ("Falta " + $b + " (compila en release)") -ForegroundColor Red
        exit 1
    }
}

# Each demo with its terrain file and pyramid cache (F21-06): a .redes without them does not open.
Get-ChildItem "demo/*" -Include "*.redes", "*.redes-terreno", "*.redes-teselas" -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $destino "demo") -Force
}
# The Copernicus crop travels with its licence notice (demo/topografia/LEEME.md).
Copy-Item "demo/topografia" (Join-Path $destino "demo") -Recurse -Force

# Recipes, their shared modules and the versioned pilots (D17, D23): `redes biblioteca hornear`
# finds them next to the executable.
$recetas = Join-Path $destino "tools/blender"
New-Item -ItemType Directory -Force $recetas | Out-Null
Get-ChildItem "tools/blender" -File | Where-Object { $_.Extension -in ".py", ".json" } |
    ForEach-Object { Copy-Item $_.FullName $recetas -Force }
Copy-Item "tools/blender/piloto" $recetas -Recurse -Force

# The official layer of the library (F25-12, D128, D141): one element per recipe, CC-BY-4.0, with
# its index. `redes` finds it as `biblioteca/` next to the executable, and `biblioteca hornear`
# takes its recipes from it (the same bytes as tools/blender, so the same keys).
$oficial = Join-Path $destino "biblioteca"
if (Test-Path $oficial) { Remove-Item $oficial -Recurse -Force }
Copy-Item "biblioteca-oficial" $oficial -Recurse -Force

# The skills with their references: an agent follows them with the packaged `redes`.
Copy-Item "skills" $destino -Recurse -Force

# The chain demo baked with every recipe, so it opens with the Blender pieces without Blender.
# The bake cache outlives the package in out/paquete/cache: Blender only runs for what changed.
# No `.blend`: the review file is for whoever bakes, not for the viewer (D17), and would weigh
# more than the whole library.
$cadena = Join-Path $destino "demo/cadena-completa.redes"
$cacheDemo = Join-Path $destino "demo/biblioteca/horneado"
$cacheGuardada = Join-Path $raiz "out/paquete/cache"
New-Item -ItemType Directory -Force $cacheDemo | Out-Null
# Each piece goes with the breakdown its recipe wrote (D24): `cantidades --grupo despiece` reads it.
if (Test-Path $cacheGuardada) { Copy-Item (Join-Path $cacheGuardada "*.glb"), (Join-Path $cacheGuardada "*.despiece.json") $cacheDemo -Force -ErrorAction SilentlyContinue }
$redes = Join-Path $destino "redes.exe"
& $redes --quiet proyecto cadena --salida $cadena
$nombres = @("build_manhole") + ((Get-ChildItem "tools/blender/build_*.receta.json").Name -replace '\.receta\.json$', '' |
    Where-Object { $_ -ne "build_manhole" -and $_ -ne "build_pipe" }) + @("build_pipe")
foreach ($n in $nombres) {
    # The package bakes its own demo: it neither reads nor fills the shared library of the user (F20-13).
    & $redes --quiet -p $cadena biblioteca hornear --receta "$n" --sin-blend --sin-compartida
    if ($LASTEXITCODE -ne 0) {
        Write-Host ("No se pudo hornear " + $n + " para la demo (hace falta Blender 5.1 la primera vez).") -ForegroundColor Red
        exit 1
    }
}
New-Item -ItemType Directory -Force $cacheGuardada | Out-Null
Copy-Item (Join-Path $cacheDemo "*.glb"), (Join-Path $cacheDemo "*.despiece.json") $cacheGuardada -Force

Copy-Item "README.md", "LICENSE" -Destination (Join-Path $destino "docs") -Force -ErrorAction SilentlyContinue
Copy-Item "docs/04-guia.md", "docs/18-backlog.md", "docs/20-familias-captacion-tratamiento.md" -Destination (Join-Path $destino "docs") -Force -ErrorAction SilentlyContinue
# The family sheets with their index (F20-09): the inspector's «Ficha» button and `redes ficha`
# look for docs/familias/fichas next to the executable.
$fichas = Join-Path $destino "docs/familias/fichas"
New-Item -ItemType Directory -Force $fichas | Out-Null
Copy-Item "docs/familias/fichas/*" $fichas -Force

$ciudad = @'
@echo off
cd /d "%~dp0"
start "" redes-app.exe --abrir "demo\ciudad-san-bartolo.redes"
'@
Set-Content -Path (Join-Path $destino "Abrir ciudad.bat") -Value $ciudad -Encoding ascii

$cadena = @'
@echo off
cd /d "%~dp0"
start "" redes-app.exe --abrir "demo\cadena-completa.redes"
'@
Set-Content -Path (Join-Path $destino "Abrir cadena.bat") -Value $cadena -Encoding ascii

$marca = "redes " + $Version + " - " + (Get-Date -Format "yyyy-MM-dd")
Set-Content -Path (Join-Path $destino "VERSION.txt") -Value $marca -Encoding utf8

$zip = Join-Path $raiz ("out/paquete/redes-" + $Version + "-windows-x64.zip")
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $destino -DestinationPath $zip -CompressionLevel Optimal

$mb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host ("Paquete: " + $zip + " (" + $mb + " MB)") -ForegroundColor Green
