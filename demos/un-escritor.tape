# Feature: un-escritor (docs/02 §12.1, D147, C4). Dos órdenes a la vez sobre el mismo .redes se siguen
# una a otra y ninguna pierde lo que guardó la otra (CA-01); dos importaciones a la vez dejan las dos
# piezas en el manifiesto (CA-11). La prueba de feature es
# crates/redes-cli/tests/un_escritor.rs::feature_un_escritor_two_writers_at_once_lose_nothing.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Hide
Type `$exe = [regex]::Match("$function:redes", "'(.+)'").Groups[1].Value; $raiz = Split-Path (Split-Path (Split-Path $exe))`
Enter
Type `Copy-Item "$raiz\biblioteca-oficial\accesorios\codo\1.0\modelo.glb" codo.glb; Copy-Item "$raiz\biblioteca-oficial\accesorios\tee\1.0\modelo.glb" tee.glb; Clear-Host`
Enter
Sleep 500ms
Show
Type "redes proyecto demo --salida p.redes --quiet; $r0 = (Get-Content p.redes | ConvertFrom-Json).revision; $r0"
Enter
Sleep 3s
Type `$c = (Get-Content p.redes | ConvertFrom-Json).nodes[0..1].code; 0,1 | % { @{ schema = 'redes.comandos/1'; comandos = @(@{ op = 'observar'; codigo = $c[$_]; texto = "observado por la orden $_" }) } | ConvertTo-Json -Depth 5 | Set-Content "lote-$_.json" }`
Enter
Sleep 2s
Type `$ordenes = 0,1 | % { Start-Process $exe "-p p.redes aplicar --comandos lote-$_.json" -NoNewWindow -PassThru -RedirectStandardOutput "sobre-$_.json" }; $ordenes | Wait-Process`
Enter
Sleep 4s
Type `0,1 | % { (Get-Content "sobre-$_.json" | ConvertFrom-Json).ok }`
Enter
Sleep 2s
Type "redes -p p.redes objeto lista --estado observado --pretty | Select-Object -First 30"
Enter
Sleep 5s
Type "(Get-Content p.redes | ConvertFrom-Json).revision - $r0"
Enter
Sleep 3s
Type `$ordenes = 'codo','tee' | % { Start-Process $exe "biblioteca importar --glb $_.glb --familia agua.valvula" -NoNewWindow -PassThru -RedirectStandardOutput "importar-$_.json" }; $ordenes | Wait-Process`
Enter
Sleep 4s
Type "(Get-Content biblioteca.json | ConvertFrom-Json).piezas.id"
Enter
Sleep 4s
