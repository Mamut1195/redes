# Mide cuánto tarda el ciclo de compilar y probar, con el mismo método antes y después de un cambio
# (docs/changes/2026-12-18-compilacion-en-tandas, CA-01 y CA-05).
#
# Uso:  pwsh -NoProfile -File scripts/medir-compilacion.ps1 -Etiqueta antes
#       pwsh -NoProfile -File scripts/medir-compilacion.ps1 -Etiqueta despues-02 -Lista nextest
#       pwsh -NoProfile -File scripts/medir-compilacion.ps1 -Etiqueta jobs8 -Pasos binarios -Jobs 8
#       pwsh -NoProfile -File scripts/medir-compilacion.ps1 -Comparar antes.txt,despues.txt
#
# Pasos (todos por defecto):
#   check     calienta con un `check` rápido sin medir (salvo -SinCalentar), cambia la fecha de
#             crates/redes-core/src/lib.rs (sin tocar su contenido) y mide `check` rápido «tibio»,
#             con el tiempo de cada paso que imprime el propio check.
#   binarios  cambia la misma fecha y mide `cargo test --workspace --no-run --timings`: cuenta los
#             binarios de prueba y copia el informe HTML de --timings.
#   lista     escribe la lista ordenada de pruebas («binario prueba», con « (ignorada)» si lo está)
#             y las doc-tests («doc:crate prueba»). Binario con el nombre de nextest: `crate` para
#             las unitarias de la librería, `crate::bin/nombre` para las de un binario y
#             `crate::nombre` para tests/nombre.rs. -Lista cargo corre cada binario con --list;
#             -Lista nextest usa `cargo nextest list`.
# Mientras compila muestrea cada segundo la memoria de rustc, clippy-driver, cargo y los enlazadores
# (link, rust-lld, lld-link), cuántos enlazadores hay vivos y la memoria libre del sistema.
# Todo queda en out/compilacion/<Etiqueta>/ (no versionado): registros, CSV de memoria, HTML de
# --timings, pruebas.txt y resumen.md.
# -Comparar: líneas de la primera lista que faltan en la segunda (salida 1) y líneas nuevas (aviso).
# Salida: 0 bien; 1 un paso falló o se perdieron pruebas; 2 otra compilación en marcha o argumentos.

param(
    [string]$Etiqueta = "",
    # Con `pwsh -File` una lista llega como un solo texto: «binarios,lista» se separa abajo.
    [string[]]$Pasos = @("check", "binarios", "lista"),
    [switch]$SinCalentar,
    [int]$Jobs = 2,
    [ValidateSet("cargo", "nextest")]
    [string]$Lista = "cargo",
    [string[]]$Comparar = @()
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
[Environment]::CurrentDirectory = $root
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { $null = $_ }

$touchedFile = "crates/redes-core/src/lib.rs"
$compilerProcesses = @("rustc", "clippy-driver", "cargo", "link", "rust-lld", "lld-link", "rustdoc")
$linkerProcesses = @("link", "rust-lld", "lld-link")

function Compare-TestLists([string]$before, [string]$after) {
    $old = @(Get-Content -LiteralPath $before -Encoding UTF8 | Where-Object { $_ })
    $new = @(Get-Content -LiteralPath $after -Encoding UTF8 | Where-Object { $_ })
    $newSet = [System.Collections.Generic.HashSet[string]]::new([string[]]$new)
    $oldSet = [System.Collections.Generic.HashSet[string]]::new([string[]]$old)
    $lost = @($old | Where-Object { -not $newSet.Contains($_) })
    $added = @($new | Where-Object { -not $oldSet.Contains($_) })
    Write-Host ("{0} pruebas antes, {1} después; {2} perdidas, {3} nuevas" -f $old.Count, $new.Count, $lost.Count, $added.Count)
    foreach ($line in $lost) { Write-Host "  PERDIDA: $line" -ForegroundColor Red }
    foreach ($line in $added) { Write-Host "  nueva: $line" -ForegroundColor Yellow }
    if ($lost.Count) { exit 1 }
    exit 0
}

$Comparar = @($Comparar | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
if ($Comparar.Count) {
    if ($Comparar.Count -ne 2) { Write-Host "-Comparar pide dos listas" -ForegroundColor Red; exit 2 }
    Compare-TestLists $Comparar[0] $Comparar[1]
}
if (-not $Etiqueta) { Write-Host "Falta -Etiqueta (p. ej. antes)" -ForegroundColor Red; exit 2 }
$Pasos = @($Pasos | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($paso in $Pasos) {
    if (@("check", "binarios", "lista") -notcontains $paso) { Write-Host "-Pasos admite check, binarios y lista" -ForegroundColor Red; exit 2 }
}

$busy = @(Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue)
if ($busy.Count) {
    Write-Host "Hay otra compilación en marcha ($($busy.Count) procesos cargo/rustc): una a la vez (AGENTS.md)." -ForegroundColor Red
    exit 2
}

$env:CARGO_BUILD_JOBS = "$Jobs"
if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = "1" }
$outDir = Join-Path $root "out/compilacion/$Etiqueta"
New-Item -ItemType Directory -Force $outDir | Out-Null
$summary = [System.Collections.Generic.List[string]]::new()
$summary.Add("# Medición «$Etiqueta» ($(Get-Date -Format 'yyyy-MM-dd HH:mm'))")
$summary.Add("")
$summary.Add("CARGO_BUILD_JOBS=$Jobs, CARGO_INCREMENTAL=$env:CARGO_INCREMENTAL, $(rustc -V), HEAD $(git rev-parse --short HEAD)")

function Start-MemorySampler([string]$csv) {
    $flag = "$csv.vivo"
    Set-Content -LiteralPath $flag -Value "1"
    $job = Start-Job -ArgumentList $csv, $flag, $compilerProcesses, $linkerProcesses -ScriptBlock {
        param($csv, $flag, $names, $linkers)
        $lines = [System.Collections.Generic.List[string]]::new()
        $lines.Add("segundo,memoria_compilacion_mb,enlazadores,libre_sistema_mb")
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while (Test-Path -LiteralPath $flag) {
            $procs = @(Get-Process -Name $names -ErrorAction SilentlyContinue)
            $bytes = ($procs | Measure-Object WorkingSet64 -Sum).Sum
            $links = @($procs | Where-Object { $linkers -contains $_.Name }).Count
            $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1KB
            $lines.Add([string]::Format([cultureinfo]::InvariantCulture, "{0:F1},{1:F0},{2},{3:F0}",
                    $clock.Elapsed.TotalSeconds, ($bytes / 1MB), $links, $free))
            Start-Sleep -Milliseconds 1000
        }
        Set-Content -LiteralPath $csv -Value $lines -Encoding UTF8
    }
    return @{ Job = $job; Flag = $flag; Csv = $csv }
}

function Stop-MemorySampler($sampler) {
    Remove-Item -LiteralPath $sampler.Flag -Force
    Wait-Job $sampler.Job | Out-Null
    Remove-Job $sampler.Job
    $rows = @(Import-Csv -LiteralPath $sampler.Csv)
    if (-not $rows.Count) { return "sin muestras" }
    $peak = ($rows | ForEach-Object { [double]$_.memoria_compilacion_mb } | Measure-Object -Maximum).Maximum
    $minFree = ($rows | ForEach-Object { [double]$_.libre_sistema_mb } | Measure-Object -Minimum).Minimum
    $startFree = [double]$rows[0].libre_sistema_mb
    $linkSeconds = @($rows | Where-Object { [int]$_.enlazadores -gt 0 }).Count
    $linkProcessSeconds = ($rows | ForEach-Object { [int]$_.enlazadores } | Measure-Object -Sum).Sum
    $maxLinks = ($rows | ForEach-Object { [int]$_.enlazadores } | Measure-Object -Maximum).Maximum
    return ("memoria pico de compilación {0:N0} MB; memoria libre del sistema mínima {1:N0} MB (al empezar {2:N0} MB); " +
        "algún enlazador vivo ~{3} s, enlazador·segundo ~{4}, hasta {5} enlazadores a la vez ({6} muestras de ~1 s)") -f
        $peak, $minFree, $startFree, $linkSeconds, $linkProcessSeconds, $maxLinks, $rows.Count
}

function Set-TouchedFileTime {
    (Get-Item -LiteralPath $touchedFile).LastWriteTime = Get-Date
}

function Measure-Check {
    if (-not $SinCalentar) {
        Write-Host "== calentando con un check rápido (no se mide)" -ForegroundColor Cyan
        $warm = [Diagnostics.Stopwatch]::StartNew()
        & powershell -NoProfile -File scripts/check.ps1 2>&1 | Tee-Object -FilePath (Join-Path $outDir "check-calentar.log") | Out-Host
        $summary.Add(("- check de calentamiento: salida {0}, {1:N1} min" -f $LASTEXITCODE, $warm.Elapsed.TotalMinutes))
    }
    Set-TouchedFileTime
    Write-Host "== check rápido tibio (tras cambiar la fecha de $touchedFile)" -ForegroundColor Cyan
    $sampler = Start-MemorySampler (Join-Path $outDir "memoria-check.csv")
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $log = Join-Path $outDir "check-tibio.log"
    & powershell -NoProfile -File scripts/check.ps1 2>&1 | Tee-Object -FilePath $log | Out-Host
    $code = $LASTEXITCODE
    $elapsed = $clock.Elapsed
    $memory = Stop-MemorySampler $sampler
    $summary.Add("")
    $summary.Add("## check rápido tibio")
    $summary.Add(("- salida {0}, {1:N1} min ({2:N0} s); archivo de fecha cambiada: {3}" -f $code, $elapsed.TotalMinutes, $elapsed.TotalSeconds, $touchedFile))
    $summary.Add("- $memory")
    $summary.Add("- pasos (los imprime check):")
    Get-Content -LiteralPath $log -Encoding UTF8 | Where-Object { $_ -match '^\s*[\d.,]+ s  ' } |
        ForEach-Object { $summary.Add("    $($_.Trim())") }
    return $code
}

function Get-TestArtifacts([string[]]$extraArgs) {
    $json = & cargo test --workspace --no-run --message-format=json @extraArgs 2>$null
    $code = $LASTEXITCODE
    $artifacts = @($json | Where-Object { $_ -like '{"reason":"compiler-artifact"*' } | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.profile.test -and $_.executable })
    return @{ Code = $code; Artifacts = $artifacts }
}

function Get-PackageName($artifact) {
    if ($artifact.package_id -match '/([^/#]+)#(?:([^@]+)@)?') { if ($Matches[2]) { return $Matches[2] } return $Matches[1] }
    return ($artifact.package_id -split ' ')[0]
}

function Get-BinaryId($artifact) {
    $package = Get-PackageName $artifact
    $kind = $artifact.target.kind[0]
    if ($kind -eq "lib" -or $kind -eq "rlib") { return $package }
    if ($kind -eq "bin") { return "${package}::bin/$($artifact.target.name)" }
    if ($kind -eq "test") { return "${package}::$($artifact.target.name)" }
    return "${package}::$kind/$($artifact.target.name)"
}

function Get-TimingsSummary([string]$html) {
    $text = Get-Content -LiteralPath $html -Raw -Encoding UTF8
    if ($text -notmatch '(?s)const UNIT_DATA = (\[.*?\]);') { return @("- sin UNIT_DATA en el HTML de --timings") }
    $units = @($Matches[1] | ConvertFrom-Json)
    $groups = $units | ForEach-Object {
        # target: ` nombre "test" (test)`, ` nombre "lib" (test)`, ` nombre "bin"`, ` nombre "lib" (doc test)`…
        $kind = if ($_.target -match '"test" \(test\)') { "pruebas de integración" } elseif ($_.target -match '\(doc test\)') { "doc-tests" }
                elseif ($_.target -match '\(test\)') { "pruebas unitarias" } elseif ($_.target -match '"bin"') { "binario" }
                elseif ($_.target -match '"example"') { "ejemplo" } elseif ($_.target -match 'build') { "build script" } else { "librería" }
        $own = @("redes-core", "redes-cli", "redes-app") -contains $_.name
        [pscustomobject]@{ Group = "{0} {1}" -f $(if ($own) { $_.name } else { "dependencias" }), $kind; Duration = [double]$_.duration }
    } | Group-Object Group | Sort-Object Name
    $lines = @("- unidades recompiladas por --timings: $($units.Count) (suma de su duración por grupo; corren en paralelo):")
    foreach ($g in $groups) {
        $stats = $g.Group | Measure-Object Duration -Sum -Maximum
        $lines += ("    {0}: {1} unidades, suma {2:N1} s, la más larga {3:N1} s" -f $g.Name, $g.Count, $stats.Sum, $stats.Maximum)
    }
    return $lines
}

function Measure-TestBinaries {
    Set-TouchedFileTime
    Write-Host "== cargo test --workspace --no-run --timings (tras cambiar la fecha de $touchedFile)" -ForegroundColor Cyan
    $timingsDir = Join-Path $root "target/cargo-timings"
    $sampler = Start-MemorySampler (Join-Path $outDir "memoria-binarios.csv")
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $build = Get-TestArtifacts @("--timings")
    $elapsed = $clock.Elapsed
    $memory = Stop-MemorySampler $sampler
    $html = Get-ChildItem -LiteralPath $timingsDir -Filter "cargo-timing-*.html" | Sort-Object LastWriteTime | Select-Object -Last 1
    $byKind = $build.Artifacts | Group-Object { $_.target.kind[0] } | ForEach-Object { "$($_.Count) $($_.Name)" }
    $summary.Add("")
    $summary.Add("## cargo test --workspace --no-run --timings, tibio")
    $summary.Add(("- salida {0}, {1:N1} min ({2:N0} s)" -f $build.Code, $elapsed.TotalMinutes, $elapsed.TotalSeconds))
    $summary.Add("- $memory")
    $summary.Add("- binarios de prueba: $($build.Artifacts.Count) ($($byKind -join ', '))")
    if ($html) {
        Copy-Item -LiteralPath $html.FullName -Destination (Join-Path $outDir "cargo-timing.html") -Force
        foreach ($line in Get-TimingsSummary $html.FullName) { $summary.Add($line) }
    }
    return $build.Code
}

function Get-DocTests {
    $current = ""
    $lines = foreach ($line in (& cargo test --workspace --doc -- --list --format terse 2>&1 | ForEach-Object { "$_" })) {
        if ($line -match '^\s*Doc-tests (\S+)') { $current = $Matches[1]; continue }
        if ($line -match '^(.*): test$') { "doc:$current $($Matches[1])" }
    }
    return @($lines)
}

function Get-TestsFromBinaries {
    $build = Get-TestArtifacts @()
    if ($build.Code -ne 0) { throw "cargo test --no-run salió con $($build.Code)" }
    $lines = foreach ($artifact in $build.Artifacts) {
        $id = Get-BinaryId $artifact
        $packageDir = Split-Path -Parent $artifact.manifest_path
        Push-Location $packageDir
        try {
            $ignored = @(& $artifact.executable --list --format terse --ignored | Where-Object { $_ -match ': test$' } |
                ForEach-Object { $_ -replace ': test$', '' })
            & $artifact.executable --list --format terse | Where-Object { $_ -match ': test$' } | ForEach-Object {
                $name = $_ -replace ': test$', ''
                if ($ignored -contains $name) { "$id $name (ignorada)" } else { "$id $name" }
            }
        } finally { Pop-Location }
    }
    return @($lines)
}

function Get-TestsFromNextest {
    $json = (& cargo nextest list --workspace --run-ignored all --message-format json 2>$null) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "cargo nextest list salió con $LASTEXITCODE" }
    $listing = $json | ConvertFrom-Json
    $lines = foreach ($suite in $listing.'rust-suites'.PSObject.Properties) {
        foreach ($case in $suite.Value.testcases.PSObject.Properties) {
            if ($case.Value.ignored) { "$($suite.Name) $($case.Name) (ignorada)" } else { "$($suite.Name) $($case.Name)" }
        }
    }
    return @($lines)
}

function Write-TestList {
    Write-Host "== lista de pruebas ($Lista)" -ForegroundColor Cyan
    $tests = if ($Lista -eq "nextest") { Get-TestsFromNextest } else { Get-TestsFromBinaries }
    $doc = Get-DocTests
    $all = @($tests + $doc | Sort-Object -Unique -Culture "")
    $file = Join-Path $outDir "pruebas.txt"
    [IO.File]::WriteAllLines($file, [string[]]$all, [Text.UTF8Encoding]::new($false))
    $ignoredCount = @($all | Where-Object { $_ -like "* (ignorada)" }).Count
    $binaries = @($tests | ForEach-Object { ($_ -split ' ')[0] } | Sort-Object -Unique).Count
    $summary.Add("")
    $summary.Add("## lista de pruebas ($Lista)")
    $summary.Add("- $($all.Count) pruebas: $($tests.Count) en $binaries binarios ($ignoredCount ignoradas) y $($doc.Count) doc-tests; en pruebas.txt")
}

$failed = $false
if ($Pasos -contains "check") { if ((Measure-Check) -ne 0) { $failed = $true } }
if ($Pasos -contains "binarios") { if ((Measure-TestBinaries) -ne 0) { $failed = $true } }
if ($Pasos -contains "lista") { Write-TestList }

$summaryFile = Join-Path $outDir "resumen.md"
[IO.File]::WriteAllLines($summaryFile, [string[]]$summary, [Text.UTF8Encoding]::new($false))
Write-Host ""
$summary | ForEach-Object { Write-Host $_ }
if ($failed) { exit 1 }
exit 0
