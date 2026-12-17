# Graba la demo de una feature y lista los tests con la configuración real del runner.
#
# Uso:  powershell -NoProfile -File scripts/demo.ps1 <feature> [-Cambio <nombre>] [-Grabador rune|gdigrab] [-Compilar]
#       powershell -NoProfile -File scripts/demo.ps1 -ListarTests [-Salida tests.txt]
#
# Guiones por feature, en demos/ (versioned_scripts.rs reproduce cada guion --script de ahí):
#   demos/<feature>.tape       CLI: solo los pasos de vhs (Type, Enter, Sleep, Wait...). Este script
#                              antepone la cabecera (Output, Set Shell, tamaño) y una preparación
#                              oculta que define `redes` y entra en una carpeta temporal vacía.
#   demos/<feature>.app.json   app: {"descripcion", "proyecto", "escena", "guion", "opciones",
#                              "duracion_s", "tamano"}. "proyecto" es el nombre de una demo de
#                              `redes proyecto <x>` (demo, ciudad, cadena, catalogo, plantilla,
#                              catalogo-total) o una ruta a un .redes relativa a la raíz del repo
#                              (con "preparar", órdenes de `redes` sobre una copia; ver
#                              Copy-ProyectoPreparado);
#                              "guion" es un --script de Rune (demos/<feature>.guion.json).
#
# Grabadores de la app:
#   rune (por omisión)  redes-app --video: la app se graba a sí misma sin ventana y reproduce el
#                       guion entero (clics, arrastres, rueda y teclas). Determinista.
#   gdigrab             abre la ventana de verdad y ffmpeg graba la ventana por su título. Con
#                       --script Rune corre sin ventana, así que aquí el guion NO se reproduce: la
#                       demo se guía a mano (fabrica/demo.md, escritorio sin prueba automática).
#
# Videos en ~/.fabrica/demos/redes/<cambio>/<feature>.mp4 con <feature>.mp4.commit (git rev-parse
# HEAD); después rehace el índice con demos.py de la skill fabrica.
#
# -ListarTests: compila las pruebas como `cargo test --workspace` (la configuración del CI y de
# check) y escribe un id por línea, `<paquete>/<tipo>:<objetivo>::<test>`, ordenado, para
# `regresion.py comparar`. Un filtro, `#[ignore]` o un `--skip` nuevo en el runner cambia la lista.
#
# Salida: 0 bien; 1 falló la grabación, la compilación o el listado; 2 argumentos o guion ausente.
# Este archivo lleva BOM UTF-8: sin él, Windows PowerShell 5.1 lee mal sus tildes y el título de
# la ventana.

param(
    [Parameter(Position = 0)][string]$Feature = "",
    [string]$Cambio = "",
    [ValidateSet("rune", "gdigrab")][string]$Grabador = "rune",
    [switch]$Compilar,
    [switch]$ListarTests,
    [string]$Salida = "",
    [switch]$SinIndice
)

$ErrorActionPreference = "Stop"
$Raiz = Split-Path -Parent $PSScriptRoot
$TituloVentana = "Redes — visor 3D"
$Utf8SinBom = New-Object System.Text.UTF8Encoding $false
$Utf8ConBom = New-Object System.Text.UTF8Encoding $true

function Stop-Demo([string]$mensaje, [int]$codigo) {
    Write-Host "demo: $mensaje" -ForegroundColor Red
    exit $codigo
}

function Get-TargetDir {
    if ($env:CARGO_TARGET_DIR) { return $env:CARGO_TARGET_DIR }
    return Join-Path $Raiz "target"
}

function Invoke-Cargo([string[]]$argumentos) {
    Push-Location $Raiz
    try {
        & cargo @argumentos | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Demo "cargo $($argumentos -join ' ') salió con $LASTEXITCODE" 1 }
    } finally {
        Pop-Location
    }
}

# El binario compilado más reciente entre release y debug; con -Compilar, primero el release.
function Get-Binario([string]$nombre) {
    $target = Get-TargetDir
    $candidatos = @("release", "debug") |
        ForEach-Object { Join-Path (Join-Path $target $_) "$nombre.exe" } |
        Where-Object { Test-Path $_ } |
        Sort-Object { (Get-Item $_).LastWriteTime } -Descending
    if (-not $candidatos) {
        Stop-Demo "no hay $nombre.exe en $target\release ni \debug: compílalo o usa -Compilar" 1
    }
    return @($candidatos)[0]
}

function Get-NombreCambio {
    if ($Cambio) { return $Cambio }
    $rama = (& git -C $Raiz rev-parse --abbrev-ref HEAD).Trim()
    return ($rama -replace '[\\/:*?"<>|]', '-')
}

function Get-CarpetaDemos {
    $carpeta = Join-Path (Join-Path (Join-Path $HOME ".fabrica") "demos") (Join-Path "redes" (Get-NombreCambio))
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
    return $carpeta
}

function New-CarpetaTrabajo {
    $carpeta = Join-Path ([IO.Path]::GetTempPath()) ("redes-demo-" + $Feature + "-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
    return $carpeta
}

function Write-Texto([string]$ruta, [string]$texto, $codificacion) {
    [IO.File]::WriteAllText($ruta, $texto, $codificacion)
}

function Write-Sello([string]$video) {
    $commit = (& git -C $Raiz rev-parse HEAD).Trim()
    Write-Texto "$video.commit" "$commit`n" $Utf8SinBom
    if (& git -C $Raiz status --porcelain) {
        Write-Host "demo: el árbol tiene cambios sin commit; el video no es exactamente $commit" -ForegroundColor Yellow
    }
}

function Update-Indice {
    if ($SinIndice) { return }
    $demosPy = @(
        (Join-Path $HOME ".agents\skills\fabrica\scripts\demos.py"),
        (Join-Path $HOME ".claude\skills\fabrica\scripts\demos.py")
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $demosPy) {
        Write-Host "demo: no encuentro demos.py de la skill fabrica; el índice queda como estaba" -ForegroundColor Yellow
        return
    }
    & python $demosPy | Out-Host
}

function ConvertTo-RutaVhs([string]$ruta) {
    return $ruta -replace '\\', '/'
}

# La cabecera y la preparación oculta del .tape: `redes` es una función que llama al binario
# (su ruta tiene espacios, que vhs no sabe escribir) y la sesión empieza limpia en $trabajo.
function New-Tape([string]$cuerpo, [string]$video, [string]$trabajo) {
    $redes = Get-Binario "redes"
    $preparacion = Join-Path $trabajo "preparar.ps1"
    $lineasPreparacion = @(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8",
        "Remove-Item Env:REDES_PROJECT -ErrorAction SilentlyContinue",
        "function redes { & '$($redes -replace "'", "''")' @args }",
        "function prompt { 'PS> ' }",
        "Set-Location -LiteralPath '$($trabajo -replace "'", "''")'"
    )
    Write-Texto $preparacion (($lineasPreparacion -join "`r`n") + "`r`n") $Utf8ConBom
    $cabecera = @(
        "Output `"$(ConvertTo-RutaVhs $video)`"",
        "Set Shell `"powershell`"",
        "Set FontSize 18",
        "Set Width 1280",
        "Set Height 800",
        "Set TypingSpeed 35ms",
        "Hide",
        "Type `". '$(ConvertTo-RutaVhs $preparacion)'`"",
        "Enter",
        "Sleep 1s",
        "Type `"Clear-Host`"",
        "Enter",
        "Sleep 500ms",
        "Show",
        ""
    )
    return ($cabecera -join "`n") + $cuerpo
}

function Invoke-DemoCli([string]$guion) {
    $cuerpo = [IO.File]::ReadAllText($guion)
    if ($cuerpo -match '(?m)^\s*(Output|Set Shell)\b') {
        Stop-Demo "$guion no lleva Output ni Set Shell: los pone este script" 2
    }
    if (-not (Get-Command vhs -ErrorAction SilentlyContinue)) { Stop-Demo "falta vhs (winget install charmbracelet.vhs)" 1 }
    $trabajo = New-CarpetaTrabajo
    $video = Join-Path (Get-CarpetaDemos) "$Feature.mp4"
    $tape = Join-Path $trabajo "$Feature.tape"
    Write-Texto $tape (New-Tape $cuerpo $video $trabajo) $Utf8SinBom
    & vhs $tape | Out-Host
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $video)) { Stop-Demo "vhs no grabó $video (tape en $tape)" 1 }
    return $video
}

$DemosDeLaCli = @("demo", "ciudad", "cadena", "catalogo", "plantilla", "catalogo-total")

function Get-ProyectoDeLaDemo($manifiesto, [string]$trabajo) {
    $proyecto = [string]$manifiesto.proyecto
    if (-not $proyecto) { return $null }
    if ($DemosDeLaCli -contains $proyecto) {
        $ruta = Join-Path $trabajo "$proyecto.redes"
        & (Get-Binario "redes") proyecto $proyecto --salida $ruta --quiet | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Demo "redes proyecto $proyecto salió con $LASTEXITCODE" 1 }
        return $ruta
    }
    $ruta = Join-Path $Raiz $proyecto
    if (-not (Test-Path $ruta)) { Stop-Demo "el proyecto $ruta no existe" 2 }
    if ($manifiesto.preparar) { return Copy-ProyectoPreparado $manifiesto $ruta $trabajo }
    return $ruta
}

# "preparar": órdenes de `redes` (una lista de argumentos cada una) que se aplican y se guardan sobre
# una copia del proyecto del repo en la carpeta de trabajo: el .redes con sus archivos (<nombre>.*),
# sus piezas (biblioteca/), sus catálogos (catalogos/) y su manifiesto (biblioteca.json). La capa
# oficial es la del repo y las de empresa y usuario no existen, como en las pruebas: el repo no cambia.
function Copy-ProyectoPreparado($manifiesto, [string]$original, [string]$trabajo) {
    $carpeta = Split-Path -Parent $original
    $nombre = [IO.Path]::GetFileNameWithoutExtension($original)
    Get-ChildItem -LiteralPath $carpeta -File | Where-Object { $_.Name.StartsWith("$nombre.") -or $_.Name -eq "biblioteca.json" } |
        Copy-Item -Destination $trabajo
    foreach ($subcarpeta in "biblioteca", "catalogos") {
        $origen = Join-Path $carpeta $subcarpeta
        if (Test-Path $origen) { Copy-Item -LiteralPath $origen -Destination $trabajo -Recurse }
    }
    $ruta = Join-Path $trabajo ([IO.Path]::GetFileName($original))
    $capas = @{
        REDES_BIBLIOTECA_OFICIAL = (Join-Path $Raiz "biblioteca-oficial")
        REDES_BIBLIOTECA         = (Join-Path $trabajo "empresa-ausente")
        REDES_BIBLIOTECA_USUARIO = (Join-Path $trabajo "usuario-ausente")
    }
    $antes = @{}
    foreach ($variable in $capas.Keys) {
        $antes[$variable] = [Environment]::GetEnvironmentVariable($variable)
        [Environment]::SetEnvironmentVariable($variable, $capas[$variable])
    }
    try {
        foreach ($orden in $manifiesto.preparar) {
            $argumentos = @("-p", $ruta) + @($orden | ForEach-Object { [string]$_ }) + @("--quiet")
            & (Get-Binario "redes") @argumentos | Out-Host
            if ($LASTEXITCODE -ne 0) { Stop-Demo "redes $($orden -join ' ') salió con $LASTEXITCODE" 1 }
        }
    } finally {
        foreach ($variable in $capas.Keys) { [Environment]::SetEnvironmentVariable($variable, $antes[$variable]) }
    }
    return $ruta
}

# "rescate": órdenes de `redes` (una lista de argumentos cada una) que hacen los cambios que la
# ventana cerró sin guardar (D148). Se aplican sobre el proyecto de trabajo, el resultado se escribe
# como <proyecto>.rescate con la revisión de antes y el .redes vuelve a sus bytes: la app abre con
# el rescate vigente al lado. Los archivos de terreno no cambian (mismo nombre, mismo contenido).
function New-RescateDeLaDemo($manifiesto, [string]$ruta) {
    if (-not $manifiesto.rescate) { return }
    $original = [IO.File]::ReadAllBytes($ruta)
    $base = ([Text.Encoding]::UTF8.GetString($original) | ConvertFrom-Json).revision
    foreach ($orden in $manifiesto.rescate) {
        $argumentos = @("-p", $ruta) + @($orden | ForEach-Object { [string]$_ }) + @("--quiet")
        & (Get-Binario "redes") @argumentos | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Demo "redes $($orden -join ' ') salió con $LASTEXITCODE" 1 }
    }
    $cambiado = [IO.File]::ReadAllText($ruta, $Utf8SinBom)
    $rescate = "{`n  `"schema`": `"redes.rescate/1`",`n  `"revision_base`": $base,`n  `"proyecto`": $cambiado`n}`n"
    Write-Texto "$ruta.rescate" $rescate $Utf8SinBom
    [IO.File]::WriteAllBytes($ruta, $original)
}

function Get-ArgumentosApp($manifiesto) {
    $argumentos = @()
    if ($manifiesto.escena) { $argumentos += @("--scene", [string]$manifiesto.escena) }
    if ($manifiesto.tamano) { $argumentos += @("--size", [string]$manifiesto.tamano) }
    if ($manifiesto.opciones) { $argumentos += @($manifiesto.opciones | ForEach-Object { [string]$_ }) }
    return $argumentos
}

# --pointer y --keys dibujan el puntero y las teclas en el video; un release solo los trae con la
# feature `keys-overlay` de Rune, que redes-app no activa: con un release se graba sin ellos.
function Get-Superposicion([string]$binario) {
    if ($binario -match '\\debug\\') { return @("--pointer", "--keys") }
    Write-Host "demo: $binario es un release sin keys-overlay: el video no muestra puntero ni teclas (compila el debug para verlos)" -ForegroundColor Yellow
    return @()
}

function Invoke-AppConRune($manifiesto, [string]$video, [string]$duracion) {
    $binario = Get-Binario "redes-app"
    $argumentos = @("--video", $video, "--duration", $duracion) + (Get-Superposicion $binario) + (Get-ArgumentosApp $manifiesto)
    if ($manifiesto.guion) {
        $guion = Join-Path $Raiz ([string]$manifiesto.guion)
        if (-not (Test-Path $guion)) { Stop-Demo "falta el guion $guion" 2 }
        $argumentos += @("--script", $guion)
    }
    & $binario @argumentos | Out-Host
    if ($LASTEXITCODE -ne 0) { Stop-Demo "redes-app salió con $LASTEXITCODE" 1 }
}

function Wait-Ventana([System.Diagnostics.Process]$proceso, [int]$segundos) {
    for ($i = 0; $i -lt $segundos * 4; $i++) {
        $proceso.Refresh()
        if ($proceso.HasExited) { Stop-Demo "redes-app se cerró antes de abrir su ventana" 1 }
        if ($proceso.MainWindowTitle -eq $TituloVentana) { return }
        Start-Sleep -Milliseconds 250
    }
    Stop-Demo "en $segundos s no apareció la ventana «$TituloVentana»" 1
}

function Invoke-AppConGdigrab($manifiesto, [string]$video, [string]$duracion) {
    if ($manifiesto.guion) {
        Write-Host "demo: con --script la app corre sin ventana; gdigrab graba la ventana sin el guion: guíala a mano" -ForegroundColor Yellow
    }
    if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) { Stop-Demo "falta ffmpeg (winget install Gyan.FFmpeg)" 1 }
    $argumentos = @(Get-ArgumentosApp $manifiesto | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } })
    $inicio = @{ FilePath = (Get-Binario "redes-app"); PassThru = $true }
    if ($argumentos.Count -gt 0) { $inicio.ArgumentList = $argumentos }
    $app = Start-Process @inicio
    try {
        Wait-Ventana $app 60
        & ffmpeg -hide_banner -loglevel error -y -f gdigrab -framerate 15 -draw_mouse 1 -t $duracion `
            -i "title=$TituloVentana" -c:v libx264 -pix_fmt yuv420p $video | Out-Host
        if ($LASTEXITCODE -ne 0) { Stop-Demo "ffmpeg salió con $LASTEXITCODE" 1 }
    } finally {
        if (-not $app.HasExited) {
            [void]$app.CloseMainWindow()
            if (-not $app.WaitForExit(15000)) { Stop-Process -Id $app.Id -Force }
        }
    }
}

function Invoke-DemoApp([string]$guion) {
    $manifiesto = [IO.File]::ReadAllText($guion) | ConvertFrom-Json
    $trabajo = New-CarpetaTrabajo
    $proyecto = Get-ProyectoDeLaDemo $manifiesto $trabajo
    if ($proyecto) { New-RescateDeLaDemo $manifiesto $proyecto }
    $anterior = $env:REDES_PROJECT
    if ($proyecto) { $env:REDES_PROJECT = $proyecto } else { Remove-Item Env:REDES_PROJECT -ErrorAction SilentlyContinue }
    $video = Join-Path (Get-CarpetaDemos) "$Feature.mp4"
    $duracion = if ($manifiesto.duracion_s) { [string]$manifiesto.duracion_s } else { "8" }
    try {
        if ($Grabador -eq "rune") { Invoke-AppConRune $manifiesto $video $duracion }
        else { Invoke-AppConGdigrab $manifiesto $video $duracion }
    } finally {
        $env:REDES_PROJECT = $anterior
    }
    if (-not (Test-Path $video)) { Stop-Demo "no se escribió $video" 1 }
    return $video
}

# ---- Listado de tests ----

# El nombre del paquete de un package_id de cargo: `path+file:///…/redes-core#0.1.0`,
# `path+file:///…#redes-core@0.1.0` o el formato viejo `redes-core 0.1.0 (path+file:///…)`.
function Get-NombrePaquete([string]$id) {
    if ($id -notmatch '#') { return ($id -split ' ')[0] }
    $antes, $despues = $id -split '#', 2
    if ($despues -match '@') { return ($despues -split '@')[0] }
    return ($antes.TrimEnd('/') -split '/')[-1]
}

# Ejecutable de pruebas → `<paquete>/<tipo>:<objetivo>`, de los mensajes JSON de `cargo test --no-run`.
function Get-MapaDeBinarios([string[]]$mensajes) {
    $mapa = @{}
    foreach ($linea in $mensajes) {
        if (-not $linea.StartsWith("{")) { continue }
        $m = $linea | ConvertFrom-Json
        if ($m.reason -ne "compiler-artifact" -or -not $m.executable -or -not $m.profile.test) { continue }
        $clave = [IO.Path]::GetFileName([string]$m.executable).ToLowerInvariant()
        $mapa[$clave] = "$(Get-NombrePaquete $m.package_id)/$($m.target.kind[0]):$($m.target.name)"
    }
    return $mapa
}

# Un id por test a partir de la salida de `cargo test -- --list`: cada bloque empieza con
# `Running <fuente> (<ejecutable>)` o `Doc-tests <crate>` y sigue con líneas `nombre: test`.
function ConvertTo-IdsDeTest([string[]]$lineas, [hashtable]$mapa) {
    $ids = New-Object System.Collections.Generic.List[string]
    $binario = $null
    foreach ($linea in $lineas) {
        if ($linea -match '^\s*Running\s+.*\((.+)\)\s*$') {
            $exe = [IO.Path]::GetFileName($Matches[1].Trim()).ToLowerInvariant()
            $binario = if ($mapa.ContainsKey($exe)) { $mapa[$exe] } else { "?:" + ($exe -replace '-[0-9a-f]+\.exe$', '') }
        } elseif ($linea -match '^\s*Doc-tests\s+(\S+)\s*$') {
            $binario = "$($Matches[1])/doc"
        } elseif ($binario -and $linea -match '^(.+): (test|benchmark)\s*$') {
            $ids.Add("${binario}::$($Matches[1])")
        }
    }
    return @($ids | Sort-Object -Unique)
}

function Invoke-ComandoConTodo([string[]]$argumentos) {
    Push-Location $Raiz
    $previo = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $salida = & cargo @argumentos 2>&1 | ForEach-Object { "$_" }
        $codigo = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previo
        Pop-Location
    }
    if ($codigo -ne 0) {
        $salida | Select-Object -Last 30 | ForEach-Object { Write-Host $_ }
        Stop-Demo "cargo $($argumentos -join ' ') salió con $codigo" 1
    }
    return $salida
}

function Invoke-ListarTests {
    $mensajes = Invoke-ComandoConTodo @("test", "--workspace", "--no-run", "--message-format=json")
    $mapa = Get-MapaDeBinarios $mensajes
    $lista = Invoke-ComandoConTodo @("test", "--workspace", "--", "--list")
    $ids = ConvertTo-IdsDeTest $lista $mapa
    if ($ids.Count -eq 0) { Stop-Demo "el listado no trajo ningún test" 1 }
    $texto = ($ids -join "`n") + "`n"
    if ($Salida) {
        Write-Texto $Salida $texto $Utf8SinBom
        Write-Host "demo: $($ids.Count) tests en $Salida"
    } else {
        [Console]::Out.Write($texto)
    }
}

# Cargado con `. scripts/demo.ps1` (para probar sus funciones) no hace nada más.
if ($MyInvocation.InvocationName -eq ".") { return }

if ($ListarTests) {
    Invoke-ListarTests
    exit 0
}
if (-not $Feature) { Stop-Demo "falta la feature: scripts/demo.ps1 <feature> (guiones en demos/)" 2 }
if ($Compilar) { Invoke-Cargo @("build", "--release", "-p", "redes-app", "-p", "redes-cli") }

$tape = Join-Path $Raiz "demos\$Feature.tape"
$app = Join-Path $Raiz "demos\$Feature.app.json"
if (Test-Path $tape) { $video = Invoke-DemoCli $tape }
elseif (Test-Path $app) { $video = Invoke-DemoApp $app }
else { Stop-Demo "no hay guion para «$Feature»: falta demos\$Feature.tape o demos\$Feature.app.json" 2 }

Write-Sello $video
Write-Host "demo: $video"
Update-Indice
exit 0
