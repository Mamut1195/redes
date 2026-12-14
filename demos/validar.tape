# Feature: validar (docs/02 §6). Crea La Esperanza y la valida: un informe con hallazgos, ok:true.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Type "redes proyecto demo --salida la-esperanza.redes --quiet"
Enter
Sleep 2s
Type "redes -p la-esperanza.redes validar --pretty | Select-Object -First 40"
Enter
Sleep 4s
Type "$r = redes -p la-esperanza.redes validar | ConvertFrom-Json; $r.ok; $LASTEXITCODE"
Enter
Sleep 3s
Type "redes -p la-esperanza.redes validar --solo recubrimiento --pretty | Select-Object -First 25"
Enter
Sleep 4s
