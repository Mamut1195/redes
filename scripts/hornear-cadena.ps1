# Hornea la cadena demo versionada con todas las recetas (VR-03, D151, D-3 (a)): `redes proyecto
# cadena` y `redes biblioteca hornear` de cada receta, con el mismo bucle que empaquetar.ps1, y deja
# en demo/ la cadena, su manifiesto y sus piezas (.glb y despiece, sin .blend).
#
#   pwsh -File scripts/hornear-cadena.ps1                          # con target/release/redes.exe
#   pwsh -File scripts/hornear-cadena.ps1 -Redes target/debug/redes.exe
#
# Necesita Blender 5.1 solo para las piezas que no estén ya en demo/biblioteca/horneado. La prueba
# crates/redes-cli/tests/vista_de_cerca.rs (CA-13) falla si una receta cambia sin correr este guion.
# No corre a la vez que una compilación (AGENTS.md, Trampas).

param(
    [string]$Redes = "target/release/redes.exe",
    [string]$Blender = ""
)

$ErrorActionPreference = "Stop"
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

if (-not (Test-Path $Redes)) {
    Write-Host "No está ${Redes}: compile antes con cargo build --release -p redes-cli o indíquelo con -Redes." -ForegroundColor Red
    exit 1
}

# Everything is baked in a work folder first: a recipe that fails leaves demo/ as it was.
$trabajo = "out/hornear-cadena"
if (Test-Path $trabajo) { Remove-Item -Recurse -Force $trabajo }
$cache = Join-Path $trabajo "biblioteca/horneado"
New-Item -ItemType Directory -Force $cache | Out-Null
# The versioned pieces are the cache: Blender only runs for what changed.
if (Test-Path "demo/biblioteca/horneado") {
    Get-ChildItem "demo/biblioteca/horneado" -File | Copy-Item -Destination $cache
}
$cadena = Join-Path $trabajo "cadena-completa.redes"

# Only the official layer's recipes, found by name (D138), never the user's shared library
# (F20-13); the journal names nobody (D2). The layer is named relative to the repo, so the journal
# cites no folder of this machine.
$env:REDES_BIBLIOTECA_OFICIAL = "biblioteca-oficial"
Remove-Item Env:REDES_RECETAS, Env:REDES_JOURNAL_USUARIO -ErrorAction SilentlyContinue
if ($Blender) { $env:REDES_BLENDER = $Blender }

& $Redes --quiet proyecto cadena --salida $cadena
if ($LASTEXITCODE -ne 0) {
    Write-Host "redes proyecto cadena falló; demo/ no cambia." -ForegroundColor Red
    exit 1
}
$nombres = @("build_manhole") + ((Get-ChildItem "tools/blender/build_*.receta.json").Name -replace '\.receta\.json$', '' |
    Where-Object { $_ -ne "build_manhole" -and $_ -ne "build_pipe" }) + @("build_pipe")
$reloj = [Diagnostics.Stopwatch]::StartNew()
foreach ($n in $nombres) {
    $salida = & $Redes -p $cadena biblioteca hornear --receta "$n" --sin-blend --sin-compartida
    $codigo = $LASTEXITCODE
    $sobre = $salida | ConvertFrom-Json
    if ($codigo -ne 0 -or -not $sobre.ok) {
        $porque = ($sobre.diagnostics | ForEach-Object { $_.message }) -join "; "
        Write-Host "No se pudo hornear $n ($porque): demo/ no cambia. Hace falta Blender 5.1 para las piezas nuevas." -ForegroundColor Red
        exit 1
    }
    $h = $sobre.data.horneado
    Write-Host ("{0}: {1}/{2} objetos con pieza, {3} horneadas, {4} de la caché, {5} avisos" -f $n,
        $sobre.data.con_pieza, $sobre.data.objetos, $h.horneadas, $h.de_cache, @($sobre.warnings).Count)
}
$reloj.Stop()
Write-Host ("Horneado en {0:N1} s." -f $reloj.Elapsed.TotalSeconds) -ForegroundColor Cyan

# Every piece the baked chain cites, its .glb and its breakdown, must be in the cache: demo/ only
# gets a chain whose pieces are all beside it (B5 of Vista de cerca's review).
$manifiesto = Get-Content (Join-Path $trabajo "biblioteca.json") -Raw | ConvertFrom-Json
$citadas = @($manifiesto.piezas | ForEach-Object { Split-Path -Leaf $_.archivo })
$archivosCitados = @($citadas | ForEach-Object {
    $clave = [IO.Path]::GetFileNameWithoutExtension($_)
    "$clave.glb"
    "$clave.despiece.json"
})
$faltan = @($archivosCitados | Where-Object { -not (Test-Path -LiteralPath (Join-Path $cache $_)) })
if ($faltan.Count -gt 0) {
    Write-Host ("La cadena horneada cita piezas que no están en {0}: {1}. demo/ no cambia." -f $cache, ($faltan -join ", ")) -ForegroundColor Red
    exit 1
}

# A bake that only differs in the time of its journal entries changes nothing: demo/ stays as it is,
# so running the script again leaves no diff to commit. demo/ must also hold every cited piece as
# baked: one missing or different is not the same chain.
$sinHora = { param($archivo) (Get-Content $archivo -Raw) -replace '"cuando":\s*"[^"]*"', '' }
$piezasIguales = {
    foreach ($archivo in $archivosCitados) {
        $versionada = Join-Path "demo/biblioteca/horneado" $archivo
        $horneada = Join-Path $cache $archivo
        if (-not (Test-Path -LiteralPath $versionada) -or -not (Test-Path -LiteralPath $horneada)) { return $false }
        if ((Get-FileHash -LiteralPath $versionada).Hash -ne (Get-FileHash -LiteralPath $horneada).Hash) { return $false }
    }
    $true
}
$mismaCadena = (Test-Path "demo/cadena-completa.redes") -and
    ((& $sinHora "demo/cadena-completa.redes") -eq (& $sinHora (Join-Path $trabajo "cadena-completa.redes"))) -and
    (Test-Path "demo/biblioteca.json") -and
    ((Get-FileHash "demo/biblioteca.json").Hash -eq (Get-FileHash (Join-Path $trabajo "biblioteca.json")).Hash) -and
    (& $piezasIguales)
if ($mismaCadena) {
    Write-Host "La cadena horneada es la misma que la versionada: demo/ no cambia." -ForegroundColor Cyan
    exit 0
}

# Into demo/: the chain with its terrain and lock, the manifest, and only the pieces it lists.
Get-ChildItem "demo" -File -Filter "cadena-completa.*" | Remove-Item
Get-ChildItem $trabajo -File | Copy-Item -Destination "demo"
if (Test-Path "demo/biblioteca/horneado") { Remove-Item -Recurse -Force "demo/biblioteca/horneado" }
New-Item -ItemType Directory -Force "demo/biblioteca/horneado" | Out-Null
foreach ($archivo in $archivosCitados) {
    Copy-Item -LiteralPath (Join-Path $cache $archivo) "demo/biblioteca/horneado"
}
$bytes = (Get-ChildItem "demo/biblioteca/horneado" -File | Measure-Object Length -Sum).Sum
Write-Host ("demo/biblioteca/horneado: {0} archivos, {1:N2} MB." -f (Get-ChildItem "demo/biblioteca/horneado" -File).Count, ($bytes / 1MB)) -ForegroundColor Cyan