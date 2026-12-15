# Feature: contrato-dato (docs/02 §2.1, §11 y §12.3; D146, C3). Un dato del plan sin fuente rechaza el
# plan entero con E_FMT_CAMPO nombrando objeto y clave, y el proyecto no cambia (CA-01); corregido, entra
# con su unidad y su fuente (CA-06); el GeoJSON da el diametro del tanque con su unidad (CA-07); y
# exportar ifc --dry-run avisa la etapa que no puede leer (CA-09). La prueba de feature es
# crates/redes-cli/tests/contrato_dato.rs::feature_contrato_dato_no_number_enters_or_leaves_without_its_unit.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Hide
Type `$tq = @{ tipo = 'nodo'; codigo = 'TQ-1'; familia = 'agua.tanque'; e = 758010.0; n = 9797010.0; cota = 2498.4; cota_terreno = 2500.1; attrs = @{ diametro = 12000; etapa = 3.5 }; datos = @{ caudal = @{ valor = 12.5; unidad = 'L/s' } } }`
Enter
Type `function Write-Plan { @{ schema = 'redes.plan/1'; proyecto = @{ nombre = 'R'; crs = 'EPSG:32717' }; objetos = @($tq) } | ConvertTo-Json -Depth 6 | Set-Content plan.json }; Clear-Host`
Enter
Sleep 500ms
Show
Type `redes proyecto nuevo --nombre R --crs EPSG:32717 --salida p.redes --quiet; $antes = [IO.File]::ReadAllText("$PWD\p.redes")`
Enter
Sleep 2s
Type "Write-Plan; $tq.datos.caudal | ConvertTo-Json -Compress"
Enter
Sleep 3s
Type "(redes -p p.redes importar plan --archivo plan.json | ConvertFrom-Json).diagnostics | Format-List code, message; $LASTEXITCODE"
Enter
Sleep 5s
Type `[IO.File]::ReadAllText("$PWD\p.redes") -eq $antes`
Enter
Sleep 3s
Type "$tq.datos.caudal.fuente = 'WaterGEMS (red.wtg)'; Write-Plan; (redes -p p.redes importar plan --archivo plan.json | ConvertFrom-Json).ok"
Enter
Sleep 4s
Type "(Get-Content p.redes | ConvertFrom-Json).nodes[0].datos.caudal | ConvertTo-Json -Compress"
Enter
Sleep 4s
Type "redes -p p.redes exportar geojson --salida red.geojson --quiet; (Get-Content red.geojson | ConvertFrom-Json).features[0].properties.diametro | ConvertTo-Json -Compress"
Enter
Sleep 5s
Type "(redes --dry-run -p p.redes exportar ifc --salida x.ifc | ConvertFrom-Json).diagnostics | Format-List code, message"
Enter
Sleep 6s
