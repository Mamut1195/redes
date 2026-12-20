# The project's gate (docs/fabrica/determinismo.md, "Compuerta"). Same command in the agent's
# terminal, the pre-push hook (.githooks/pre-push) and the CI job `calidad`.
#
# Usage:  powershell -NoProfile -File scripts/check.ps1                  quick check
#         powershell -NoProfile -File scripts/check.ps1 -Crates redes-cli
#         powershell -NoProfile -File scripts/check.ps1 -Completo        same as the CI job `calidad`
#
# Quick: fmt, documents and findings lints, clippy and the tests (cargo-nextest, falling back to
# `cargo test`; the doc-tests with `cargo test --doc`) of the touched crates, and the
# architecture guards always. A crate is touched when it changes against -Base (commits, working
# tree and untracked files). redes-cli and redes-app consume redes-core through `api`, so a change in
# redes-core, in the workspace manifests or in any path that is not plain documentation tests all three.
# Exit code: 0 green; 1 the first step that failed (named on screen); 2 bad arguments.
# Saved as UTF-8 with BOM: without it Windows PowerShell 5.1 reads the Spanish messages as ANSI.

param(
    [switch]$Completo,
    [string[]]$Crates = @(),
    [string]$Base = "main"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$workspaceCrates = @("redes-core", "redes-cli", "redes-app")
$architectureGuards = @("facade_only", "module_layers", "io_ports", "function_length", "family_keys",
    "codes_in_their_table", "facade_reexports_used")
$clippyBaselineFile = Join-Path $root "tools/fabrica/clippy-all.baseline"
$documentsBaselineFile = Join-Path $root "tools/fabrica/documentos.baseline"
# Paths that never reach a compiled crate or a test fixture.
$documentationOnly = @('\.md$', '^docs/', '^tools/fabrica/', '^\.githooks/', '^\.github/', '^\.archify/',
    '^scripts/check\.ps1$', '^\.gitignore$', '^LICENSE')

# One build at a time on the dev machine (two gave OOM, AGENTS.md); the CI runner keeps its default.
if (-not $env:CI -and -not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = "2" }
if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = "1" }
$env:PYTHONIOENCODING = "utf-8"
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { $null = $_ }

$started = Get-Date
$timings = [System.Collections.Generic.List[string]]::new()

function Stop-Check([string]$step, [string]$why) {
    Write-Host ""
    Write-Host "check: FALLÓ el paso «$step»: $why" -ForegroundColor Red
    Write-Host ("check: {0:N1} min hasta el fallo" -f ((Get-Date) - $started).TotalMinutes)
    exit 1
}

function Invoke-Step([string]$name, [scriptblock]$body) {
    Write-Host ""
    Write-Host "== $name" -ForegroundColor Cyan
    $stepStart = Get-Date
    & $body
    $code = $LASTEXITCODE
    $seconds = ((Get-Date) - $stepStart).TotalSeconds
    $timings.Add(("{0,7:N0} s  {1}" -f $seconds, $name))
    if ($code -ne 0) { Stop-Check $name "salió con $code" }
}

function Get-ChangedPaths {
    $paths = @()
    $paths += git -c core.quotepath=off diff --name-only "$Base...HEAD"
    if ($LASTEXITCODE -ne 0) { Stop-Check "crates tocados" "git no encuentra la rama base '$Base'" }
    $paths += git -c core.quotepath=off diff --name-only HEAD
    $paths += git -c core.quotepath=off ls-files --others --exclude-standard
    return @($paths | Where-Object { $_ } | Sort-Object -Unique)
}

function Test-DocumentationOnly([string]$path) {
    foreach ($pattern in $documentationOnly) { if ($path -match $pattern) { return $true } }
    return $false
}

function Get-TouchedCrates {
    $touched = [System.Collections.Generic.HashSet[string]]::new()
    foreach ($path in Get-ChangedPaths) {
        if ($path -match '^crates/([^/]+)/') {
            [void]$touched.Add($Matches[1])
        } elseif (-not (Test-DocumentationOnly $path)) {
            Write-Host "  $path no es documentación: cuenta como cambio de los tres crates"
            return $workspaceCrates
        }
    }
    if ($touched.Contains("redes-core")) { return $workspaceCrates }
    return @($workspaceCrates | Where-Object { $touched.Contains($_) })
}

function Get-PackageArgs([string[]]$names) {
    return @($names | ForEach-Object { "-p"; $_ })
}

function Get-DocumentProblems([string]$command) {
    $lines = @(python tools/fabrica/documentos.py $command)
    $code = $LASTEXITCODE
    if ($code -ge 2) { Stop-Check "documentos.py $command" "error de uso o de lectura (salida $code)" }
    return @($lines | Where-Object { $_ -and $_ -notmatch '^\d+ problema\(s\)$' -and $_ -ne "documentos en orden" } |
        ForEach-Object { "${command}: $_" })
}

# documentos.baseline lists the problems the repo had when the gate was installed (2026-12-14):
# they are tolerated, anything new fails, and a listed problem that is gone is reported for pruning.
function Invoke-DocumentLints {
    $baseline = @()
    if (Test-Path $documentsBaselineFile) {
        $baseline = @(Get-Content -LiteralPath $documentsBaselineFile -Encoding UTF8 |
            Where-Object { $_ -and -not $_.StartsWith("#") })
    }
    $problems = @()
    foreach ($command in @("agents", "huerfanos", "mediciones")) { $problems += Get-DocumentProblems $command }
    $new = @($problems | Where-Object { $baseline -notcontains $_ })
    $gone = @($baseline | Where-Object { $problems -notcontains $_ })
    Write-Host ("  {0} problema(s), {1} en la línea base" -f $problems.Count, ($problems.Count - $new.Count))
    foreach ($line in $gone) { Write-Host "  resuelto, bórralo de tools/fabrica/documentos.baseline: $line" -ForegroundColor Yellow }
    foreach ($line in $new) { Write-Host "  NUEVO: $line" -ForegroundColor Red }
    $global:LASTEXITCODE = if ($new.Count) { 1 } else { 0 }
}

function Invoke-FindingsLint {
    python tools/fabrica/hallazgos.py validar docs/fabrica/hallazgos.jsonl docs/fabrica/clases.md
}

function Invoke-Fmt {
    cargo fmt -p redes-core -p redes-cli -p redes-app --check
}

# `-W clippy::all` is clippy's default level made explicit; the same arguments in both modes keep
# clippy's cache valid between them. JSON lets the full check count the warnings.
# The swallowed-error lints (rule `error-tragado`, docs/fabrica/determinismo.md) ride in the same run
# and are counted apart, against their own baseline.
$swallowedErrorLints = @("clippy::let_underscore_must_use", "clippy::unused_result_ok", "clippy::map_err_ignore")
$swallowedErrorsBaselineFile = Join-Path $root "tools/fabrica/error-tragado.baseline"
$clippyLintArgs = @("--", "-W", "clippy::all", "-D", "clippy::correctness") +
    @($swallowedErrorLints | ForEach-Object { "-W"; $_ })

function Read-CompilerMessages([string[]]$cargoArgs) {
    return @(& cargo @cargoArgs | ForEach-Object {
            if ($_ -like '{"reason":"compiler-message"*') { $_ | ConvertFrom-Json } })
}

# Production code only (cargo's default targets, lib and bins: the same targets were just checked with the same arguments,
# so cargo replays them from its cache): a test may drop the result of its own cleanup.
function Test-SwallowedErrors([string[]]$names) {
    $records = Read-CompilerMessages (@("clippy") + (Get-PackageArgs $names) + @("--message-format=json") + $clippyLintArgs)
    if ($LASTEXITCODE -ne 0) { Write-Host "  clippy de producción salió con $LASTEXITCODE" -ForegroundColor Red; return }
    $counts = @{}
    $records | Where-Object { $swallowedErrorLints -contains $_.message.code.code } | ForEach-Object {
        $span = @($_.message.spans | Where-Object { $_.is_primary })[0]
        # package_id: `path+file:///…/crates/redes-app#0.1.0`, or `…/dir#name@0.1.0` when they differ.
        $package = if ($_.package_id -match '/([^/#]+)#(?:([^@]+)@)?') { if ($Matches[2]) { $Matches[2] } else { $Matches[1] } } else { ($_.package_id -split ' ')[0] }
        "{0} {1}|{2}|{3}|{4}" -f $package, $_.message.code.code, ("$($span.file_name)" -replace "\\", "/"), $span.line_start, $span.column_start
    } | Sort-Object -Unique | ForEach-Object {
        $key = ($_ -split "\|")[0]
        $counts[$key] = 1 + $(if ($counts.ContainsKey($key)) { $counts[$key] } else { 0 })
    }
    $baseline = @{}
    Get-Content -LiteralPath $swallowedErrorsBaselineFile -Encoding UTF8 | Where-Object { $_ -match '^(\S+ \S+) (\d+)$' } |
        ForEach-Object { $baseline[$Matches[1]] = [int]$Matches[2] }
    $failed = $false
    foreach ($name in $names) {
        foreach ($lint in $swallowedErrorLints) {
            $key = "$name $lint"
            $now = if ($counts.ContainsKey($key)) { $counts[$key] } else { 0 }
            $allowed = if ($baseline.ContainsKey($key)) { $baseline[$key] } else { 0 }
            if ($now -gt $allowed) {
                Write-Host "  $key subió de $allowed a ${now}: trata el error o propágalo con contexto (RedesError::io_at, map_err con la causa); si descartarlo es lo correcto, dilo con #[expect($lint, reason = ""por qué se descarta"")]" -ForegroundColor Red
                $failed = $true
            } elseif ($now -lt $allowed) {
                Write-Host "  $key bajó de $allowed a ${now}: baja el número en tools/fabrica/error-tragado.baseline" -ForegroundColor Yellow
            }
        }
    }
    $global:LASTEXITCODE = if ($failed) { 1 } else { 0 }
}

function Invoke-Clippy([string[]]$names, [switch]$CountWarnings) {
    $records = Read-CompilerMessages (@("clippy") + (Get-PackageArgs $names) + @("--all-targets", "--message-format=json") + $clippyLintArgs)
    $code = $LASTEXITCODE
    $messages = @($records | ForEach-Object { $_.message } | Where-Object { $swallowedErrorLints -notcontains $_.code.code })
    $errors = @($messages | Where-Object { $_.level -eq "error" })
    foreach ($e in $errors) { Write-Host $e.rendered }
    if ($code -eq 0) {
        Test-SwallowedErrors $names
        if ($LASTEXITCODE -ne 0) { return }
    }
    # Counted once per span (lib and test targets repeat them) and only in crates/: vendor/rune is a
    # path dependency, so cargo reports its warnings too, but it is not edited here.
    $warnings = @($messages | Where-Object { $_.level -eq "warning" } | ForEach-Object {
            $span = @($_.spans | Where-Object { $_.is_primary })[0]
            "{0}|{1}|{2}|{3}|{4}" -f $_.code.code, ("$($span.file_name)" -replace "\\", "/"), $span.line_start, $span.column_start, $_.message
        } | Where-Object { ($_ -split "\|")[1] -like "crates/*" } | Sort-Object -Unique)
    Write-Host ("  {0} aviso(s) distintos en crates/, {1} error(es)" -f $warnings.Count, $errors.Count)
    if ($code -ne 0 -or -not $CountWarnings) { $global:LASTEXITCODE = $code; return }
    $baseline = [int](Get-Content -LiteralPath $clippyBaselineFile | Where-Object { $_ -match '^\d+$' } | Select-Object -First 1)
    if ($warnings.Count -gt $baseline) {
        Write-Host "  clippy::all subió de $baseline a $($warnings.Count) avisos (tools/fabrica/clippy-all.baseline)" -ForegroundColor Red
        $global:LASTEXITCODE = 1; return
    }
    if ($warnings.Count -lt $baseline) {
        Write-Host "  clippy::all bajó de $baseline a $($warnings.Count): baja el número en tools/fabrica/clippy-all.baseline" -ForegroundColor Yellow
    }
    $global:LASTEXITCODE = 0
}

# Tests run with cargo-nextest: every binary in parallel, one process per test. nextest does not run
# doc-tests, so -WithDocTests adds `cargo test --doc` for redes-core, the only crate with a library.
# Without nextest the same selection runs with `cargo test`, which already includes the doc-tests.
$script:nextestFound = $null
function Test-Nextest {
    if ($null -eq $script:nextestFound) {
        $script:nextestFound = [bool](Get-Command cargo-nextest -ErrorAction SilentlyContinue)
        if (-not $script:nextestFound) {
            Write-Host "  aviso: cargo-nextest no está instalado (cargo install cargo-nextest --locked); las pruebas corren con cargo test, más lento" -ForegroundColor Yellow
        }
    }
    return $script:nextestFound
}

# Left out of the quick check, run by `check -Completo` (debug and the release bench step) and the CI
# (docs/fabrica/determinismo.md, "Compuerta"): the 20k bent-links GPU bench takes about five minutes
# in debug, where it only checks the GPU budget (compilación en tandas, ticket 02).
$quickCheckSkips = @("banco_20k_tramos_quebrados_caben_en_la_gpu")

function Invoke-Tests([string[]]$selection, [string[]]$filters = @(), [switch]$WithDocTests, [switch]$Quick) {
    $skips = @(if ($Quick) { $quickCheckSkips })
    if (-not (Test-Nextest)) {
        $libtestArgs = @($filters) + @($skips | ForEach-Object { "--skip"; $_ })
        $libtestFilters = @(if ($libtestArgs.Count) { @("--") + $libtestArgs })
        cargo test @selection @libtestFilters
        return
    }
    $skipExpression = @(if ($skips.Count) { "-E"; "not (" + (($skips | ForEach-Object { "test(=$_)" }) -join " | ") + ")" })
    # A guard selected by name that matches no test is a broken guard, not a green one.
    cargo nextest run @selection --no-tests=fail @skipExpression @filters
    if ($LASTEXITCODE -ne 0 -or -not $WithDocTests) { return }
    if (($selection -contains "--workspace") -or ($selection -contains "redes-core")) {
        cargo test -p redes-core --doc
    }
}

function Invoke-ArchitectureGuards {
    $guardArgs = @("-p", "redes-core") + @($architectureGuards | ForEach-Object { "--test"; $_ })
    Invoke-Tests $guardArgs
    if ($LASTEXITCODE -ne 0) { return }
    Invoke-Tests @("-p", "redes-cli", "--test", "canal")
}

# The PARIDAD guard (docs/fabrica/determinismo.md) lives in redes-app's tests but reads the CLI's
# `redes esquema` and the decisions of docs/22 and docs/25: a change in any of them runs it, even
# when redes-app itself is not tested.
function Test-ParityInputsChanged([string[]]$names) {
    if ($names -contains "redes-cli") { return $true }
    return [bool](Get-ChangedPaths | Where-Object { $_ -match '^docs/(22|25)-' })
}

# The app's tests that run the CLI (the PARIDAD guard, the card and the readings compared with the
# window, cli_equals_app) take the first redes.exe above their own binary: built here first, or they
# would judge the binary another branch left (revisar, ronda 1, B2).
$cliReadingAppTests = @("paridad::", "card_parity", "cli_reads_as_app", "cli_equals_app")

function Invoke-CliBuild {
    cargo build -p redes-cli
}

function Invoke-QuickCheck {
    Invoke-Step "formato" { Invoke-Fmt }
    Invoke-Step "documentos (agents, huerfanos, mediciones)" { Invoke-DocumentLints }
    Invoke-Step "registro de hallazgos" { Invoke-FindingsLint }
    $names = @(if ($Crates.Count) { $Crates } else { Get-TouchedCrates })
    foreach ($name in $names) {
        if ($workspaceCrates -notcontains $name) { Write-Host "-Crates admite: $($workspaceCrates -join ', ')" -ForegroundColor Red; exit 2 }
    }
    Write-Host ""
    Write-Host ("check: crates tocados respecto de {0}: {1}" -f $Base, $(if ($names.Count) { $names -join ", " } else { "ninguno" }))
    if ($names.Count) {
        Invoke-Step "clippy ($($names -join ', '))" { Invoke-Clippy $names }
    }
    # The guards live in redes-core and redes-cli tests: they already ran if both crates were tested.
    $guardsCovered = ($names -contains "redes-core") -and ($names -contains "redes-cli")
    if (-not $guardsCovered) {
        Invoke-Step "guardias de arquitectura" { Invoke-ArchitectureGuards }
    }
    $parityOnly = $names -notcontains "redes-app" -and (Test-ParityInputsChanged $names)
    if ($names -contains "redes-app" -or $names -contains "redes-cli" -or $parityOnly) {
        Invoke-Step "binario redes (lo corren las pruebas de la app)" { Invoke-CliBuild }
    }
    if ($names.Count) {
        Invoke-Step "pruebas ($($names -join ', '))" { Invoke-Tests (Get-PackageArgs $names) -WithDocTests -Quick }
    }
    if ($parityOnly) {
        Invoke-Step "guardia PARIDAD" { Invoke-Tests @("-p", "redes-app") $cliReadingAppTests }
    }
}

function Invoke-FullCheck {
    Invoke-Step "formato" { Invoke-Fmt }
    Invoke-Step "documentos (agents, huerfanos, mediciones)" { Invoke-DocumentLints }
    Invoke-Step "registro de hallazgos" { Invoke-FindingsLint }
    Invoke-Step "clippy (tres crates, línea base de clippy::all)" { Invoke-Clippy $workspaceCrates -CountWarnings }
    Invoke-Step "clippy del núcleo sin demos" { cargo clippy -p redes-core --lib -- -D clippy::correctness }
    Invoke-Step "binario redes (lo corren las pruebas de la app)" { Invoke-CliBuild }
    Invoke-Step "pruebas (workspace)" { Invoke-Tests @("--workspace") -WithDocTests }
    Invoke-Step "release" { cargo build --release -p redes-app -p redes-cli }
    Invoke-Step "capa oficial (estricta)" { & ./target/release/redes.exe biblioteca validar --capa biblioteca-oficial --estricto }
    Invoke-Step "banco (20k tramos, release)" { cargo test --release -p redes-core --test banco -- --nocapture }
    Invoke-Step "lecturas de punta a punta (CA-29, 20k tramos, release)" { cargo test --release -p redes-cli --test banco_lectura -- --ignored --nocapture }
}

if ($Completo) { Invoke-FullCheck } else { Invoke-QuickCheck }

Write-Host ""
foreach ($line in $timings) { Write-Host $line }
Write-Host ("check{0}: VERDE en {1:N1} min" -f $(if ($Completo) { " -Completo" } else { "" }), ((Get-Date) - $started).TotalMinutes) -ForegroundColor Green
exit 0
