# Feature: fijar-elemento (docs/02 §8, D136, F25-06). VL-111 y VL-112 fijadas en
# oficial/valvulas/valvula-bridada@1.0 (la capa oficial del repo, copiada a una carpeta temporal);
# publicar @1.1 no cambia la lista de materiales (CA-03); `biblioteca fijar` pasa VL-111 a @1.1 con
# su huella en el sobre y una entrada del journal (CA-01); esa entrada, copiada a un lote, fija lo
# mismo en otro proyecto (CA-04, CA-05); y con @1.0 alterada en la capa y reindexada, abrir avisa
# W_ELEMENTO_ALTERADO por VL-112 y cuenta igual (CA-10). La prueba de feature es
# crates/redes-cli/tests/fijar_elemento.rs::feature_fijar_elemento_a_new_version_is_pinned_by_hand_journalled_and_an_altered_one_warns.
# Las capturas de la app (CA-02, CA-16: selector «Elemento», tras Ctrl Z) son las del ticket 05.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Hide
Type `$exe = [regex]::Match("$function:redes", "'(.+)'").Groups[1].Value; $raiz = Split-Path (Split-Path (Split-Path $exe)); $v = 'oficial\valvulas\valvula-bridada'`
Enter
Type `New-Item -ItemType Directory $v, empresa, usuario -Force | Out-Null; Copy-Item "$raiz\biblioteca-oficial\valvulas\valvula-bridada\1.0" "$v\1.0" -Recurse; $env:REDES_BIBLIOTECA_OFICIAL = "$PWD\oficial"; $env:REDES_BIBLIOTECA = "$PWD\empresa"; $env:REDES_BIBLIOTECA_USUARIO = "$PWD\usuario"`
Enter
Type `function Write-Json($o, $f) { [IO.File]::WriteAllText("$PWD\$f", ($o | ConvertTo-Json -Depth 12)) }; function Edit-Manifiesto($ver, $de, $a) { $m = "$PWD\$v\$ver\elemento.json"; [IO.File]::WriteAllText($m, ([IO.File]::ReadAllText($m) -replace $de, $a)) }`
Enter
Type `function Publicar($de, $a) { Copy-Item "$v\$de" "$v\$a" -Recurse; Edit-Manifiesto $a ('"version": "{0}"' -f $de) ('"version": "{0}"' -f $a) }; function Alterar($ver) { Edit-Manifiesto $ver '"autor": "Redes"' '"autor": "otro autor"' }`
Enter
Type `function Datos($sobre) { ($sobre | ConvertFrom-Json).data | ConvertTo-Json -Depth 40 -Compress }; function Valvulas($p) { (Get-Content $p -Raw -Encoding UTF8 | ConvertFrom-Json).nodes | ? code -like 'VL-*' | % { '{0}  {1}' -f $_.code, $_.elemento.referencia } }`
Enter
Type `function Camara($c, $e) { @{ tipo = 'nodo'; codigo = $c; familia = 'agua.camara'; e = $e; n = 9796000.0; cota = 2499.0 } }; function Valvula($c, $e) { @{ tipo = 'nodo'; codigo = $c; familia = 'agua.valvula'; e = $e; n = 9796000.0; cota_eje = 2500.0; attrs = @{ diametro_nominal = 150 }; elemento = @{ ref = 'oficial/valvulas/valvula-bridada@1.0'; fuente = 'Civil 3D, parte VC-150' } } }`
Enter
Type `function Tubo($c, $a, $b, $ea, $eb) { @{ tipo = 'arco'; codigo = $c; familia = 'agua.tuberia'; desde = $a; hasta = $b; diametro_mm = 150; referencia_z = 'eje'; vertices = @(@($ea, 9796000.0, 2500.0), @($eb, 9796000.0, 2500.0)) } }`
Enter
Type `$objetos = @((Camara 'CA-1' 759990.0), (Valvula 'VL-111' 760000.0), (Valvula 'VL-112' 760010.0), (Camara 'CA-2' 760020.0), (Tubo 'TB-1' 'CA-1' 'VL-111' 759990.0 760000.0), (Tubo 'TB-2' 'VL-111' 'VL-112' 760000.0 760010.0), (Tubo 'TB-3' 'VL-112' 'CA-2' 760010.0 760020.0))`
Enter
Type `Write-Json @{ schema = 'redes.plan/1'; proyecto = @{ nombre = 'Valvulas'; crs = 'EPSG:32717'; fuente_app = 'Civil 3D' }; objetos = $objetos } plan.json; redes biblioteca validar --capa "$PWD\oficial" --indexar --quiet`
Enter
Type `foreach ($p in 'red', 'otra') { redes proyecto nuevo --nombre Valvulas --crs EPSG:32717 --salida "$p.redes" --quiet; redes -p "$p.redes" importar plan --archivo plan.json --quiet }; Clear-Host`
Enter
Sleep 2s
Show
Type "# VL-111 y VL-112 fijadas en @1.0; la lista de materiales de hoy"
Enter
Type "Valvulas red.redes; $antes = redes -p red.redes cantidades --grupo despiece"
Enter
Sleep 4s
Type "# Se publica @1.1 en la capa oficial y no se fija: nada cambia"
Enter
Type `Publicar '1.0' '1.1'; redes biblioteca validar --capa "$PWD\oficial" --indexar --quiet; (redes biblioteca lista --versiones | ConvertFrom-Json).data.elementos | Format-Table referencia, huella`
Enter
Sleep 5s
Type "Valvulas red.redes; (Datos $antes) -eq (Datos (redes -p red.redes cantidades --grupo despiece))"
Enter
Sleep 4s
Type "# Fijar a mano: VL-111 pasa a @1.1"
Enter
Type "(redes -p red.redes biblioteca fijar --elemento oficial/valvulas/valvula-bridada@1.1 --codigo VL-111 | ConvertFrom-Json).data | Format-List"
Enter
Sleep 6s
Type "Valvulas red.redes; $entrada = (Get-Content red.redes -Raw -Encoding UTF8 | ConvertFrom-Json).journal[-1].comando; $entrada | Format-List"
Enter
Sleep 6s
Type "# La entrada del journal, copiada a un lote, fija lo mismo en otro proyecto"
Enter
Type "Write-Json @{ schema = 'redes.comandos/1'; comandos = @($entrada) } lote.json; (redes -p otra.redes aplicar --comandos lote.json | ConvertFrom-Json).ok; Valvulas otra.redes"
Enter
Sleep 5s
Type "# Alguien altera @1.0 en la capa y la reindexa; VL-112 sigue en @1.0"
Enter
Type `$previo = redes -p red.redes cantidades --grupo despiece; Alterar '1.0'; redes biblioteca validar --capa "$PWD\oficial" --indexar --quiet`
Enter
Sleep 3s
Type "$sobre = redes -p red.redes cantidades --grupo despiece; ($sobre | ConvertFrom-Json).diagnostics | ? code -eq W_ELEMENTO_ALTERADO | Format-List code, message"
Enter
Sleep 7s
Type "# El proyecto sigue con su copia: cuenta lo mismo"
Enter
Type "(Datos $previo) -eq (Datos $sobre)"
Enter
Sleep 4s
