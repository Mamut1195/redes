# Feature: paridad-cli-app (docs/02 §12.1, D154, ROADMAP 15). Sobre una copia de la cadena demo
# versionada, con VL-111 fijada en oficial/valvulas/valvula-bridada@1.0 (la capa oficial del repo),
# la CLI lee lo que muestra la ventana: las válvulas de agua del árbol (CA-18), la ficha de TB-112
# con Desde y Hasta (CA-01) y la de VL-111 con su elemento y la discrepancia del apoyo (CA-04,
# CA-05), el aspecto del terreno y las curvas encendidas por el canal (CA-15, CA-16), el historial
# de VL-111 y el comando del journal (CA-12, CA-13), el colector por PZ-304 (CA-20) y el rescate que
# dejó una ventana cerrada sin guardar (CA-21), sin tocarlo. La prueba de feature es
# crates/redes-cli/tests/paridad_cli_app.rs::feature_paridad_cli_app_the_cli_reads_what_the_window_shows.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Hide
Type `$exe = [regex]::Match("$function:redes", "'(.+)'").Groups[1].Value; $raiz = Split-Path (Split-Path (Split-Path $exe))`
Enter
Type `Get-ChildItem "$raiz\demo" -File | ? { ($_.Name -like 'cadena-completa.*' -and $_.Name -notlike '*.cerrojo') -or $_.Name -eq 'biblioteca.json' } | Copy-Item -Destination $PWD; Copy-Item "$raiz\demo\biblioteca", "$raiz\demo\catalogos" $PWD -Recurse`
Enter
Type `$env:REDES_BIBLIOTECA_OFICIAL = "$raiz\biblioteca-oficial"; $env:REDES_BIBLIOTECA = "$PWD\empresa"; $env:REDES_BIBLIOTECA_USUARIO = "$PWD\usuario"; $env:REDES_PROJECT = "$PWD\cadena-completa.redes"`
Enter
Type `redes biblioteca fijar --elemento oficial/valvulas/valvula-bridada@1.0 --codigo VL-111 --quiet; Clear-Host`
Enter
Sleep 3s
Show
Type "# Las válvulas de la red de agua, como el árbol y la búsqueda «vl»"
Enter
Type "$l = (redes objeto lista --red agua --codigo-prefijo vl | ConvertFrom-Json).data; 'total: ' + $l.total; $l.items | Format-Wide codigo -Column 8"
Enter
Sleep 4s
Type "# TB-112: qué une (Desde y Hasta del inspector)"
Enter
Type "(redes objeto ver --codigo TB-112 | ConvertFrom-Json).data | Format-List codigo, tipo, familia, red, desde, hasta"
Enter
Sleep 5s
Hide
Type "Clear-Host"
Enter
Show
Type "# VL-111: su elemento fijado y sus notas de dibujo, con la discrepancia del apoyo (no se corrige)"
Enter
Type "$v = (redes objeto ver --codigo VL-111 | ConvertFrom-Json).data; $v.elemento | Format-List referencia, nombre, licencia"
Enter
Sleep 4s
Type "($v.secciones | ? clave -eq dibujo).filas | Format-List texto, valor, unidad, fuente"
Enter
Sleep 8s
Hide
Type "Clear-Host"
Enter
Show
Type "# El aspecto del terreno: leerlo (las curvas están apagadas)"
Enter
Type "$a = (redes terreno aspecto | ConvertFrom-Json).data; $a.aspecto.curvas | Format-List; $a.densidad | Format-List"
Enter
Sleep 5s
Type "# Encender las curvas: un solo aspecto_terreno por el canal, que cambia solo eso"
Enter
Type "(redes terreno aspecto --curvas si | ConvertFrom-Json).data | Format-List cambiado, guardado; (redes terreno aspecto | ConvertFrom-Json).data.aspecto.curvas.visibles"
Enter
Sleep 5s
Hide
Type "Clear-Host"
Enter
Show
Type "# El historial de VL-111, el mismo del inspector, y los últimos comandos del journal"
Enter
Type "(redes proyecto historial --codigo VL-111 | ConvertFrom-Json).data.entradas | Format-Table revision, cuando, op -AutoSize"
Enter
Sleep 4s
Type "(redes proyecto historial --limite 2 | ConvertFrom-Json).data.entradas | % { $_.comando | ConvertTo-Json -Compress -Depth 9 }"
Enter
Sleep 7s
Hide
Type "Clear-Host"
Enter
Show
Type "# El colector por PZ-304, el que dibuja la tira de perfil de la app"
Enter
Type "(redes perfil --colector PZ-304 | ConvertFrom-Json).data.perfil.tramos | Format-Table codigo, desde, hasta, dn_mm, clave_ini, clave_fin -AutoSize"
Enter
Sleep 6s
Hide
Type `$orig = [IO.File]::ReadAllBytes("$PWD\cadena-completa.redes"); $base = (Get-Content cadena-completa.redes -Raw -Encoding UTF8 | ConvertFrom-Json).revision; redes objeto observar --codigo PZ-201 --texto 'Tapa rota' --quiet; redes objeto aprobar --codigo PZ-202 --quiet`
Enter
Type `$cambiado = [IO.File]::ReadAllText("$PWD\cadena-completa.redes"); [IO.File]::WriteAllText("$PWD\cadena-completa.redes.rescate", ('{{"schema": "redes.rescate/1", "revision_base": {0}, "proyecto": {1}}}' -f $base, $cambiado)); [IO.File]::WriteAllBytes("$PWD\cadena-completa.redes", $orig)`
Enter
Type `function Huella($f) { [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes("$PWD\$f"))) }; $hr = Huella cadena-completa.redes; $hs = Huella cadena-completa.redes.rescate; Clear-Host`
Enter
Sleep 2s
Show
Type "# Una ventana se cerró sin guardar: ¿qué dejó en el rescate? La CLI lo mira sin tocarlo"
Enter
Type "$r = (redes proyecto rescate | ConvertFrom-Json).data; $r | Format-List existe, revision_base, revision_redes, recuperable, cambios"
Enter
Sleep 5s
Type "$r.diferencias.modificados | % { $o = $_; $o.cambios | % { '{0}  {1}: {2} -> {3}' -f $o.codigo, $_.campo, $_.antes, $_.despues } }"
Enter
Sleep 5s
Type "# Ni el .redes ni el rescate cambiaron"
Enter
Type "((Huella cadena-completa.redes) -eq $hr) -and ((Huella cadena-completa.redes.rescate) -eq $hs)"
Enter
Sleep 4s
