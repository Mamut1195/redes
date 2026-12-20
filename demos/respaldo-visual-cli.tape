# Feature: respaldo-visual, la parte de la CLI (CA-10, D150; docs/02 §6). Sobre la cadena sin hornear
# de `redes proyecto cadena`, `validar --solo cambio_direccion` da el aviso de VL-108, una válvula en
# un quiebre sin codo: el giro medido, el umbral de 0,5° con su fuente (referencia de Redes, no norma)
# y el mensaje que dice que la válvula es recta, que el diseño no trae codo y que no se corrige; ningún
# `no_evaluable` cae sobre una válvula; `ok:true`. La nota de dibujo del inspector sale igual por
# `objeto ver` (CA-13). El video de la app es `demos/respaldo-visual.app.json`. La prueba de feature es
# crates/redes-app/src/versioned_scripts.rs::feature_respaldo_visual_the_unbaked_chain_is_drawn_for_review.
# Solo los pasos: scripts/demo.ps1 pone Output, Set Shell, el tamaño y la función `redes`.

Hide
Type `redes proyecto cadena --salida cadena.redes --quiet; $env:REDES_PROJECT = "$PWD\cadena.redes"; Clear-Host`
Enter
Sleep 3s
Show
Type "# La cadena sin hornear: los giros que juzga cambio_direccion"
Enter
Type "$v = (redes validar --solo cambio_direccion | ConvertFrom-Json).data; $v.resumen | Format-List"
Enter
Sleep 5s
Hide
Type "Clear-Host"
Enter
Show
Type "# VL-108: una válvula en un quiebre sin codo es aviso (D150), no «no evaluable»"
Enter
Type "$v.hallazgos | ? { $_.objetos[0] -eq 'VL-108' } | Format-List severidad, objetos, medido, umbral, unidad, fuente_umbral, mensaje"
Enter
Sleep 9s
Type "# Ningún no_evaluable tiene una válvula como primer objeto"
Enter
Type "@($v.hallazgos | ? { $_.severidad -eq 'no_evaluable' -and $_.objetos[0] -like 'VL-*' }).Count"
Enter
Sleep 4s
Hide
Type "Clear-Host"
Enter
Show
Type "# La misma nota de dibujo que el inspector de la app"
Enter
Type "((redes objeto ver --codigo VL-108 | ConvertFrom-Json).data.secciones | ? clave -eq dibujo).filas.texto"
Enter
Sleep 7s
