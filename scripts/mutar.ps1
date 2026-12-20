# Rompe el código a propósito y exige que la suite lo detecte.
#
# Uso:  powershell -NoProfile -File scripts/mutar.ps1
#       powershell -NoProfile -File scripts/mutar.ps1 -Solo etiquetas
#       powershell -NoProfile -File scripts/mutar.ps1 -Parte 2 -Partes 4
#       powershell -NoProfile -File scripts/mutar.ps1 -Comprobar   (solo mira que cada patrón aplique)
#
# -Parte/-Partes reparten la lista en trozos para el CI: con más de 400 mutaciones la pasada
# entera tarda unas 6 h en un solo runner de GitHub y choca con su límite de 360 min.
#
# Restaura siempre desde una copia de seguridad local (no depende de git), incluso si el script
# falla a mitad: una mutación nunca debe quedarse en el árbol.
# Lee y escribe en UTF-8 byte a byte (con o sin BOM, sin tocar los finales de línea), igual en
# Windows PowerShell 5.1 que en PowerShell 7: Get-Content/Set-Content sin -Encoding usan la página
# ANSI en 5.1 y un patrón con tildes o «³» no casaba. Este archivo lleva BOM por lo mismo: sin él,
# 5.1 lee sus propios patrones en ANSI.
# El patrón se busca sensible a mayúsculas y debe aparecer una sola vez; `Todas = $true` declara
# una mutación que cambia todas sus apariciones. Un mutante que no compila no cuenta como detectado.
# Salida: 1 si alguna mutación **sobrevive**, no compila o su patrón ya no aplica (o aparece más
# de una vez sin `Todas`); 2 por argumentos;
# 3 si un archivo no queda idéntico (hash) al de antes de mutarlo.

param(
    [string]$Solo = "",
    [int]$Parte = 1,
    [int]$Partes = 1,
    [switch]$Comprobar
)

if ($Partes -lt 1 -or $Parte -lt 1 -or $Parte -gt $Partes) {
    Write-Host "-Parte debe estar entre 1 y -Partes" -ForegroundColor Red
    exit 2
}

$utf8Bom = [byte[]](0xEF, 0xBB, 0xBF)
$utf8Strict = [Text.UTF8Encoding]::new($false, $true)

function Test-Utf8Bom([byte[]]$bytes) {
    return $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
}

if ($PSVersionTable.PSVersion.Major -lt 6 -and -not (Test-Utf8Bom ([IO.File]::ReadAllBytes($PSCommandPath)))) {
    # Mensaje en ASCII: sin BOM, 5.1 lo mostraria tan desfigurado como los patrones.
    Write-Host "scripts/mutar.ps1 perdio su BOM UTF-8: Windows PowerShell 5.1 leeria sus patrones en ANSI. Vuelve a guardarlo en UTF-8 con BOM o usa pwsh." -ForegroundColor Red
    exit 2
}

function Read-SourceText([string]$path) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $bom = Test-Utf8Bom $bytes
    $start = if ($bom) { 3 } else { 0 }
    return @{ Bom = $bom; Text = $utf8Strict.GetString($bytes, $start, $bytes.Length - $start) }
}

function Write-SourceText([string]$path, [string]$text, [bool]$bom) {
    $body = $utf8Strict.GetBytes($text)
    if ($bom) { $body = $utf8Bom + $body }
    [IO.File]::WriteAllBytes($path, [byte[]]$body)
}

# .NET and not Get-FileHash: launched from Git Bash, Windows PowerShell 5.1 may not load the module
# that brings Get-FileHash, the hash came back empty and the restore check passed without checking.
function Get-Sha256([string]$path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($path))) }
    finally { $sha.Dispose() }
}

# Los stderr de cargo no deben abortar el script.
$ErrorActionPreference = "Continue"
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz
# Las llamadas a [IO.File] resuelven rutas relativas contra el directorio del proceso, no el de
# Set-Location.
[Environment]::CurrentDirectory = $raiz

$mutaciones = @(
    @{
        Nombre = "recetas-sin-buscar"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = '\.filter\(\|candidate\| candidate\.is_file\(\)\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "a_recipe_is_found_by_name_in_the_recipes_folder"
        Paquete = "redes-cli"
        Destino = "hornear_paquete"
        Que = "no buscar la receta por nombre en --recetas ni junto al ejecutable (F17-10)"
    },
    @{
        Nombre = "paquete-sin-copiar"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = 'if from\.is_file\(\) && !to\.is_file\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_packaged_binary_finds_its_recipes_and_bakes_from_the_cache_without_blender"
        Paquete = "redes-cli"
        Destino = "hornear_paquete"
        Que = "no copiar al proyecto las piezas horneadas del paquete (F17-10)"
    },
    @{
        Nombre = "normales-bit-a-bit"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\(v \* NORMAL_QUANTUM\)\.round\(\) as i32 as u32'
        Reemplazo = 'v.to_bits()'
        Prueba = "the_halves_of_a_flat_quad_share_vertices"
        Que = "comparar las normales bit a bit y no compartir los vertices de un quad plano (F17-14)"
    },
    @{
        Nombre = "respaldo-distinto"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'merge_parts\(pieza_partes\(n, pipes, lod\.min\(2\)\)\)'
        Reemplazo = 'merge_parts(pieza_partes(n, pipes, lod.min(1)))'
        Prueba = "the_3d_pass_draws_the_same_fallback_pieces_as_the_painter"
        Que = "dar al pase 3D otra pieza de respaldo que al pintor (F17-14)"
    },
    @{
        Nombre = "lineas-lejanas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if r_px >= PIPE_LINE_PX && !without_data \{'
        Reemplazo = 'if true {'
        Prueba = "distant_pipes_are_lines_and_near_ones_are_not"
        Que = "no dibujar como linea los tubos lejanos en --gpu3d (F17-14)"
    },
    @{
        Nombre = "terreno-sin-malla"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = 'survey\.points\.len\(\) \+ grid\.nodes_used'
        Reemplazo = 'survey.points.len()'
        Prueba = "the_inspector_counts_the_grid_nodes_of_the_terrain"
        Paquete = "redes-core"
        Que = "contar solo los puntos levantados y no los nodos de la malla (F17-14)"
    },
    @{
        Nombre = "etiquetas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if \(r_px > 9\.0 \|\| sel \|\| filtered\)'
        Reemplazo = 'if false'
        Prueba = "las_etiquetas_aparecen_al_acercarse"
        Que = "dejar de generar etiquetas"
    },
    @{
        Nombre = "f18-21e"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let caja = e\.drawn_box\(right_edge\);'
        Reemplazo = 'let caja = [e.pos[0] - e.width_px() * 0.5, e.pos[1] - 10.0, e.pos[0] + e.width_px() * 0.5, e.pos[1] + 10.0];'
        Prueba = "labels_are_spread_with_the_box_they_are_drawn_in"
        Que = "repartir las etiquetas con una caja centrada y no con la que se dibuja (F18-21e)"
    },
    @{
        Nombre = "f18-21e"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\.any\(\|\(other, m\)\| other != index && boxes_overlap\(caja, \*m\)\);'
        Reemplazo = '.any(|(other, m)| other != index && boxes_overlap(caja, *m) && false);'
        Prueba = "a_label_keeps_clear_of_the_other_named_objects"
        Que = "una etiqueta tapa el punto de otro objeto nombrado (F18-21e)"
    },
    @{
        Nombre = "f18-21e"
        Archivo = "crates/redes-core/src/screen.rs"
        Patron = 'let x = if right \+ width <= right_edge \{'
        Reemplazo = 'let x = if true {'
        Prueba = "a_label_by_the_right_edge_is_spread_on_the_left"
        Que = "el nucleo no voltea la etiqueta junto al borde derecho como la ventana (F18-21e)"
    },
    @{
        Nombre = "rd-i7f"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'marks\.extend\(selected_piece_frame\(p, cam, layers, selected\)\);'
        Reemplazo = 'marks.extend(Vec::<Prim>::new());'
        Prueba = "the_selected_fitting_is_framed_apart_from_its_pipes"
        Que = "el pase 3D no enmarca la pieza seleccionada (RD-I7f)"
    },
    @{
        Nombre = "rd-i7f"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'canvas\.overlay = selected_piece_frame\(p, cam, layers, selected\);'
        Reemplazo = 'canvas.overlay = Vec::new();'
        Prueba = "the_selected_fitting_is_framed_apart_from_its_pipes"
        Que = "el pintor no enmarca la pieza seleccionada (RD-I7f)"
    },
    @{
        Nombre = "f20-07c"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'rows\.extend\(piece\.and_then\(piece_box_row\)\);'
        Reemplazo = 'rows.extend(None::<SheetRow>);'
        Prueba = "a_baked_unit_shows_its_piece_size_apart_from_its_elevations"
        Que = "el inspector no da la caja de la pieza horneada (F20-07c)"
    },
    @{
        Nombre = "f20-07c"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'let baked = piece\.extras\.contains_key\(&format!\("\{EXTRAS_PREFIX\}clave"\)\);'
        Reemplazo = 'let baked = true;'
        Prueba = "a_baked_unit_shows_its_piece_size_apart_from_its_elevations"
        Que = "una pieza propia se rotula como horneada (F20-07c)"
    },
    @{
        Nombre = "f20-07c"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'let label = if n\.cota_tapa\(\)\.is_none\(\) && n\.cota_terreno\(\)\.is_some\(\) \{'
        Reemplazo = 'let label = if false {'
        Prueba = "without_a_piece_only_the_elevations_give_a_height"
        Que = "sin tapa, la altura se rotula tapa - solera (F20-07c)"
    },
    @{
        Nombre = "f20-07c"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'if !\[l, w, h\]\.iter\(\)\.all\(\|d\| d\.is_finite\(\) && \*d > 0\.0\) \{'
        Reemplazo = 'if false {'
        Prueba = "without_a_piece_only_the_elevations_give_a_height"
        Que = "una pieza sin caja medida da una caja de ceros (F20-07c)"
    },
    @{
        Nombre = "corte-tubos"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \(trozos, arista\) = cut_or_whole\(cx\.section\.as_ref\(\), verts\);'
        Reemplazo = 'let (trozos, arista) = cut_or_whole(None, verts);'
        Todas = $true
        Prueba = "el_corte_secciona_las_tuberias"
        Que = "dejar de seccionar las tuberias en el corte"
    },
    @{
        Nombre = "corte-piezas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \(trozos, corte\) = cut_or_whole\(opts\.section\.as_ref\(\), tri_local\);'
        Reemplazo = 'let (trozos, corte) = cut_or_whole(None, tri_local);'
        Prueba = "el_corte_reduce_la_geometria_dibujada"
        Que = "dejar de cortar las piezas de los nodos (F18-04)"
    },
    @{
        Nombre = "corte-terreno"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \(kept, edge\) = cut_or_whole\(opts\.section\.as_ref\(\), piece\);'
        Reemplazo = 'let (kept, edge) = cut_or_whole(None, piece);'
        Prueba = "the_section_cuts_the_terrain_and_draws_the_ground_line"
        Que = "dejar el terreno entero y sin linea de terreno en el corte (F18-04)"
    },
    @{
        Nombre = "corte-normal"
        Archivo = "crates/redes-core/src/section_plane.rs"
        Patron = '\[sin, -cos\]'
        Reemplazo = '[sin, cos]'
        Prueba = "along_a_run_the_plane_holds_its_axis"
        Que = "girar la normal del plano de corte hacia el otro lado de la traza (F18-04)"
    },
    @{
        Nombre = "corte-arista"
        Archivo = "crates/redes-core/src/section_plane.rs"
        Patron = 'let t = \(d\[i\] / \(d\[i\] - d\[j\]\)\)\.clamp\(0\.0, 1\.0\);'
        Reemplazo = 'let t = 0.5;'
        Prueba = "a_triangle_across_the_plane_splits_in_two_with_the_edge_on_the_plane"
        Que = "poner la arista de corte a mitad de lado y no sobre el plano (F18-04)"
    },
    @{
        Nombre = "corte-traza"
        Archivo = "crates/redes-core/src/section_plane.rs"
        Patron = 'dy\.atan2\(dx\)\.to_degrees\(\)'
        Reemplazo = 'dx.atan2(dy).to_degrees()'
        Prueba = "along_a_run_the_plane_holds_its_axis"
        Que = "cortar un tramo con la traza simetrica y no a lo largo de su eje (F18-04)"
    },
    @{
        Nombre = "corte-de-frente"
        Archivo = "crates/redes-core/src/section_plane.rs"
        Patron = 'if self\.signed_distance\(\[eye\[0\], eye\[1\], 0\.0\]\) < 0\.0 \{'
        Reemplazo = 'if false {'
        Prueba = "facing_puts_the_removed_side_toward_the_eye"
        Que = "dejar la cara de corte de espaldas a la camara (F18-04)"
    },
    @{
        Nombre = "corte-azimut"
        Archivo = "crates/redes-core/src/section_plane.rs"
        Patron = 'normalized_deg\(self\.trace_deg - 90\.0\)'
        Reemplazo = 'normalized_deg(self.trace_deg + 90.0)'
        Prueba = "the_facing_azimuth_looks_straight_at_the_cut_face"
        Que = "mirar el corte desde el lado que queda (F18-04)"
    },
    @{
        Nombre = "corte-tramo-seleccionado"
        Archivo = "crates/redes-app/src/section_view.rs"
        Patron = 'return along_link\(p, link\)\.unwrap_or\(through_target\);'
        Reemplazo = 'return through_target;'
        Prueba = "the_section_follows_the_selection"
        Paquete = "redes-app"
        Que = "cortar por el objetivo y no a lo largo del tramo seleccionado (F18-04)"
    },
    @{
        Nombre = "corte-cara-a-la-camara"
        Archivo = "crates/redes-app/src/section_view.rs"
        Patron = 'self\.opts\.section = Some\(section\.facing\(\[eye\[0\], eye\[1\]\]\)\);'
        Reemplazo = 'self.opts.section = Some(section);'
        Prueba = "the_section_faces_the_camera_and_turns_and_moves"
        Paquete = "redes-app"
        Que = "activar el corte sin quitar el lado de la camara (F18-04)"
    },
    @{
        Nombre = "exageracion-siguiente"
        Archivo = "crates/redes-app/src/section_view.rs"
        Patron = '\.find\(\|&step\| step > k \+ 1e-9\)'
        Reemplazo = '.find(|&step| step >= k)'
        Prueba = "the_button_steps_through_the_exaggerations_and_back_to_one"
        Paquete = "redes-app"
        Que = "quedarse en el mismo paso de exageracion al pulsar (F18-04)"
    },
    @{
        Nombre = "exageracion-tope"
        Archivo = "crates/redes-app/src/section_view.rs"
        Patron = 'if !\(k > 0\.0 && k <= MAX_EXAGGERATION\) \{'
        Reemplazo = 'if !(k > 0.0) {'
        Prueba = "wrong_capture_options_are_clear_errors"
        Paquete = "redes-app"
        Que = "aceptar cualquier exageracion en las capturas (F18-04)"
    },
    @{
        Nombre = "terreno-plano"
        Archivo = "crates/redes-core/src/screen.rs"
        Patron = 'let depth = \(kept\.iter\(\)\.map\(\|k\| k\.1\)\.sum::<f64>\(\) / kept\.len\(\)\.max\(1\) as f64\) as f32;'
        Reemplazo = 'let depth = 0.0f32;'
        Prueba = "el_terreno_queda_ordenado_de_lejos_a_cerca"
        Que = "dejar el terreno sin orden de profundidad"
    },
    @{
        Nombre = "base-previa"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'base_previa: base,'
        Reemplazo = 'base_previa: base + 1.0,'
        Prueba = "normalizar_centra_y_apoya_la_base"
        Que = "informar una base falsa al normalizar"
    },
    @{
        Nombre = "filtro-familias"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '(?s)if !def\.can\(caps::HYDRAULIC_NODE\)\s*&& !def\.can\(caps::ATTACHABLE\)\s*&& !def\.can\(caps::REPORTABLE\)\s*&& !def\.can\(caps::STRUCTURAL\)\s*\{\s*return false;\s*\}'
        Reemplazo = 'if !def.can(caps::HYDRAULIC_NODE) && !def.can(caps::ATTACHABLE) { return false; }'
        Prueba = "el_render_dibuja_familias_no_hidraulicas"
        Que = "volver al filtro que ocultaba las familias no hidraulicas"
    },
    @{
        Nombre = "validar-contrapendiente"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'topo\.contrapendiente\.contains\(&l\.id\) \|\| b > a \+ 1e-9'
        Reemplazo = 'false'
        Destino = "validar"
        Prueba = "contrapendiente_dispara_cumple_y_no_evaluable"
        Que = "dejar de marcar la contrapendiente"
    },
    @{
        Nombre = "validar-supone-dato"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = '_ if exacto => cx\.cumple\(R\),'
        Reemplazo = '_ => cx.cumple(R),'
        Destino = "validar"
        Prueba = "recubrimiento_minimo_en_extremos"
        Que = "dar por bueno el recubrimiento cuando falta un dato (inventar)"
    },
    @{
        Nombre = "validar-recubrimiento-sin-cruces"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'samples\.extend\(crossing_samples\(p, l, i, start, end\)\);'
        Reemplazo = 'let _ = crossing_samples;'
        Destino = "validar"
        Prueba = "a_gully_narrower_than_the_step_is_read_at_its_exact_chainage"
        Que = "leer el recubrimiento solo cada 1 m, sin los cruces con las aristas del TIN (RD-I4b)"
    },
    @{
        Nombre = "terreno-cruce-sin-interpolar"
        Archivo = "crates/redes-core/src/terrain.rs"
        Patron = 'crossings\.push\(\(along, p\.z \+ \(q\.z - p\.z\) \* on_edge\)\);'
        Reemplazo = 'crossings.push((along, p.z));'
        Destino = "validar"
        Prueba = "a_gully_narrower_than_the_step_is_read_at_its_exact_chainage"
        Que = "dar al cruce la cota de un extremo de la arista y no la del punto de cruce (RD-I4b)"
    },
    @{
        Nombre = "validar-agua-arriba"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'Some\(\(h, en\)\) if h < sep_v - 1e-9'
        Reemplazo = 'Some((h, en)) if h < -1e9'
        Destino = "validar"
        Prueba = "separacion_agua_alcantarillado"
        Que = "ignorar la separacion vertical entre agua y alcantarillado"
    },
    @{
        Nombre = "validar-longitud-sin-la-de-la-skill"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'datum\(DECLARED_LENGTH_KEY\)'
        Reemplazo = 'datum("longitud_declarada")'
        Destino = "validar"
        Prueba = "the_length_the_ingestion_skill_writes_is_evaluated"
        Que = "no leer datos.longitud_origen, la longitud que escribe la skill de ingesta (F18-03b)"
    },
    @{
        Nombre = "validar-longitud-sin-la-de-la-skill-cli"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'datum\(DECLARED_LENGTH_KEY\)'
        Reemplazo = 'datum("longitud_declarada")'
        Paquete = "redes-cli"
        Destino = "validar"
        Prueba = "the_length_rule_reads_the_length_the_ingestion_skill_writes"
        Que = "con el binario: el plan de la skill deja la regla longitud sin evaluar (F18-03b)"
    },
    @{
        Nombre = "validar-longitud-atributo-primero"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'datum\(DECLARED_LENGTH_KEY\)'
        Reemplazo = 'self.num(LENGTH_KEY).map(|v| (v, "m")).or_else(|| datum(DECLARED_LENGTH_KEY))'
        Destino = "validar"
        Prueba = "the_source_length_wins_over_the_attribute"
        Que = "preferir attrs.longitud a datos.longitud_origen (F18-03b)"
    },
    @{
        Nombre = "validar-longitud-otra-unidad"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'if unit != "m" \{'
        Reemplazo = 'if false {'
        Destino = "validar"
        Prueba = "a_declared_length_in_another_unit_is_not_converted"
        Que = "comparar como metros una longitud declarada en otra unidad (F18-03b)"
    },
    @{
        Nombre = "obs-estado-derivado"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'if obs\.iter\(\)\.any\(Observacion::abierta\) \{'
        Reemplazo = 'if false {'
        Prueba = "cerrar_la_ultima_abierta_deja_pendiente"
        Que = "dejar de derivar observado de las observaciones abiertas (F13-03)"
    },
    @{
        Nombre = "acta-sin-escapar"
        Archivo = "crates/redes-core/src/acta.rs"
        Patron = "'<' => o\.push_str\(""&lt;""\),"
        Reemplazo = "'<' => o.push('<'),"
        Destino = "acta"
        Prueba = "el_html_es_autocontenido_imprimible_y_escapa_el_texto"
        Que = "volcar el texto del usuario sin escapar en el acta HTML (F13-04)"
    },
    @{
        Nombre = "acta-autor-d2"
        Archivo = "crates/redes-core/src/acta.rs"
        Patron = '\.any\(\|o\| o\.autor\.is_some\(\) \|\| o\.autor_cierre\.is_some\(\)\)'
        Reemplazo = '.any(|_| true)'
        Destino = "acta"
        Prueba = "el_csv_abre_en_excel_con_tildes_y_una_fila_por_observacion"
        Que = "sacar columnas de autor aunque no se registro (D2, F13-04)"
    },
    @{
        Nombre = "reimportar-no-reinicia"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = 'if estado == EstadoObjeto::Aprobado && !solo_procedencia \{'
        Reemplazo = 'if false {'
        Destino = "reimportar"
        Prueba = "cambiar_la_cota_de_un_tramo_aprobado_lo_devuelve_a_pendiente"
        Que = "conservar aprobado un objeto cuyo diseno cambio al reimportar (F13-06)"
    },
    @{
        Nombre = "reimportar-pierde-observaciones"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = 'n\.observaciones = viejo\.observaciones\.clone\(\);'
        Reemplazo = 'n.observaciones = Vec::new();'
        Destino = "reimportar"
        Prueba = "reimportar_la_misma_entrega_conserva_toda_la_revision"
        Que = "perder las observaciones de los nodos al reimportar (F13-06)"
    },
    @{
        Nombre = "reimportar-bajas-silenciosas"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = '\(!aceptar_bajas && !codigos\.is_empty\(\)\)'
        Reemplazo = '(false)'
        Destino = "reimportar"
        Prueba = "las_bajas_con_revision_no_se_pierden_en_silencio"
        Que = "dar de baja en silencio objetos con revision (F13-06)"
    },    @{
        Nombre = "reimportar-pierde-modelo"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = 'n\.modelo = n\.modelo\.take\(\)\.or_else\(\|\| v\.modelo\.clone\(\)\);'
        Reemplazo = 'n.modelo = n.modelo.take();'
        Destino = "reimportar"
        Prueba = "reimportar_conserva_el_modelo_de_biblioteca_de_lo_que_sigue"
        Que = "perder al reimportar la pieza horneada de un nodo que sigue (F18-10, D64)"
    },
    @{
        Nombre = "reimportar-modelo-solo-nodos"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = 'l\.modelo = l\.modelo\.take\(\)\.or_else\(\|\| v\.modelo\.clone\(\)\);'
        Reemplazo = 'l.modelo = l.modelo.take();'
        Destino = "reimportar"
        Prueba = "reimportar_conserva_el_modelo_de_biblioteca_de_lo_que_sigue"
        Que = "perder al reimportar la pieza horneada de un tramo que sigue (F18-10, D64)"
    },
    @{
        Nombre = "reimportar-modelo-de-otra-familia"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = 'p\.node_by_code\(&n\.code\)\.filter\(\|v\| v\.family == n\.family\)'
        Reemplazo = 'p.node_by_code(&n.code)'
        Destino = "reimportar"
        Prueba = "un_objeto_que_vuelve_de_otra_familia_pierde_el_modelo"
        Que = "dejar la pieza de un pozo en el objeto que vuelve como valvula (F18-10, D64)"
    },
    @{
        # Prueba de la biblioteca (src/project_io.rs): sin `Destino`, el binario lib corre primero.
        Nombre = "proyecto-acepta-version-anterior"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if schema == vigente \{'
        Reemplazo = 'if schema.starts_with("redes.project/") {'
        Prueba = "rechaza_un_esquema_anterior_sin_migrar"
        Que = "volver a abrir un .redes de otra version sin migrar (F15-01, D10)"
    },
    @{
        Nombre = "indice-adyacencia"
        Archivo = "crates/redes-core/src/model/indice.rs"
        Patron = 'if l\.to != l\.from \{'
        Reemplazo = 'if false {'
        Destino = "indices"
        Prueba = "el_indice_coincide_con_el_recorrido_lineal_tras_cualquier_secuencia"
        Que = "olvidar el nodo final al indexar los tramos de cada nodo (F14-01)"
    },
    @{
        # Regresión de rendimiento, no de resultado: `node(id)` sigue siendo correcto pero recorre
        # todos los nodos, y la escena y la ingesta se vuelven cuadráticas. Solo el banco lo ve.
        Nombre = "banco-cuadratico"
        Archivo = "crates/redes-core/src/model/indice.rs"
        Patron = 'self\.indice\(\)\.map\(\|ix\| &ix\.nodo_por_id\)'
        Reemplazo = 'None'
        Destino = "banco"
        Prueba = "banco_20k_tramos_dentro_del_umbral"
        Que = "buscar nodos por id recorriendo el proyecto: escena cuadratica (F14-10)"
    },
    @{
        # Regresión de rendimiento: `z_at` sigue acertando, pero cada celda junta miles de
        # triángulos y cada consulta los prueba todos (la rejilla fija de F21-00 era así).
        Nombre = "terreno-rejilla-gruesa"
        Archivo = "crates/redes-core/src/terrain.rs"
        Patron = 'const TRIANGLES_PER_CELL: f64 = 2\.0;'
        Reemplazo = 'const TRIANGLES_PER_CELL: f64 = 20_000.0;'
        Prueba = "a_height_query_tests_a_handful_of_triangles_whatever_the_size"
        Que = "indexar el TIN con celdas de miles de triangulos: z_at lineal en el tamano (F21-06)"
    },
    @{
        Nombre = "teselas-sin-quiebres"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = '\.chain\(&region\.constraints\)\r?\n(\s+)\.map\(\|&\[a, b\]\| Some'
        Reemplazo = '.map(|&[a, b]| Some'
        Prueba = "every_level_keeps_every_breakline_edge"
        Que = "retriangular las teselas sin fijar las lineas de quiebre: la quebrada se rellena de lejos (F21-06)"
    },
    @{
        Nombre = "teselas-borde-simplificado"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = 'if j - i == 1 \{'
        Reemplazo = 'if j - i >= 1 {'
        Prueba = "every_level_and_a_mixed_cut_join_without_cracks"
        Que = "tomar por borde de la tesela madre las aristas que comparten sus hijas: grietas y huecos (F21-06)"
    },
    @{
        Nombre = "teselas-sin-picos"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = 'if p\.z > z\(\*high\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_late_summit_and_sink_survive_every_level"
        Que = "quedarse solo con el punto mas bajo de cada celda: las cimas desaparecen de lejos (F21-06)"
    },
    @{
        Nombre = "seleccion-sin-presupuesto"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = 'if total - node\.triangle_count \+ refined > budget \{'
        Reemplazo = 'if false {'
        Prueba = "the_selection_respects_the_budget_and_the_frustum"
        Que = "refinar las teselas sin mirar el presupuesto de triangulos (F21-06)"
    },
    @{
        Nombre = "seleccion-sin-tronco"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = '\.filter\(\|c\| visible\(&self\.nodes\[\*c as usize\]\)\)'
        Reemplazo = ''
        Prueba = "the_selection_respects_the_budget_and_the_frustum"
        Que = "elegir teselas fuera del tronco de vision (F21-06)"
    },
    @{
        Nombre = "terreno-ajeno"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'if r\.declared_hash != key \{'
        Reemplazo = 'if false {'
        Prueba = "a_damaged_missing_or_foreign_terrain_file_does_not_open"
        Que = "abrir el archivo de terreno de otro proyecto sin mirar su hash (F21-06)"
    },
    @{
        Nombre = "cuenta-sin-tope"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'if n > cap as u64 \|\| n\.saturating_mul\(item_bytes\) > self\.left \{'
        Reemplazo = 'if n > cap as u64 {'
        Prueba = "a_count_larger_than_the_file_is_rejected_before_allocating"
        Que = "reservar memoria para la cuenta que dice el archivo aunque no quepa en el (F21-06)"
    },
    @{
        Nombre = "gpu3d-camara-regenera"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if self\.clave_malla != Some\(clave\) \{'
        Reemplazo = 'if true {'
        Paquete = "redes-app"
        Prueba = "mover_la_camara_en_3d_no_regenera_la_malla"
        Que = "regenerar la malla del pase 3D en cada movimiento de camara (F14-02)"
    },
    @{
        Nombre = "gpu3d-sube-cada-frame"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'upload: \(self\.generation != uploaded\)\.then'
        Reemplazo = 'upload: true.then'
        Paquete = "redes-app"
        Prueba = "a_still_scene_is_not_uploaded_again"
        Que = "volver a subir la escena en cada frame con la escena quieta (F14-03)"
    },
    @{
        Nombre = "gpu3d-tope-fijo"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'let budget = limit\.min\(api::escena::pase3d::GPU_BUDGET\);'
        Reemplazo = 'let budget = api::escena::pase3d::GPU_BUDGET;'
        Paquete = "redes-app"
        Prueba = "the_budget_respects_the_device_limit"
        Que = "ignorar max_buffer_size del dispositivo: panico con 5k pozos en una GPU de 256 MB (F14-05)"
    },
    @{
        Nombre = "escena3d-sin-compartir"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\.find\(\|c\| self\.signatures\[\*c as usize\] == self\.signature\)'
        Reemplazo = '.find(|_| false)'
        Prueba = "manholes_of_different_depth_share_prototypes"
        Que = "no compartir prototipos: cada pozo vuelve a copiar su malla (F14-05)"
    },
    @{
        Nombre = "escena3d-sin-escala-z"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'scale: \[1\.0, 1\.0, part\.scale_z\],'
        Reemplazo = 'scale: [1.0, 1.0, 1.0],'
        Prueba = "instancing_reproduces_the_exported_mesh"
        Que = "colocar el prototipo sin su escala en Z: fustes de otra altura (F14-05)"
    },
    @{
        Nombre = "escena3d-lod-fijo"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'wanted: crate::scene_lod::wanted_level\(r, detail, memory\.objects\[i\]\),'
        Reemplazo = 'wanted: LOD_FULL,'
        Prueba = "distant_objects_draw_as_boxes_and_near_ones_in_full"
        Que = "dibujar todo con el detalle completo, aunque ocupe un pixel (F14-05)"
    },
    @{
        Nombre = "escena3d-sin-recorte"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'outside\.iter\(\)\.any\(\|o\| \*o\)'
        Reemplazo = 'false'
        Prueba = "objects_outside_the_view_are_culled"
        Que = "dibujar lo que cae fuera de la camara (F14-05)"
    },
    @{
        Nombre = "escena3d-sin-tope"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'if instance_bytes \+ v \+ i > budget \{'
        Reemplazo = 'if false {'
        Prueba = "a_scene_over_budget_is_trimmed_and_warns"
        Que = "subir la escena entera aunque pase del tope de GPU, sin aviso (F14-05)"
    },
    @{
        Nombre = "glb-malla-por-nodo"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'let index = match mesh_of\.get\(&key\) \{'
        Reemplazo = 'let index = match None::<&usize> {'
        Prueba = "equal_pieces_share_one_mesh_and_keep_every_triangle"
        Que = "copiar la malla de cada pozo en el .glb en vez de compartirla (F14-05)"
    },
    @{
        Nombre = "glb-largo-truncado"
        Archivo = "crates/redes-core/src/glb.rs"
        Patron = 'u32::try_from\(total\)\.map_err\(\|_\| GlbTooLarge \{ bytes: total \}\)'
        Reemplazo = 'Ok::<u32, GlbTooLarge>(total as u32)'
        Prueba = "a_glb_over_4_gib_is_an_error"
        Que = "escribir un .glb de mas de 4 GB con el largo truncado a u32 (F14-05)"
    },
    @{
        Nombre = "cache-piezas-sin-acierto"
        Archivo = "crates/redes-core/src/mallas.rs"
        Patron = 'if let Some\(e\) = self\.mapa\.get_mut\(&clave\) \{'
        Reemplazo = 'if let Some(e) = None::<&mut Entrada> {'
        Prueba = "la_segunda_pasada_no_genera"
        Que = "regenerar todas las piezas en cada reconstruccion (F14-06)"
    },
    @{
        Nombre = "proxy-por-instancia"
        Archivo = "crates/redes-app/src/modelos.rs"
        Patron = 'if let Some\(m\) = self\.proxies\.get\(&clave\) \{'
        Reemplazo = 'if let Some(m) = None::<&Malla> {'
        Paquete = "redes-app"
        Prueba = "el_proxy_se_calcula_una_vez_por_pieza"
        Que = "recalcular el proxy por instancia (F14-06)"
    },
    @{
        Nombre = "recorte-de-mas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'x1: w \+ Self::MARGEN,'
        Reemplazo = 'x1: w * 0.5,'
        Prueba = "el_recorte_solo_quita_lo_que_no_se_ve"
        Que = "recortar media pantalla que si se ve (F14-07)"
    },
    @{
        Nombre = "recorte-apagado"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'Pantalla::de\(&pr\)'
        Reemplazo = 'Pantalla::infinita()'
        Prueba = "el_recorte_solo_quita_lo_que_no_se_ve"
        Que = "ordenar tambien lo que cae fuera de pantalla (F14-07)"
    },
    @{
        Nombre = "esfera-pozo-corta"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'h\.max\(0\.8\) \+ 0\.5 \+ dz_max'
        Reemplazo = '0.8'
        Prueba = "la_esfera_previa_del_pozo_envuelve_su_malla"
        Que = "descartar pozos que asoman por el borde (F14-07)"
    },
    @{
        Nombre = "orden-negativos"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\(clave_de_orden\(d\) as u32\) \^ 0x8000_0000'
        Reemplazo = 'clave_de_orden(d) as u32'
        Prueba = "el_orden_del_pintor_es_el_estable_de_antes"
        Que = "ordenar mal las profundidades negativas (F14-04)"
    },
    @{
        Nombre = "bloques-desordenados"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\.chunks\(tam\)'
        Reemplazo = '.chunks(tam).rev()'
        Prueba = "los_bloques_conservan_el_orden"
        Que = "juntar los bloques de hilos fuera de orden (F14-04)"
    },
    @{
        Nombre = "rejilla-sin-reparto"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'const CELDA: f32 = 32\.0;'
        Reemplazo = 'const CELDA: f32 = 1.0e6;'
        Destino = "escena"
        Prueba = "la_rejilla_elige_como_el_recorrido_lineal_mirando_poco"
        Que = "una sola celda: cada clic recorre toda la red (F14-07)"
    },
    @{
        Nombre = "rejilla-pierde-vecinos"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = '> r \+ media'
        Reemplazo = '> r'
        Prueba = "la_rejilla_elige_lo_mismo_que_el_recorrido_lineal"
        Que = "olvidar tramos en las celdas que rozan (F14-07)"
    },
    @{
        Nombre = "deshacer-copia-todo"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'if before != after \{'
        Reemplazo = 'if true {'
        Destino = "undo"
        Prueba = "twenty_steps_on_20k_links_weigh_a_tiny_fraction_of_copies"
        Que = "guardar cada objeto en cada paso, como las copias de antes (F14-08)"
    },
    @{
        Nombre = "deshacer-contadores"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'Side::Before => self\.before\.write\(p\),'
        Reemplazo = 'Side::Before => self.after.write(p),'
        Destino = "undo"
        Prueba = "undo_and_redo_restore_every_kind_of_edit_exactly"
        Que = "deshacer sin devolver la revision del proyecto (F14-08)"
    },
    @{
        Nombre = "deshacer-sin-reindexar"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'if self\.reindex \{'
        Reemplazo = 'if false {'
        Destino = "undo"
        Prueba = "undoing_an_added_node_keeps_the_indices_current"
        Que = "deshacer un alta sin rehacer los indices (F14-08)"
    },
    @{
        Nombre = "deshacer-sin-registrar"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let efecto = self\.sesion\.aplicar\(comando\)\?;'
        Reemplazo = 'let mut p = (*self.project).clone(); let efecto = api::aplicar(&mut p, comando)?; self.sesion = api::Sesion::con_historial(Arc::new(p), Default::default());'
        Paquete = "redes-app"
        Prueba = "undo_and_redo_buttons_restore_each_review_step"
        Que = "aplicar el comando de la app fuera de la sesion y perder la pila de deshacer (F14-08, F15-14c)"
    },
    @{
        Nombre = "clave-sin-receta"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'parts\.extend\(sources\.iter\(\)\.map\(\|s\| lf_only\(s\)\)\);'
        Reemplazo = 'let _ = sources;'
        Prueba = "the_key_follows_params_and_recipe_but_not_key_order_or_line_endings"
        Que = "una clave de horneado que no cambia al editar la receta: la cache serviria piezas viejas (F17-02)"
    },
    @{
        Nombre = "modelo-en-la-tapa"
        Archivo = "crates/redes-app/src/modelos.rs"
        Patron = 'at\.base_m as f32,'
        Reemplazo = 'm.nodo.z_rim as f32,'
        Paquete = "redes-app"
        Prueba = "a_piece_with_an_invert_anchor_sits_on_the_invert_minus_its_slab"
        Que = "apoyar el pozo horneado en la cota de tapa en vez de en la solera menos la losa (F17-03)"
    },
    @{
        Nombre = "pieza-doble-gpu"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '!n\.deleted && !replaced\.contains\(&n\.id\)'
        Reemplazo = '!n.deleted'
        Prueba = "a_model_replaces_the_piece_of_its_object"
        Que = "dibujar en el pase 3D el modelo y ademas la pieza parametrica (F17-03)"
    },
    @{
        Nombre = "pieza-doble-pintor"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'models\.get\(&n\.id\), frame, canvas\);'
        Reemplazo = 'None, frame, canvas); let _ = models;'
        Prueba = "a_model_piece_is_drawn_instead_of_the_parametric_one"
        Que = "dibujar sin pase 3D la pieza parametrica en vez del modelo horneado (F17-03)"
    },
    @{
        Nombre = "extras-un-nodo"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let prefijo = format!\("nodo\.\{\}", nombre_o_indice\(nodo, indice\)\);'
        Reemplazo = 'let prefijo = "nodo".to_string();'
        Destino = "pozo_horneado"
        Prueba = "the_pilot_is_one_closed_solid_per_part_with_its_own_material"
        Que = "guardar los extras de un solo nodo: la tapa pisa el material del cuerpo (F17-03)"
    },
    @{
        Nombre = "extremo-libre-en-todo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'let free_end = \*straight && \*free_far_end;'
        Reemplazo = 'let free_end = *straight;'
        Prueba = "a_valve_that_ends_a_line_bakes_with_a_free_far_flange"
        Que = "dar brida libre a toda pieza recta: una reduccion con un solo tubo adivinaria que lado lleva cada DN (F17-08)"
    },
    @{
        Nombre = "ancla-inventada"
        Archivo = "crates/redes-core/src/port_frame.rs"
        Patron = '\.ok_or\("el tramo no trae cota en este extremo"\)\?;'
        Reemplazo = '.unwrap_or(0.0);'
        Prueba = "a_pipe_without_invert_has_no_anchor_and_says_why"
        Que = "inventar la cota de un tramo sin dato para ponerle ancla (F17-03)"
    },
    @{
        Nombre = "cota-sin-solera"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'let invert = node\.cota_solera\(\)\.ok_or_else\(\|\| COTA_SOLERA\.to_string\(\)\)\?;'
        Reemplazo = 'let invert = node.cota_solera().unwrap_or(0.0);'
        Destino = "captacion_horneada"
        Prueba = "a_level_without_the_object_invert_is_missing_not_filled_in"
        Que = "hornear una obra sin cota de solera como si estuviera a cota 0 (F17-06)"
    },
    @{
        Nombre = "topo-sin-quiebres"
        Archivo = "crates/redes-core/src/terrain.rs"
        Patron = '(?s)finite,\s*edges,'
        Reemplazo = 'finite, { let _ = edges; Vec::new() },'
        Prueba = "no_triangle_crosses_the_ravine_breakline"
        Que = "triangular sin las lineas de quiebre: el TIN rellena la quebrada (F17-11)"
    },
    @{
        Nombre = "topo-sin-recorte"
        Archivo = "crates/redes-core/src/terrain.rs"
        Patron = '!outside && !in_hole'
        Reemplazo = 'true || (!outside && !in_hole)'
        Prueba = "boundary_concavities_get_no_triangles"
        Que = "no recortar el TIN al contorno: triangulos en las concavidades (F17-11)"
    },
    @{
        Nombre = "topo-coincidentes"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'if \(f\.z - q\.z\)\.abs\(\) > SAME_HEIGHT_M \{'
        Reemplazo = 'if false {'
        Destino = "topografia"
        Prueba = "same_place_with_another_height_is_an_error_and_same_height_a_warning"
        Que = "elegir en silencio una de dos cotas para la misma planta (F17-11)"
    },
    @{
        Nombre = "datum-mezclado"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'if datum\.is_declared\(\) && incoming\.is_declared\(\) && datum != incoming \{'
        Reemplazo = 'if false {'
        Destino = "topografia"
        Prueba = "a_survey_in_another_datum_than_the_network_is_e_datum"
        Que = "mezclar cotas de datums verticales distintos sin error (F17-12)"
    },
    @{
        Nombre = "modulo-fuera-de-clave"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'sources\.extend\(self\.module_bytes\.iter\(\)\.map\(Vec::as_slice\)\);'
        Reemplazo = 'let _ = &self.module_bytes;'
        Prueba = "a_module_the_recipe_imports_is_part_of_the_key"
        Que = "dejar plant_units.py fuera de la clave: tocarlo no rehornearia las unidades (F17-07)"
    },
    @{
        Nombre = "tubo-sin-recorte-en-ancla"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\.is_some_and\(\|\(_, code\)\| code == link\.code\)'
        Reemplazo = '.is_some_and(|_| false)'
        Prueba = "the_axis_stops_at_the_anchor_of_a_baked_node"
        Que = "dibujar el tubo hasta el borde de la pieza de respaldo y no hasta el ancla del pozo horneado (F17-04)"
    },
    @{
        Nombre = "tubo-campana-en-el-pozo"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'Some\(if last \{ piece\.as_barrel\(seg\) \}'
        Reemplazo = 'Some(if false { piece.as_barrel(seg) }'
        Prueba = "whole_segments_then_one_cut_barrel"
        Que = "terminar el tramo con una campana entera dentro del pozo en vez del corte (F17-04)"
    },
    @{
        Nombre = "tubo-sin-inclinar"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'let \(x, z\) = \(x \* cp - z \* sp, x \* sp \+ z \* cp\);(\r?\n\s+let \[c, s\] = self\.rotation;\r?\n\s+\[)'
        Reemplazo = 'let (x, z) = (x, z); let _ = (cp, sp);$1'
        Prueba = "baked_pipe_segments_are_instanced_on_their_sloped_axis"
        Que = "colocar los tramos de tubo horneados horizontales en un tramo con pendiente (F17-04)"
    },
    @{
        Nombre = "tubo-fuera-de-la-boca"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\.or_else\(\|\| by_name\.and_then\(\|by_name\| port_anchor_offset\(p, link, node, by_name\)\)\)'
        Reemplazo = ''
        Prueba = "a_pipe_ends_at_the_mouth_of_its_port_on_a_baked_fitting"
        Que = "llevar el tubo al centro del accesorio horneado en vez de a la boca: asoma por la esquina del codo (F17-05)"
    },
    @{
        Nombre = "accesorio-sin-girar"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'rotation_deg: frame\.rotation_deg,'
        Reemplazo = 'rotation_deg: by_object.rotation_deg,'
        Prueba = "a_port_framed_piece_turns_with_its_pipes_and_sits_on_the_pipe_invert"
        Que = "dejar el accesorio horneado sin girar con sus tubos (F17-05)"
    },
    @{
        Nombre = "tee-referencia-en-el-ramal"
        Archivo = "crates/redes-core/src/port_frame.rs"
        Patron = 'Some\(\(i, _\)\) => i,'
        Reemplazo = 'Some((_, j)) => j,'
        Prueba = "the_reference_of_a_tee_is_on_its_run_whatever_the_codes"
        Que = "empezar el marco de una tee por la salida en vez de por la entrada del tramo recto (F17-05)"
    },
    @{
        Nombre = "valvula-recta-con-angulo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'None => 0\.0,'
        Reemplazo = 'None => drawn_angle(q.azimuth_deg, 1.0),'
        Prueba = "the_chain_demo_valves_bake_to_few_pieces"
        Que = "una pieza distinta por cada desvio del tubo en una valvula recta (F17-05)"
    },
    @{
        Nombre = "tubo-corto-en-accesorio"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'Some\(Family::Valve \| Family::Cock \| Family::Hydrant\) => 0\.0,'
        Reemplazo = ''
        Prueba = "pipes_run_into_unbaked_fittings_but_stop_at_chamber_walls"
        Que = "cortar el tubo a 0,75 m de la valvula: hueco entre el tubo y la pieza (F17-05; reapuntada en VR-05)"
    },
    @{
        Nombre = "accesorio-respaldo-recorta-en-el-centro"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'fallback_fitting_mouth_m\(n, connected_pipes\(p, n\), toward\)\r?\n\s*\.filter\(\|&mouth\| !rises_off_its_leg\(link, n\.id, mouth\)\)\r?\n\s*\.unwrap_or\(0\.0\)'
        Reemplazo = '0.0'
        Prueba = "ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend"
        Destino = "respaldo_visual"
        Que = "el tubo de respaldo vuelve a correr hasta el centro del accesorio y lo atraviesa (VR-05, CA-06)"
    },
    @{
        Nombre = "accesorio-respaldo-cuerpo-del-dn"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'by_dn\.max\(over_pipe\)'
        Reemplazo = 'by_dn'
        Prueba = "ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend"
        Destino = "respaldo_visual"
        Que = "el cuerpo del accesorio sale del DN sin mirar el diametro exterior del tubo, que asoma (VR-05, CA-06)"
    },
    @{
        Nombre = "accesorio-respaldo-cuerpo-justo"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'pub const FITTING_BODY_OVER_PIPE: f32 = 1\.15;'
        Reemplazo = 'pub const FITTING_BODY_OVER_PIPE: f32 = 1.0;'
        Prueba = "ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend"
        Destino = "respaldo_visual"
        Que = "la pata del accesorio igual de gruesa que el tubo: entre sus caras planas asoma (VR-05, CA-06)"
    },
    @{
        Nombre = "valvula-recorta-en-una-boca"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'Some\(Family::Valve \| Family::Cock \| Family::Hydrant\) => 0\.0,'
        Reemplazo = 'Some(Family::Valve | Family::Cock | Family::Hydrant) => crate::parts::fitting_leg_m("union", 160, 180.0, None, None).map_or(0.0, f64::from),'
        Prueba = "ca09_valves_cocks_and_hydrants_keep_the_pipe_at_their_centre"
        Destino = "respaldo_visual"
        Que = "las valvulas, llaves e hidrantes de respaldo tambien recortan el tubo en una boca (VR-05, CA-09)"
    },
    @{
        Nombre = "accesorio-sin-dato-recorta"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = ' \|\| missing_bend_angle\(n, pipes\) \{'
        Reemplazo = ' {'
        Prueba = "a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre"
        Destino = "piezas_de_respaldo"
        Que = "un codo sin angulo, dibujado como simbolo sin dato, recorta su tubo en una boca que no dibuja (VR-05, FIA)"
    },
    @{
        Nombre = "tapon-con-boca"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = '\.contains\(&tipo\)'
        Reemplazo = '.contains(&"codo")'
        Prueba = "a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre"
        Destino = "piezas_de_respaldo"
        Que = "el tapon, sin patas, recorta su tubo en una boca (VR-05)"
    },
    @{
        Nombre = "accesorio-recorta-sin-mirar-la-pata"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.any\(\|leg\| dot\(leg, toward\) >= MOUTH_ALIGNMENT_DEG\.to_radians\(\)\.cos\(\)\);'
        Reemplazo = '.any(|_| true);'
        Prueba = "a_pipe_along_no_leg_of_its_fitting_runs_into_its_body"
        Destino = "piezas_de_respaldo"
        Que = "un tubo que no va por ninguna pata del accesorio se recorta en una boca a la que no apunta y queda un hueco (VR-05, H1)"
    },
    @{
        Nombre = "accesorio-tolerancia-ancha"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'pub const MOUTH_ALIGNMENT_DEG: f64 = 4\.0;'
        Reemplazo = 'pub const MOUTH_ALIGNMENT_DEG: f64 = 6.0;'
        Prueba = "a_pipe_a_few_degrees_off_a_leg_stops_at_its_mouth"
        Destino = "piezas_de_respaldo"
        Que = "un tubo 5 grados fuera de la pata se sigue recortando en su boca (VR-05, H1)"
    },
    @{
        Nombre = "accesorio-tolerancia-estrecha"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'pub const MOUTH_ALIGNMENT_DEG: f64 = 4\.0;'
        Reemplazo = 'pub const MOUTH_ALIGNMENT_DEG: f64 = 2.0;'
        Prueba = "a_pipe_a_few_degrees_off_a_leg_stops_at_its_mouth"
        Destino = "piezas_de_respaldo"
        Que = "un tubo 3 grados fuera de la pata ya no se recorta en su boca (VR-05, H1)"
    },
    @{
        Nombre = "accesorio-patas-sin-girar"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.map\(\|leg\| turned_in_plan\(leg, pipes\.turn\)\)'
        Reemplazo = '.map(|leg| leg)'
        Prueba = "a_pipe_along_no_leg_of_its_fitting_runs_into_its_body"
        Destino = "piezas_de_respaldo"
        Que = "las patas se comparan con el tubo sin girarlas con la pieza (VR-05, H1)"
    },
    @{
        Nombre = "accesorio-patas-sin-espejo"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'let \[x, y\] = if turn\.mirrored \{ \[d\[0\], -d\[1\]\] \} else \{ d \};'
        Reemplazo = 'let [x, y] = d;'
        Prueba = "a_pipe_along_no_leg_of_its_fitting_runs_into_its_body"
        Destino = "piezas_de_respaldo"
        Que = "las patas se comparan con el tubo sin el espejo de la pieza (VR-05, H1)"
    },
    @{
        Nombre = "tubo-vertical-recorta-en-planta"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'let toward = toward\?;'
        Reemplazo = 'let toward = toward.unwrap_or_else(|| turned_in_plan([1.0, 0.0], pipes.turn));'
        Prueba = "a_pipe_rising_straight_from_a_bend_starts_at_its_centre"
        Destino = "piezas_de_respaldo"
        Que = "un tubo cuyo primer tramo sube en vertical desde el codo se recorta midiendo en planta y queda lejos del cuerpo (VR-05, H2)"
    },
    @{
        Nombre = "tubo-empinado-recorta-en-la-boca"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\r?\n\s*\.filter\(\|&mouth\| !rises_off_its_leg\(link, n\.id, mouth\)\)'
        Reemplazo = ''
        Prueba = "a_pipe_rising_almost_straight_from_a_bend_starts_at_its_centre"
        Destino = "piezas_de_respaldo"
        Que = "un tubo casi vertical o empinado por una pata se recorta en la boca y su extremo queda lejos del cuerpo (VR-05, ADV2-01)"
    },
    @{
        Nombre = "rotula-en-vertices-rectos"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\(!crate::routing::runs_straight\(turn_deg\)\)\.then_some\(w\[1\]\)'
        Reemplazo = 'turn_deg.is_finite().then_some(w[1])'
        Prueba = "a_ball_joint_caps_only_the_vertices_that_turn_more_than_straight_on"
        Que = "la rotula va tambien en los vertices que no giran: sin umbral de 0,5 grados (VR-05, CA-07)"
    },
    @{
        Nombre = "junta-de-respaldo-vuelve-a-caja"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'pipe_with_joints\(a, b, d_ext, lod, m, material, JointShape::Ring\)'
        Reemplazo = 'pipe_with_joints(a, b, d_ext, lod, m, material, JointShape::WorldBox)'
        Prueba = "ca22_a_joint_is_a_ring_coaxial_with_its_pipe"
        Que = "la junta del tubo de respaldo vuelve a ser una caja alineada con el mundo (VR-05, CA-22)"
    },
    @{
        Nombre = "anillo-de-junta-no-orientado"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'direccion\[k\] as f32 / largo as f32 \* d_ext'
        Reemplazo = '[0.0f32, 0.0, 1.0][k] * d_ext'
        Prueba = "ca22_a_joint_is_a_ring_coaxial_with_its_pipe"
        Que = "el anillo de la junta queda vertical en vez de seguir el eje del tubo (VR-05, CA-22)"
    },
    @{
        Nombre = "codo-ignora-radio-curvatura"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'match declared_radius_m\.filter\(\|r\| r\.is_finite\(\) && \*r > 0\.0\)'
        Reemplazo = 'match None::<f64>'
        Prueba = "ca21_a_bend_is_a_torus_sector_between_its_mouths"
        Que = "el codo de respaldo dibuja siempre la proporción de 1 DN y no su radio_curvatura (VR-05, CA-21)"
    },
    @{
        Nombre = "boca-del-codo-fuera-de-la-funcion-compartida"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'f64::from\(layout\.tangent_m\),\r?\n(\s*)f64::from\(layout\.mouth_m\),'
        Reemplazo = 'f64::from(layout.tangent_m),$1f64::from(layout.tangent_m) + 0.05,'
        Prueba = "ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend"
        Destino = "respaldo_visual"
        Que = "el codo pone su boca por su cuenta y no donde la función compartida recorta el tubo (VR-05, CA-21)"
    },
    @{
        Nombre = "pared-del-codo-facetada"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'mesh\.round_tri\(p, n, m\);'
        Reemplazo = 'mesh.tri(p[0], p[1], p[2], m);'
        Prueba = "ca21_a_bend_is_a_torus_sector_between_its_mouths"
        Que = "la pared del codo curvo vuelve a la normal de su cara, en sus dos órdenes de vértices (VR-05, CA-21)"
    },
    @{
        Nombre = "codo-con-tope-de-3-dn"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'Some\(r\) if drawable\(r\) => laid\(r, r \* half\.tan\(\), BendRadius::Declared\),'
        Reemplazo = 'Some(r) if drawable(r) => { let arm = (r * half.tan()).min(f64::from(BEND_MAX_ARM_DN) * d); laid(arm / half.tan(), arm, BendRadius::Declared) }'
        Prueba = "a_declared_bend_radius_is_drawn_as_declared_however_long_its_arms"
        Que = "el radio_curvatura declarado vuelve a apretarse a brazos de 3 DN (VR-05, CA-21, ADV-09-04)"
    },
    @{
        Nombre = "codo-con-radio-imposible"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'r >= f64::from\(body_radius_m\)'
        Reemplazo = 'r > 0.0'
        Prueba = "a_bend_radius_smaller_than_its_body_is_drawn_with_one_dn"
        Que = "un radio_curvatura menor que el radio exterior del codo se dibuja tal cual, del revés (VR-05, CA-21, ADV-09-05)"
    },
    @{
        Nombre = "rotula-en-el-nivel-lejano"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'if lod >= NEAR_PIPE_LOD'
        Reemplazo = 'if lod != 1'
        Prueba = "ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu"
        Destino = "respaldo_visual"
        Que = "la rotula se dibuja tambien en el nivel lejano de las celdas (VR-05, CA-07)"
    },
    @{
        Nombre = "rotula-de-la-pieza-en-el-nivel-lejano"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = '0 => return mesh,'
        Reemplazo = '0 => (3, 2),'
        Prueba = "a_ball_joint_is_a_sphere_of_the_outer_diameter_looking_outward"
        Que = "la esfera de la rotula tiene caras en el nivel lejano (VR-05, CA-07)"
    },
    @{
        Nombre = "rotula-en-el-nivel-simple"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'if lod >= NEAR_PIPE_LOD'
        Reemplazo = 'if lod >= 1'
        Prueba = "ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu"
        Destino = "respaldo_visual"
        Que = "la rotula va tambien en el nivel simple que se sube a la GPU: una red con quiebres no cabe (VR-05, CA-07, ADV-04-01)"
    },
    @{
        Nombre = "rotula-doble-en-vertice-repetido"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '<= SAME_POINT_M'
        Reemplazo = '< 0.0'
        Prueba = "a_repeated_vertex_gets_one_ball_joint"
        Que = "un vertice repetido da dos rotulas o ninguna: la rotula y cambio_direccion no cuentan los mismos vertices (VR-05, ADV-04-02)"
    },
    @{
        Nombre = "rotula-contada-de-menos"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'count\(cell, &\[lo, hi\], n\);'
        Reemplazo = 'count(cell, &[lo, hi], n.saturating_sub(1));'
        Prueba = "ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu"
        Destino = "respaldo_visual"
        Que = "la celda cuenta al cargar otros triangulos de rotula que los que arma de cerca (VR-05, ADV-04-01)"
    },
    @{
        Nombre = "rotula-en-dos-celdas-contada-en-una"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\(low == high\)\.then_some\(low\)'
        Reemplazo = 'Some(low)'
        Prueba = "a_ball_joint_across_two_cells_is_counted_where_it_is_built"
        Que = "una rotula partida entre dos celdas se cuenta entera en una: la otra no sabe que la dibuja (VR-05, ADV-04-01)"
    },
    @{
        Nombre = "pintor-sin-rotula-tras-una-linea"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if joint_at_start && t0 <= 0\.0 \{'
        Reemplazo = 'if joint_at_start && t0 < 0.0 {'
        Prueba = "the_painter_caps_a_turn_reached_by_a_stretch_drawn_as_a_line"
        Que = "el pintor no dibuja la rotula si el tramo que llega al quiebre sale como linea (VR-05, ADV-04-04)"
    },
    @{
        Nombre = "rotula-del-dn-en-el-pintor"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'crate::parts::ball_joint\(wb, d_ext as f32, lod, mat\)'
        Reemplazo = 'crate::parts::ball_joint(wb, l.d_mm as f32 / 1000.0, lod, mat)'
        Prueba = "the_painter_caps_the_turn_of_a_pipe_with_its_ball_joint"
        Que = "el pintor dibuja la rotula del DN y no del diametro exterior (VR-05, CA-07)"
    },
    @{
        Nombre = "rotula-de-otro-diametro-en-la-escena"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'parts::ball_joint\(self\.to, self\.outer_diameter_m, NEAR_PIPE_LOD'
        Reemplazo = 'parts::ball_joint(self.to, self.outer_diameter_m * 0.95, NEAR_PIPE_LOD'
        Prueba = "ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu"
        Destino = "respaldo_visual"
        Que = "la escena GPU dibuja la rotula de otro diametro que el exterior del tubo (VR-05, CA-07)"
    },
    @{
        Nombre = "pintor-sin-rotula"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let mut joints = crate::pipe_layout::ball_joint_vertices\(traza\)\.peekable\(\);'
        Reemplazo = 'let mut joints = std::iter::empty::<usize>().peekable(); let _ = &traza;'
        Prueba = "the_painter_caps_the_turn_of_a_pipe_with_its_ball_joint"
        Que = "el pintor no dibuja la rotula en el quiebre (VR-05, CA-07)"
    },
    @{
        Nombre = "escena-sin-rotula"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'ball_joint_at_end: joints\.next_if_eq\(&\(i \+ 1\)\)\.is_some\(\),'
        Reemplazo = 'ball_joint_at_end: joints.next_if_eq(&(i + 1)).is_none(),'
        Prueba = "ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu"
        Destino = "respaldo_visual"
        Que = "la escena GPU pone la rotula en el tramo equivocado o no la pone (VR-05, CA-07)"
    },
    @{
        Nombre = "accesorio-sin-eje-recorta"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '    axis_lift_mm\(n, pipes\)\?;\r?\n'
        Reemplazo = ''
        Prueba = "a_fitting_without_an_axis_keeps_its_pipes_at_its_centre"
        Destino = "piezas_de_respaldo"
        Que = "un accesorio sin eje, dibujado como simbolo sin dato, recorta su tubo en una boca que no dibuja (VR-05)"
    },
    @{
        Nombre = "tramos-del-accesorio-sin-indice"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'p\.tramos_de\(n\.id\)\r?\n        \.filter\(\|l\| l\.from != l\.to\)'
        Reemplazo = 'p.links.iter().filter(|l| !l.deleted && (l.from == n.id || l.to == n.id) && l.from != l.to)'
        Prueba = "banco_8k_accesorios_sin_recorridos_cuadraticos"
        Destino = "banco"
        Que = "los tramos de un accesorio se leen recorriendo todos los del proyecto: la escena y la seleccion crecen al cuadrado (VR-05, H3)"
    },
    @{
        Nombre = "origen-sin-centrar"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'self\.origin = b\.center\(\);'
        Reemplazo = 'let _ = b.center();'
        Prueba = "a_plan_into_an_empty_project_centres_its_origin"
        Destino = "ingesta"
        Que = "dejar el origen en (0,0) al importar en un proyecto vacio: UTM en f32 (MAM-1176)"
    },
    @{
        Nombre = "conduccion-recta-sobre-el-relieve"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = 'round_cm\(ground\(p, q\)\? - MAIN_AXIS_DEPTH_M\)'
        Reemplazo = 'round_cm(a.z + (b.z - a.z) * s as f64 / steps as f64)'
        Prueba = "buried_mains_keep_their_cover_along_the_ground"
        Que = "tender la conduccion del demo en linea recta entre sus extremos: sale del terreno o se hunde (F17-09)"
    },
    @{
        Nombre = "catalogo-sin-faltantes"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if !missing\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Destino = "catalogo"
        Prueba = "every_missing_pipe_field_is_named_with_its_dn"
        Que = "aceptar un catalogo incompleto sin decir que campo ni que DN falta (F20-00a)"
    },
    @{
        Nombre = "catalogo-interior-mayor"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '&& id >= od'
        Reemplazo = '&& false'
        Destino = "catalogo"
        Prueba = "incoherent_numbers_are_rejected_not_corrected"
        Que = "aceptar un tubo cuyo diametro interior no cabe en el exterior (F20-00a)"
    },
    @{
        Nombre = "catalogo-duplicado"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if let Some\(dup\) = duplicated_row\(&catalogue\) \{'
        Reemplazo = 'if let Some(dup) = None::<&Pipe> {'
        Destino = "catalogo"
        Prueba = "a_repeated_dn_and_class_is_a_duplicate"
        Que = "aceptar dos filas con el mismo DN y clase: el dibujo elegiria una en silencio (F20-00a)"
    },
    @{
        Nombre = "catalogo-sin-reemplazo"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'c\.red == network\s+&& c\.material\(\) == catalogue\.material'
        Reemplazo = 'false'
        Destino = "catalogo"
        Prueba = "the_project_keeps_one_catalogue_per_network_and_material_with_its_source"
        Que = "acumular dos catalogos para la misma red y material en vez de reemplazar (F20-00a)"
    },
    @{
        Nombre = "catalogo-tramo-ignorado"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'in_network\(\)\.find\(\|c\| c\.asignacion\.names_code\(member\.code\)\)'
        Reemplazo = 'in_network().find(|_| false)'
        Destino = "catalogo"
        Prueba = "a_link_assignment_beats_its_zone_and_the_zone_beats_the_network"
        Que = "pasar por alto el catalogo asignado al tramo: manda la zona o la red (F20-00e)"
    },
    @{
        Nombre = "catalogo-zona-ignorada"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if zones\.contains\(&zona\.as_str\(\)\)'
        Reemplazo = 'if false'
        Destino = "catalogo"
        Prueba = "a_link_assignment_beats_its_zone_and_the_zone_beats_the_network"
        Que = "pasar por alto el catalogo de la zona: manda el de la red (F20-00e)"
    },
    @{
        Nombre = "catalogo-sin-espesor-ni-di"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if publishes_neither_wall_nor_bore\(pipe\) \{'
        Reemplazo = 'if false {'
        Destino = "catalogo"
        Prueba = "a_catalogue_with_neither_wall_nor_bore_fails_saying_what_is_missing"
        Que = "aceptar un tubo sin espesor ni diametro interior publicados (F20-00e)"
    },
    @{
        Nombre = "inspector-en-ingles"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'match label_of\(param\) \{'
        Reemplazo = 'match None::<(&str, Gender, Shown)> {'
        Prueba = "no_english_parameter_name_leaks_into_the_inspector"
        Paquete = "redes-core"
        Que = "mostrar en el inspector los nombres internos en ingles de la receta (F20-00e)"
    },
    @{
        Nombre = "catalogo-sin-leer"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Published::Value\(v\) => \(Ok\(v\), FROM_CATALOGUE\.to_string\(\)\),'
        Reemplazo = 'Published::Value(_) => (fallback(when_gap), FROM_CATALOGUE.to_string()),'
        Prueba = "two_catalogues_give_the_same_pipe_two_pieces_with_their_measures"
        Que = "dibujar con el respaldo y rotularlo como dato del catalogo (F20-00c)"
    },
    @{
        Nombre = "fila-sin-clase"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '\.find\(\|row\| row\.dn == f64::from\(dn_mm\) && same_class\(&row\.class, class\)\)'
        Reemplazo = '.find(|row| row.dn == f64::from(dn_mm))'
        Prueba = "a_pipe_matches_its_network_material_dn_and_class_or_says_why_not"
        Que = "tomar la primera fila del DN sin mirar la clase: medidas de otra clase (F20-00c)"
    },
    @{
        Nombre = "rotulo-perdido"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Err\(_\) => NO_MANUFACTURER_SPEC\.to_string\(\),'
        Reemplazo = 'Err(why) => why.clone(),'
        Prueba = "without_a_catalogue_the_pipe_is_drawn_and_labelled_without_manufacturer_spec"
        Que = "no rotular sin especificacion de fabricante la pieza sin fila del catalogo (F20-00c)"
    },
    @{
        Nombre = "hueco-sin-rotulo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'format!\("\{why\} en el cat\S+logo: \{\}", fallback_label\(when_gap\)\),'
        Reemplazo = 'FROM_CATALOGUE.to_string(),'
        Prueba = "a_declared_gap_falls_back_value_by_value_and_says_so"
        Que = "presentar como dato del catalogo el valor no_publicado que dibuja la receta (F20-00c)"
    },
    @{
        Nombre = "plan-sin-catalogos"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'assign_plan_catalogues\(p, fuentes, &plan, plan_dir, &mut rep\)\?;'
        Reemplazo = 'let _ = plan_dir;'
        Destino = "catalogo"
        Prueba = "a_plan_naming_catalogues_gives_the_project_the_cli_would"
        Que = "no importar los catalogos que nombra el plan (F20-00f)"
    },
    @{
        Nombre = "plan-a-medias"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'let rep = import_plan_into\(&mut work, fuentes, text, origin, given, flip_terraces\)\?;'
        Reemplazo = 'let rep = import_plan_into(p, fuentes, text, origin, given, flip_terraces)?;'
        Destino = "catalogo"
        Prueba = "a_catalogue_the_plan_cannot_use_fails_the_plan_and_imports_nothing"
        Que = "dejar el plan importado a medias cuando falla un catalogo (F20-00f)"
    },
    @{
        Nombre = "zonas-fuera-del-dxf"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'd\.info\(zone_anchor\(p, zone\), &zone_line\(zone\)\);'
        Reemplazo = 'let _ = zone;'
        Destino = "catalogo"
        Prueba = "zones_travel_in_the_dxf_and_come_back_the_same"
        Que = "no escribir las zonas en REDES_INFO (F20-00f)"
    },
    @{
        Nombre = "zona-doble-callada"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = '\.filter\(\|\(_, z\)\| z\.len\(\) > 1\)'
        Reemplazo = '.filter(|(_, z)| z.len() > 2)'
        Destino = "catalogo"
        Prueba = "validar_reports_a_link_in_two_zones_with_catalogues_of_one_material"
        Que = "no informar un tramo en dos zonas con catalogo del mismo material (F20-00f)"
    },
    @{
        Nombre = "zona-borde-callado"
        Archivo = "crates/redes-core/src/zone.rs"
        Patron = '\(some_inside && some_outside\)'
        Reemplazo = '(some_inside && !some_outside)'
        Destino = "catalogo"
        Prueba = "validar_reports_a_link_that_crosses_the_edge_of_a_polygon_zone"
        Que = "no informar un tramo que cruza el borde de una zona de poligono (F20-00f)"
    },
    @{
        Nombre = "no-publicado-con-guion"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'if shows_nothing \{'
        Reemplazo = 'if false {'
        Prueba = "a_value_the_manufacturer_does_not_publish_says_so_once"
        Paquete = "redes-core"
        Que = "mostrar el valor no publicado como guion con el rotulo generico (F20-00f)"
    },
    @{
        Nombre = "flexible-sin-radio"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'if turn\.drawn_radius_m \+ 1e-9 >= radius \{'
        Reemplazo = 'if radius.is_finite() {'
        Destino = "trazado"
        Prueba = "a_flexible_pipe_bends_without_elbows_within_its_radius"
        Que = "dar por buena una curva de PEAD mas cerrada que su radio minimo (F20-00d)"
    },
    @{
        Nombre = "rigido-sin-deflexion"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'if turn\.angle_deg <= deflection \+ 1e-9 \{'
        Reemplazo = 'if deflection.is_finite() {'
        Destino = "trazado"
        Prueba = "a_rigid_pipe_turning_more_than_its_joint_without_an_elbow_is_reported"
        Que = "dar por bueno un giro de PVC mayor que la deflexion de su junta y sin codo (F20-00d)"
    },
    @{
        Nombre = "codo-ignorado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'if let Some\(Ok\(\(\)\)\) = elbow \{'
        Reemplazo = 'if let Some(Ok(())) = elbow.as_ref().filter(|_| false) {'
        Destino = "trazado"
        Prueba = "a_catalogue_elbow_at_the_drawn_angle_covers_the_turn"
        Que = "no contar el codo del catalogo que cubre el giro (F20-00d)"
    },
    @{
        Nombre = "deflexion-supuesta"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'Measure::Gap\(g\) => Err\(g\),'
        Reemplazo = 'Measure::Gap(_) => Ok(0.0),'
        Destino = "trazado"
        Prueba = "without_the_catalogue_value_or_the_catalogue_the_turn_is_not_evaluable"
        Que = "suponer 0 grados cuando la deflexion de junta no esta publicada (F20-00d)"
    },
    @{
        Nombre = "codo-mas-junta-ignorado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = '\.and_then\(\|n\| nearest_elbow_deg\(p, n, turn\.angle_deg\)\)'
        Reemplazo = '.and_then(|_| None::<f64>)'
        Destino = "trazado"
        Prueba = "an_elbow_plus_the_joint_deflection_covering_the_turn_is_an_informative_notice"
        Que = "no combinar el codo del catalogo con la deflexion de la junta (seguimiento F20-00d)"
    },
    @{
        Nombre = "codo-mas-junta-sin-limite"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'if leftover_deg <= deflection_deg \+ ROUNDING_DEG =>'
        Reemplazo = 'if deflection_deg.is_finite() =>'
        Destino = "trazado"
        Prueba = "a_difference_from_the_elbow_larger_than_the_joint_deflection_is_reported"
        Que = "aceptar cualquier diferencia con el codo aunque supere la deflexion (seguimiento F20-00d)"
    },
    @{
        Nombre = "informativo-como-incumplimiento"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'c\.informative \+= 1;'
        Reemplazo = 'c.failed += 1;'
        Destino = "trazado"
        Prueba = "an_elbow_plus_the_joint_deflection_covering_the_turn_is_an_informative_notice"
        Que = "contar el aviso informativo como incumplimiento (seguimiento F20-00d)"
    },
    @{
        Nombre = "sin-dato-sin-agrupar"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'if h\.severidad != Severidad::NoEvaluable \{'
        Reemplazo = 'if true {'
        Prueba = "findings_without_data_are_gathered_by_rule_after_the_failures"
        Paquete = "redes-app"
        Que = "listar cada hallazgo sin dato y tapar los incumplimientos (seguimiento F20-00d)"
    },
    @{
        Nombre = "encuadre-fijo"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = '\(extent \* 3\.0\)\.clamp\(MIN_FRAMING_M, MAX_FRAMING_M\)'
        Reemplazo = 'MAX_FRAMING_M'
        Prueba = "a_small_finding_is_framed_up_close_and_a_long_one_from_afar"
        Paquete = "redes-app"
        Que = "llevar la camara siempre a 40 m del hallazgo (seguimiento F20-00d)"
    },
    @{
        Nombre = "extremo-suelto-callado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if gap > tolerance \{'
        Reemplazo = 'if gap > f64::INFINITY {'
        Destino = "integridad"
        Prueba = "a_pipe_end_away_from_its_node_is_a_loose_end"
        Que = "no informar el extremo de un tramo que no llega a su nodo (F20-12)"
    },
    @{
        Nombre = "puerto-libre-callado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if joined >= count \|\| declares_free_end\(n\) \{'
        Reemplazo = 'if true {'
        Destino = "integridad"
        Prueba = "a_free_port_is_reported_unless_the_plan_declares_a_free_end"
        Que = "no informar una boca libre en una valvula o accesorio (F20-12)"
    },
    @{
        Nombre = "extremo-libre-ignorado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = '\|\| declares_free_end\(n\) \{'
        Reemplazo = '|| false {'
        Destino = "integridad"
        Prueba = "a_free_port_is_reported_unless_the_plan_declares_a_free_end"
        Que = "informar la boca libre que el plan declara extremo_libre (F20-12)"
    },
    @{
        Nombre = "union-dn-callada"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if !port_dns\.iter\(\)\.any\(\|d\| \(d - f64::from\(dn\)\)\.abs\(\) < 0\.5\) \{'
        Reemplazo = 'if false {'
        Destino = "integridad"
        Prueba = "a_pipe_reaching_a_port_of_another_dn_or_material_without_a_reducer_is_reported"
        Que = "no informar un tubo de otro DN en la boca de un accesorio (F20-12)"
    },
    @{
        Nombre = "union-cuerpo-de-valvula"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'let material_not_compared = fitting\.is_none\(\) \|\|'
        Reemplazo = 'let material_not_compared = false &&'
        Destino = "integridad"
        Prueba = "a_valve_body_of_another_material_and_an_air_valve_on_a_wider_main_are_not_mismatches"
        Que = "comparar el material del cuerpo de una valvula con el del tubo (F20-12)"
    },
    @{
        Nombre = "duplicado-codigo-callado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if places\.len\(\) > 1 \{'
        Reemplazo = 'if places.len() > 99 {'
        Destino = "integridad"
        Prueba = "two_objects_with_one_code_or_one_family_at_one_place_are_duplicates"
        Que = "no informar dos objetos con el mismo codigo (F20-12)"
    },
    @{
        Nombre = "solape-callado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if overlap <= tolerance \|\| same_object \|\| joined\(p, a, b\) \{'
        Reemplazo = 'if true {'
        Destino = "integridad"
        Prueba = "a_piece_inside_another_that_no_pipe_joins_is_reported"
        Que = "no informar una pieza montada dentro de otra (F20-12)"
    },
    @{
        Nombre = "cruce-callado"
        Archivo = "crates/redes-core/src/validar/integrity.rs"
        Patron = 'if meet_at_a_node\(p, a, b, at, tolerance\) \{'
        Reemplazo = 'if true {'
        Destino = "integridad"
        Prueba = "two_pipes_of_one_network_crossing_without_a_node_are_reported"
        Que = "no informar dos tubos de la misma red que se cruzan sin nodo (F20-12)"
    },
    @{
        Nombre = "pendiente-sin-giro"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'let \(angle_deg, vertical_deg, legs\) = if heights \{'
        Reemplazo = 'let (angle_deg, vertical_deg, legs) = if false {'
        Destino = "integridad"
        Prueba = "a_change_of_slope_is_judged_like_a_turn_in_plan"
        Que = "no medir el cambio de pendiente: curva vertical sin juzgar (F20-12)"
    },
    @{
        Nombre = "giro-en-valvula-ignorado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = ' \|\| matches!\(piece\(n\), Some\(Piece::Ports \{ straight: true, \.\. \}\)\)'
        Reemplazo = ''
        Destino = "integridad"
        Prueba = "a_turn_at_a_valve_is_judged_and_one_inside_a_manhole_is_not"
        Que = "no juzgar el giro de los tubos en una valvula (F20-12)"
    },
    @{
        Nombre = "tolerancia-supuesta"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = '\(true, None\) => integrity::tolerance_missing\(cx, rule\),'
        Reemplazo = '(true, None) => check(p, 0.0, cx),'
        Destino = "integridad"
        Prueba = "without_the_project_tolerance_the_rules_that_need_it_say_so_once"
        Que = "suponer tolerancia 0 cuando el proyecto no la da (F20-12)"
    },
    @{
        Nombre = "piezas-sin-recetas"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '\(Family::Manhole, "inspeccion"\),'
        Reemplazo = ''
        Destino = "integridad"
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Que = "olvidar en la tabla de piezas una que su receta deja girar (F20-12)"
    },
    @{
        Nombre = "flexible-por-cuerdas"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'if self\.along_path\.contains\(&link\) \{'
        Reemplazo = 'if false {'
        Destino = "trazado"
        Prueba = "only_a_flexible_catalogue_lays_the_baked_pipe_along_its_drawn_path"
        Que = "tender el tubo flexible por cuerdas: corta la curva y el escalon (F20-14)"
    },
    @{
        Nombre = "te-sin-boca-abierta"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if let Some\(azimuth\) = open_branch \{'
        Reemplazo = 'if let Some(azimuth) = None::<f64> {'
        Prueba = "a_tee_short_of_its_branch_pipe_bakes_with_an_open_outlet"
        Paquete = "redes-core"
        Que = "hornear la te sin la boca del ramal que no tiene tubo (F20-14)"
    },
    @{
        Nombre = "respaldo-no-dato-en-nodo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Err\(FALLBACK_NOT_A_DATUM\.to_string\(\)\)'
        Reemplazo = 'Ok(Json::Null)'
        Todas = $true
        Prueba = "a_catalogue_fallback_that_is_not_a_datum_is_reported_not_a_panic"
        Paquete = "redes-core"
        Que = "dibujar sin valor un respaldo de catalogo que no es dato del objeto en un accesorio, sin decirlo (F15-10b)"
    },
    @{
        Nombre = "respaldo-no-dato-en-tramo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Err\(FALLBACK_NOT_A_DATUM\.to_string\(\)\),(\s*\}\)\s*\}\s*/// Whether the recipe reads)'
        Reemplazo = 'Ok(Json::Null),$1'
        Prueba = "a_catalogue_fallback_that_is_not_a_datum_is_reported_not_a_panic"
        Paquete = "redes-core"
        Que = "dibujar sin valor un respaldo de catalogo que no es dato del objeto en un tramo, sin decirlo (F15-10b)"
    },
    @{
        Nombre = "hallazgo-elegido-al-fondo"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'rows\.insert\(0, own\);'
        Reemplazo = 'rows.push(own);'
        Prueba = "the_chosen_finding_heads_the_list"
        Paquete = "redes-app"
        Que = "dejar el hallazgo elegido al fondo de la lista y no arriba (F20-12)"
    },
    @{
        Nombre = "tubo-detras-de-la-camara"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'if depth_start < near && depth_end < near \{'
        Reemplazo = 'if depth_start < near || depth_end < near {'
        Prueba = "a_piece_running_past_the_camera_is_cut_where_the_view_starts"
        Paquete = "redes-core"
        Que = "descartar entero el tubo comercial que pasa junto a la camara (F20-14)"
    },
    @{
        Nombre = "despiece-unidad-libre"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if row\.unit != unit \{'
        Reemplazo = 'if false {'
        Prueba = "a_breakdown_that_breaks_its_contract_says_where"
        Paquete = "redes-core"
        Que = "aceptar un despiece con otra unidad que la del contrato (F20-10)"
    },
    @{
        Nombre = "despiece-sin-obligatorios"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'let required = !item\.optional && item\.measure != Measure::NotCounted;'
        Reemplazo = 'let required = false;'
        Prueba = "a_breakdown_that_breaks_its_contract_says_where"
        Paquete = "redes-core"
        Que = "aceptar un despiece al que le falta un componente obligatorio (F20-10)"
    },
    @{
        Nombre = "despiece-sin-motivo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if !measured && item\.reason\.as_deref\(\)\.is_none_or\(\|r\| r\.trim\(\)\.is_empty\(\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_contract_without_reason_or_source_is_refused"
        Paquete = "redes-core"
        Que = "aceptar un componente sin_dato sin decir por que (F20-10)"
    },
    @{
        Nombre = "tubos-truncados"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = '\(length / laying - 1e-9\)\.ceil\(\)'
        Reemplazo = '(length / laying).floor()'
        Prueba = "a_run_takes_its_length_over_the_catalogue_pipe_length_rounded_up"
        Paquete = "redes-core"
        Que = "contar los tubos de un tramo por defecto y no por exceso (F20-11)"
    },
    @{
        Nombre = "tubos-sin-catalogo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if source != Some\(FROM_CATALOGUE\) \{'
        Reemplazo = 'if false {'
        Prueba = "without_the_catalogue_pipe_length_the_count_is_unknown_and_says_why"
        Paquete = "redes-core"
        Que = "contar tubos con la longitud generica de la receta, sin catalogo (F20-11)"
    },
    @{
        Nombre = "lista-mezcla-desconocidos"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'row\.quantity\.is_some\(\),\r?\n\s*\);'
        Reemplazo = 'true,);'
        Prueba = "the_bill_of_the_chain_is_the_sum_of_its_pieces"
        Paquete = "redes-core"
        Que = "sumar en una misma linea cantidades conocidas y desconocidas (F20-11)"
    },
    @{
        Nombre = "lista-sin-descripcion"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'row\.name\.clone\(\),(\r?\n\s*)row\.description\.clone\(\),'
        Reemplazo = 'row.name.clone(),$1String::new(),'
        Prueba = "the_bill_of_the_chain_is_the_sum_of_its_pieces"
        Paquete = "redes-core"
        Que = "sumar en una linea dos componentes de igual nombre y distinta descripcion (F20-11)"
    },
    @{
        Nombre = "lista-sin-clase-del-tramo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if out\.class\.is_none\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_run_takes_its_length_over_the_catalogue_pipe_length_rounded_up"
        Paquete = "redes-core"
        Que = "no agrupar los tubos por la clase del tramo (F20-11)"
    },
    @{
        Nombre = "despiece-inspector-decimales"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'quantity_text\(Some\(q\)\),'
        Reemplazo = 'q,'
        Prueba = "a_breakdown_line_reads_quantity_material_dn_class_and_source"
        Paquete = "redes-core"
        Que = "mostrar en el inspector 17.0 u en vez de 17 u (F20-11)"
    },
    @{
        Nombre = "inspector-peso-despiece-oculto"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if let Some\(weight\) = api::inspector::breakdown_weight_line\(&row\) \{'
        Reemplazo = 'if let Some(weight) = api::inspector::breakdown_weight_line(&row).filter(|_| false) {'
        Prueba = "the_inspector_weighs_a_component_like_the_bill_of_materials"
        Paquete = "redes-app"
        Que = "no mostrar en el inspector el peso de los componentes del despiece (F15-11d)"
    },
    @{
        Nombre = "inspector-peso-despiece-decimales"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'trimmed\(w\.tonnes, WEIGHT_DECIMALS\)'
        Reemplazo = 'trimmed(w.tonnes, 2)'
        Prueba = "the_inspector_weighs_a_component_like_the_bill_of_materials"
        Paquete = "redes-app"
        Que = "redondear el peso del componente a otro número que el de cantidades --grupo despiece (F15-11d)"
    },
    @{
        Nombre = "inspector-peso-despiece-sin-ambar"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'missing: true,'
        Reemplazo = 'missing: false,'
        Prueba = "the_inspector_weighs_a_component_like_the_bill_of_materials"
        Paquete = "redes-app"
        Que = "mostrar sin ámbar el peso que falta de un componente (F15-11d)"
    },
    @{
        Nombre = "cadena-sin-datos"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '    declare_demo_chain_structures\(p\)\?;'
        Reemplazo = ''
        Prueba = "every_object_of_the_chain_demo_has_a_recipe_with_its_data"
        Destino = "cadena_horneada"
        Que = "dejar sin datos de ejemplo los nueve objetos de la cadena que faltaban (F20-08b)"
    },
    @{
        Nombre = "cadena-ramal-sin-catalogo"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '"AX-001", "AX-002", "AX-003",'
        Reemplazo = ''
        Prueba = "the_northern_branch_turns_with_fittings_of_its_catalogue"
        Destino = "cadena_horneada"
        Que = "dejar el ramal norte de la cadena sin su catalogo: codos y tee sin fila del fabricante (F20-13b)"
    },
    @{
        Nombre = "cadena-codo-fuera-de-catalogo"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '"VL-202", \(756_535\.0, 9_786_655\.0\)'
        Reemplazo = '"VL-202", (756_505.0, 9_786_655.0)'
        Prueba = "the_northern_branch_turns_with_fittings_of_its_catalogue"
        Destino = "cadena_horneada"
        Que = "torcer el ramal del codo AX-003 a un angulo que el catalogo no publica (F20-13b)"
    },
    @{
        Nombre = "cadena-ramal-sin-clase"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '        declare_branch_pipe_class\(p, id\)\?;'
        Reemplazo = '        let _ = id;'
        Prueba = "the_northern_branch_turns_with_fittings_of_its_catalogue"
        Destino = "cadena_horneada"
        Que = "dejar los tubos del ramal norte sin clase: el catalogo no les da fila (F20-13b)"
    },
    @{
        Nombre = "cadena-sin-caserios"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '    hamlet_treatment_units\(&mut p\)\?;'
        Reemplazo = ''
        Prueba = "every_demo_treatment_unit_has_the_data_to_bake_on_its_floor"
        Destino = "planta_horneada"
        Que = "quitar de la cadena el septico, el FAFA y el Imhoff de los caserios (F20-13b)"
    },
    @{
        Nombre = "caserio-entrada-bajo-la-salida"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = 'below_top\(unit, h\.inlet_m\)'
        Reemplazo = 'below_top(unit, h.outlet_m - 0.5)'
        Prueba = "a_hamlet_unit_takes_its_inlet_above_its_outlet"
        Paquete = "redes-core"
        Que = "bajar la entrada de los caserios por debajo de su salida (F20-13b)"
    },
    @{
        Nombre = "parshall-sin-k"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"clave": "desnivel_salida"'
        Reemplazo = '"clave": "desnivel_de_salida"'
        Prueba = "every_new_recipe_agrees_with_the_registry"
        Destino = "cadena_horneada"
        Que = "no declarar en el registro el K de la tabla de la Parshall que pide la receta (F20-08b)"
    },
    @{
        Nombre = "purga-fuera-de-la-tuberia"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = 'VALVES_ON_A_MAIN: &\[&str\] = &\["aire", "purga"\]'
        Reemplazo = 'VALVES_ON_A_MAIN: &[&str] = &["aire"]'
        Prueba = "the_purge_valve_sits_on_its_main_with_its_own_dn"
        Destino = "cadena_horneada"
        Que = "tomar la purga como una valvula del DN de la linea y no montada en ella (F20-08b)"
    },
    @{
        Nombre = "purga-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '"retencion", "aire", "purga"\]'
        Reemplazo = '"retencion", "aire"]'
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas la purga que dibuja su receta (F20-08b)"
    },
    @{
        Nombre = "atributo-opcional-sin-diseno"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Ok\(v\) => \(Ok\(v\), ORIGIN_DESIGN\.to_string\(\)\),'
        Reemplazo = 'Ok(_) => site_fallback(key, when_missing),'
        Prueba = "an_optional_attribute_uses_the_design_or_says_it_is_the_recipe_shape"
        Paquete = "redes-core"
        Que = "dibujar siempre la forma de la receta aunque el diseno traiga la medida adaptable (F20-02)"
    },
    @{
        Nombre = "origenes-sin-control"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if optional != \(origins == 1\) \{'
        Reemplazo = 'if false {'
        Prueba = "an_optional_attribute_falls_back_only_to_a_shape_and_reports_its_origin"
        Paquete = "redes-core"
        Que = "aceptar una receta con atributo opcional que no dice de donde salio cada valor (F20-02)"
    },
    @{
        Nombre = "despiece-opcional-otro-motivo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = ' && item\.reason == row\.reason'
        Reemplazo = ''
        Prueba = "an_optional_counted_component_may_be_missing_only_with_the_contract_reason"
        Paquete = "redes-core"
        Que = "aceptar anillos sin cantidad con un motivo que no es el del contrato (F20-02)"
    },
    @{
        Nombre = "inspector-forma-sin-ambar"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'generic: !origin_is_sourced\(&origin\),'
        Reemplazo = 'generic: false,'
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar la forma de la receta como si fuera dato del diseno (F20-02)"
    },
    @{
        Nombre = "forma-sin-fuente-callada"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if is_unsourced_shape\(source\) \{'
        Reemplazo = 'if false {'
        Prueba = "an_optional_attribute_uses_the_design_or_says_it_is_the_recipe_shape"
        Paquete = "redes-core"
        Que = "no decir que una forma de la receta no tiene fuente (consejo 30/11, F20-02)"
    },
    @{
        Nombre = "inspector-forma-sin-metros"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\} else if param\.ends_with\("_m"\) \{'
        Reemplazo = '} else if false {'
        Prueba = "an_unsourced_shape_reads_amber_in_metres"
        Paquete = "redes-core"
        Que = "mostrar una forma sin fuente en metros como numero suelto (consejo 30/11, F20-02)"
    },
    @{
        Nombre = "tubo-sin-manguito-ni-brida"
        Archivo = "tools/blender/build_pipe.receta.json"
        Patron = '"termofusion", "electrofusion", "mecanica", "brida"\]'
        Reemplazo = '"termofusion"]'
        Prueba = "a_coupled_or_flanged_joint_of_the_catalogue_reaches_the_pipe"
        Paquete = "redes-core"
        Que = "no dibujar la junta de electrofusion, mecanica o brida que da el catalogo (F20-03)"
    },
    @{
        Nombre = "inspector-junta-pozo-sin-nombre"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\("connection_seal", "junta tubo[^"]*pozo"\),'
        Reemplazo = ''
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar la junta tubo-pozo con su nombre interno en el inspector (F20-03)"
    },
    @{
        Nombre = "pozo-junta-supuesta"
        Archivo = "tools/blender/build_manhole.receta.json"
        Patron = '"clave": "junta_conexion", "si_falta": \{ "desde": "sin_dato" \}'
        Reemplazo = '"clave": "junta_conexion", "si_falta": { "desde": "forma", "valor": "anillo" }'
        Prueba = "an_optional_attribute_uses_the_design_or_says_it_is_the_recipe_shape"
        Paquete = "redes-core"
        Que = "contar una junta tubo-pozo que el diseno no declara (consejo 30/11, F20-03)"
    },
    @{
        Nombre = "tubo-largo-pead-con-fuente"
        Archivo = "tools/blender/build_pipe.receta.json"
        Patron = '"sin_fuente_en": \["pead", '
        Reemplazo = '"sin_fuente_en": ['
        Todas = $true
        Prueba = "only_the_unsourced_lengths_of_the_shape_table_are_amber"
        Paquete = "redes-core"
        Que = "dar por con fuente la longitud de tubo PEAD de la receta (consejo 30/11, F20-03)"
    },
    @{
        Nombre = "camara-boca-sin-diseno"
        Archivo = "tools/blender/build_intake_break_chamber.receta.json"
        Patron = '"opening_size_mm": \{ "desde": "atributo_opcional", "clave": "diametro_tapa", "unidad": "mm", "si_falta": \{ "desde": "forma", "valor": 600, "unidad": "mm", "sin_fuente": true \} \}'
        Reemplazo = '"opening_size_mm": { "desde": "forma", "valor": 600, "unidad": "mm" }'
        Prueba = "a_chamber_opening_is_the_design_cover_size_or_the_sourced_shape"
        Paquete = "redes-core"
        Destino = "captacion_horneada"
        Que = "ignorar el diametro_tapa que declara el diseno de la camara rompe presion (F20-05)"
    },
    @{
        Nombre = "desarenador-purga-pvc"
        Archivo = "tools/blender/build_intake_desander.receta.json"
        Patron = '"purge_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"purge_material": { "desde": "forma", "valor": "pvc" }'
        Prueba = "every_intake_shape_without_a_source_is_amber_and_product_materials_have_no_value"
        Paquete = "redes-core"
        Destino = "captacion_horneada"
        Que = "inventar el material de la purga del desarenador (F20-05)"
    },
    @{
        Nombre = "caja-valvula-sin-profundidad"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '\.and_then\(\|_\| rim_minus_invert\(node\)\)'
        Reemplazo = '.map(|_| Json::Null)'
        Prueba = "a_valve_box_reads_the_depth_only_when_the_design_declares_it"
        Paquete = "redes-core"
        Que = "no leer la profundidad de la caja aunque el diseno la declare (F20-04)"
    },
    @{
        Nombre = "codo-forma-sin-ambar"
        Archivo = "tools/blender/build_elbow.receta.json"
        Patron = '"bend_radius_dn": \{ "desde": "forma", "valor": 1\.0, "sin_fuente": true \}'
        Reemplazo = '"bend_radius_dn": { "desde": "forma", "valor": 1.0 }'
        Prueba = "every_shape_of_the_fittings_without_a_source_is_amber"
        Paquete = "redes-core"
        Que = "dejar sin ambar una forma del codo que ninguna fuente respalda (F20-04)"
    },
    @{
        Nombre = "inspector-boca-bomba-sin-nombre"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\("pumper_outlet_dn_mm", "[^"]*"\),'
        Reemplazo = ''
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar la boca de bomba del hidrante con su nombre interno (F20-04)"
    },
    @{
        Nombre = "tubo-cercano-descartado"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \(wa, wb\) = \(wa\.lerp\(wb, t0\), wa\.lerp\(wb, t1\)\);'
        Reemplazo = 'let _ = (t0, t1);'
        Prueba = "a_pipe_that_reaches_behind_the_camera_is_still_a_tube_in_front_of_it"
        Paquete = "redes-core"
        Que = "teselar entero el tubo que pasa detras de la camara y perderlo de cerca (F20-04, TB-401)"
    },
    @{
        Nombre = "caja-valvula-origen-generico"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Ok\(depth\) => \(depth, ORIGIN_RIM_MINUS_INVERT\),'
        Reemplazo = 'Ok(depth) => (depth, ORIGIN_DESIGN),'
        Prueba = "a_valve_box_reads_the_depth_only_when_the_design_declares_it"
        Paquete = "redes-core"
        Que = "no decir que la profundidad de la caja es tapa - solera (consejo 01/12, F20-04)"
    },
    @{
        Nombre = "forma-sin-citar"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if let Some\(cited\) = cited_source\(source\) \{'
        Reemplazo = 'if let Some(cited) = None::<&str> {'
        Prueba = "the_valve_box_shapes_cite_their_source_and_the_wall_stays_amber"
        Paquete = "redes-core"
        Que = "no citar la fuente de las formas de la caja de valvula (consejo 01/12, F20-04)"
    },
    @{
        Nombre = "inspector-cita-en-ambar"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'generic: !origin_is_sourced\(&origin\),'
        Reemplazo = 'generic: true,'
        Prueba = "the_valve_box_depth_and_its_cited_shapes_are_not_amber"
        Paquete = "redes-core"
        Que = "mostrar en ambar la profundidad tapa - solera y las formas con fuente (consejo 01/12, F20-04)"
    },
    @{
        Nombre = "retencion-caja-callada"
        Archivo = "tools/blender/build_valve.py"
        Patron = '        undeclared_by_design\("caja_valvula"\)'
        Reemplazo = '        pass'
        Prueba = "a_check_valve_with_a_declared_box_says_it_goes_in_a_chamber"
        Paquete = "redes-core"
        Destino = "accesorios_horneados"
        Que = "callar la caja declarada de una retencion (consejo 01/12, F20-04)"
    },
    @{
        Nombre = "floculador-material-inventado"
        Archivo = "tools/blender/build_plant_flocculator.receta.json"
        Patron = '"baffle_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"baffle_material": { "desde": "forma", "valor": "polietileno" }'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "inventar el material de las pantallas del floculador (F20-06)"
    },
    @{
        Nombre = "filtro-forma-sin-ambar"
        Archivo = "tools/blender/build_plant_filter.receta.json"
        Patron = '"trough_crest_above_bed_m": \{ "desde": "forma", "valor": 0\.6, "unidad": "m", "sin_fuente": true \}'
        Reemplazo = '"trough_crest_above_bed_m": { "desde": "forma", "valor": 0.6, "unidad": "m" }'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "dejar sin ambar el borde de las canaletas de lavado, que ninguna fuente da (F20-06)"
    },
    @{
        Nombre = "inspector-tolva-sin-nombre"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\("hopper_length_m", "[^"]*"\),'
        Reemplazo = ''
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar el largo de la tolva con su nombre interno (F20-06)"
    },
    @{
        Nombre = "floculador-paso-sin-diseno"
        Archivo = "tools/blender/build_plant_flocculator.receta.json"
        Patron = '"baffle_gap_m": \{ "desde": "atributo_opcional", "clave": "paso_pantalla", "unidad": "m", "si_falta": (\{[^}]*\}) \}'
        Reemplazo = '"baffle_gap_m": $1'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "ignorar el paso_pantalla que declara el diseno y dibujar siempre la forma (consejo 01/12, F20-06)"
    },
    @{
        Nombre = "filtro-grava-sin-diseno"
        Archivo = "tools/blender/build_plant_filter.receta.json"
        Patron = '"gravel_depth_m": \{ "desde": "atributo_opcional", "clave": "espesor_grava", "unidad": "m", "si_falta": (\{[^}]*\}) \}'
        Reemplazo = '"gravel_depth_m": $1'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "ignorar el espesor_grava que declara el diseno y dibujar siempre la forma (consejo 01/12, F20-06)"
    },
    @{
        Nombre = "registro-sin-paso-pantalla"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"clave": "paso_pantalla"'
        Reemplazo = '"clave": "paso"'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "quitar paso_pantalla del registro del floculador (consejo 01/12, F20-06)"
    },
    @{
        Nombre = "registro-sin-espesor-grava"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"clave": "espesor_grava", "etiqueta": "Espesor de la grava de soporte"'
        Reemplazo = '"clave": "grava", "etiqueta": "Espesor de la grava de soporte"'
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "quitar espesor_grava del registro del filtro (consejo 01/12, F20-06)"
    },
    @{
        Nombre = "lecho-secado-capas-por-subtipo"
        Archivo = "tools/blender/build_plant_drying_bed.receta.json"
        Patron = ', y RNE OS\.090 \(Per[^)]*\)'
        Reemplazo = ''
        Todas = $true
        Prueba = "the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value"
        Paquete = "redes-core"
        Que = "citar las capas del lecho de secado sin la OS.090 (consejo 01/12, F20-06)"
    },
    @{
        Nombre = "tramo-delante-al-reves"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'Some\(if a_in_front \{ \(0\.0, t\) \} else \{ \(t, 1\.0\) \}\)'
        Reemplazo = 'Some(if a_in_front { (t, 1.0) } else { (0.0, t) })'
        Prueba = "the_in_front_range_keeps_exactly_the_stretch_beyond_the_near_plane"
        Paquete = "redes-core"
        Que = "quedarse con el trozo del tubo detras de la camara (consejo 01/12, F20-06, TB-401)"
    },
    @{
        Nombre = "registro-tanque-sin-dn-rebose"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"clave": "dn_rebose"'
        Reemplazo = '"clave": "dn_reb"'
        Prueba = "every_new_recipe_agrees_with_the_registry"
        Paquete = "redes-core"
        Destino = "cadena_horneada"
        Que = "quitar del registro del tanque el DN del rebose que lee su receta (F20-08)"
    },
    @{
        Nombre = "registro-otra-version"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = 'if file\.schema != SCHEMA \{'
        Reemplazo = 'if false {'
        Prueba = "a_malformed_registry_fails_with_a_typed_error"
        Paquete = "redes-core"
        Que = "leer un registro de familias de otra version (F15-03)"
    },
    @{
        Nombre = "registro-requerido-inexistente"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = '\.find\(\|r\| !attrs\.iter\(\)\.any\(\|a\| a\.key == r\.as_str\(\)\)\)'
        Reemplazo = '.find(|_| false)'
        Prueba = "a_malformed_registry_fails_with_a_typed_error"
        Paquete = "redes-core"
        Que = "aceptar un subtipo que pide un atributo que la familia no declara (F15-03)"
    },
    @{
        Nombre = "registro-prefijo-repetido"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = 'if earlier\.code_prefix == f\.code_prefix \{'
        Reemplazo = 'if false {'
        Prueba = "a_malformed_registry_fails_with_a_typed_error"
        Paquete = "redes-core"
        Que = "aceptar dos familias con el mismo prefijo de codigo (F15-03)"
    },
    @{
        Nombre = "registro-acceso-siempre-editable"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = 'Some\(k\) => lookup\(Access::from_key\(k\), &at, "acceso", k\)\?,'
        Reemplazo = 'Some(_) => Access::Editable,'
        Prueba = "the_embedded_registry_loads_with_its_47_families_and_321_subtypes"
        Paquete = "redes-core"
        Que = "perder el acceso derivado de un atributo del registro (F15-03)"
    },
    @{
        Nombre = "registro-forma-no-canonica"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '\{"clave": "diametro_interior", "etiqueta"'
        Reemplazo = '{ "clave": "diametro_interior",  "etiqueta"'
        Todas = $true
        Prueba = "the_registry_file_is_in_its_canonical_form"
        Paquete = "redes-core"
        Que = "dejar data/familias.json fuera de su forma canonica, con otro espaciado en un atributo (F15-03b)"
    },
    @{
        Nombre = "registro-canonico-sin-espacio"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = 'writer\.write_all\(b": "\)'
        Reemplazo = 'writer.write_all(b":")'
        Prueba = "the_registry_file_is_in_its_canonical_form"
        Paquete = "redes-core"
        Que = "escribir la forma canonica del registro sin el espacio tras la clave (F15-03b)"
    },
    @{
        Nombre = "tanque-rebose-sin-motivo"
        Archivo = "tools/blender/build_tank.receta.json"
        Patron = 'no declara el rebose \(dn_rebose\)'
        Reemplazo = 'no trae el dato'
        Prueba = "tank_accessories_appear_only_when_the_design_declares_them"
        Paquete = "redes-core"
        Destino = "cadena_horneada"
        Que = "callar que el rebose falta porque el diseno no declara dn_rebose (F20-08)"
    },
    @{
        Nombre = "inspector-ventilacion-sin-nombre"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\("vent_dn_mm", "[^"]*"\),'
        Reemplazo = ''
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar el DN de la ventilacion del tanque con su nombre interno (F20-08)"
    },
    @{
        Nombre = "forma-sin-procedencia"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '_ => return Some\("forma sin sin_fuente, fuente ni dibujo"\.into\(\)\),'
        Reemplazo = '_ => return None,'
        Prueba = "every_shape_says_where_it_comes_from"
        Paquete = "redes-core"
        Que = "aceptar una forma de receta que no dice de donde sale (consejo 01/12, F20-05)"
    },
    @{
        Nombre = "tabla-clave-sin-cita"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if unsourced_keys\.contains\(&key\) \{'
        Reemplazo = 'if true {'
        Prueba = "only_the_unsourced_lengths_of_the_shape_table_are_amber"
        Paquete = "redes-core"
        Que = "dejar en ambar la longitud de tubo que cita su ficha (consejo 01/12, F20-05)"
    },
    @{
        Nombre = "inspector-redondea"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'Shown::Metres => format!\("\{\} m", trimmed\(v, 6\)\),'
        Reemplazo = 'Shown::Metres => format!("{} m", trimmed(v, 2)),'
        Prueba = "small_recipe_values_are_not_rounded_into_others"
        Paquete = "redes-core"
        Que = "leer 0,005 m como 0.01 m en el inspector (consejo 01/12, F20-05)"
    },
    @{
        Nombre = "despiece-sin-material-callado"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'None => format!\("material \{SIN_DATO\}"\),'
        Reemplazo = 'None => String::new(),'
        Prueba = "a_breakdown_line_without_material_says_it_has_none"
        Paquete = "redes-core"
        Que = "callar el material que falta en una fila del despiece (consejo 01/12, F20-05)"
    },
    @{
        Nombre = "pieza-sin-catalogo-callada"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = 'Some\(rest\) if value == SIN_DATO => rest\.to_string\(\),'
        Reemplazo = 'Some(_) if value == SIN_DATO => String::new(),'
        Prueba = "ca06_a_piece_without_catalogue_reads_like_the_inspector"
        Destino = "lineas_de_pieza"
        Que = "dejar de decir sin especificacion de fabricante en un valor de una pieza sin catalogo (Paridad CLI-app, CA-06)"
    },
    @{
        Nombre = "medida-adaptable-mm-sin-metros"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '\|mm\| number\(mm / 1000\.0, shown\)'
        Reemplazo = '|mm| number(mm, shown)'
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Que = "mostrar una medida adaptable en mm sin pasarla a metros: 600 mm se leeria 600000 mm (Paridad CLI-app, CA-06)"
    },
    @{
        Nombre = "despiece-peso-perdido"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '    Some\(match row\.weight\(\)\? \{'
        Reemplazo = '    None::<()>?; Some(match row.weight()? {'
        Prueba = "ca06_a_breakdown_with_its_weight_reads_like_the_inspector"
        Destino = "lineas_de_pieza"
        Que = "perder el peso del componente en la linea del despiece del nucleo (Paridad CLI-app, CA-06)"
    },
    @{
        Nombre = "camara-escalones-siempre"
        Archivo = "tools/blender/build_intake_break_chamber.py"
        Patron = 'rungs = rung_shells\(p, g\) if p\["step_material"\] else \[\]'
        Reemplazo = 'rungs = rung_shells(p, g)'
        Prueba = "every_intake_pilot_is_one_closed_solid_per_part_with_its_material"
        Paquete = "redes-core"
        Destino = "captacion_horneada"
        Que = "dibujar escalones en la camara sin material_escalones declarado (consejo 01/12, F20-05)"
    },
    @{
        Nombre = "uasb-material-inventado"
        Archivo = "tools/blender/build_plant_uasb.receta.json"
        Patron = '"hood_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"hood_material": { "desde": "forma", "valor": "fibra_vidrio", "sin_fuente": true }'
        Prueba = "the_wastewater_units_have_no_invented_material_and_cite_the_inlet_height"
        Paquete = "redes-core"
        Que = "volver a dar fibra de vidrio a los separadores del UASB sin fuente (F20-07)"
    },
    @{
        Nombre = "laguna-anaerobia-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '    \(Family::Lagoon, "anaerobia"\),'
        Reemplazo = ''
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Paquete = "redes-core"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas la laguna anaerobia que dibuja su receta (F20-07)"
    },
    @{
        Nombre = "ptar-alimentacion-sin-cita"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'let origin = cited_source\(when_missing\)\.map_or\('
        Reemplazo = 'let origin = None::<&str>.map_or('
        Prueba = "the_wastewater_units_have_no_invented_material_and_cite_the_inlet_height"
        Paquete = "redes-core"
        Que = "no citar el RAS y la OS.090 cuando el diseno no da altura_alimentacion (consejo 01/12, F20-07)"
    },
    @{
        Nombre = "ptar-barra-sin-ambar"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '\} => \(Ok\(value\.clone\(\)\), ORIGIN_RECIPE_UNSOURCED\.to_string\(\)\),'
        Reemplazo = '} => (Ok(value.clone()), ORIGIN_RECIPE.to_string()),'
        Prueba = "the_wastewater_units_have_no_invented_material_and_cite_the_inlet_height"
        Paquete = "redes-core"
        Que = "no marcar en ambar la profundidad_barra que el diseno no da (consejo 01/12, F20-07)"
    },
    @{
        Nombre = "ficha-sin-familia-entera"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = '\.or_else\(\|\| covering\(WHOLE_FAMILY\)\)'
        Reemplazo = '.or(None)'
        Prueba = "a_known_subtype_resolves_with_the_status_of_its_header"
        Paquete = "redes-core"
        Que = "no abrir la ficha de toda la familia para un subtipo sin ficha propia (F20-09)"
    },
    @{
        Nombre = "ficha-idem-sin-heredar"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = 'if last\.starts_with\("[^"]*dem"\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_header_status_follows_idem_and_reads_the_review"
        Paquete = "redes-core"
        Que = "leer el estado de una fila 'idem' como texto y no como el de la fila de arriba (F20-09)"
    },
    @{
        Nombre = "ficha-subtipo-inexistente"
        Archivo = "crates/redes-cli/src/ficha.rs"
        Patron = '&& def\.ty\(s\)\.is_none\(\)'
        Reemplazo = '&& false'
        Prueba = "an_unknown_family_or_subtype_fails_as_an_argument"
        Paquete = "redes-cli"
        Destino = "ficha"
        Que = "aceptar en redes ficha un subtipo que el registro no tiene (F20-09)"
    },
    @{
        Nombre = "inspector-ficha-callada"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = 'Ok\(None\) => SheetLine::Missing\(NO_SHEET\.to_string\(\)\),'
        Reemplazo = 'Ok(None) => SheetLine::Missing(String::new()),'
        Prueba = "the_inspector_says_sin_ficha_when_no_sheet_covers_the_object"
        Paquete = "redes-app"
        Que = "callar en el inspector que el objeto no tiene ficha (F20-09)"
    },
    @{
        Nombre = "ficha-tema-por-familia"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = ' && self\.components\.iter\(\)\.any\(declares\)'
        Reemplazo = ''
        Prueba = "a_topic_sheet_opens_only_from_an_object_that_declares_its_component"
        Paquete = "redes-core"
        Que = "abrir la ficha de tema por la familia sola, sin que el objeto declare el componente (F20-09c)"
    },
    @{
        Nombre = "ficha-tema-otra-familia"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = 'self\.families\.iter\(\)\.any\(\|f\| f == family\)'
        Reemplazo = 'true'
        Prueba = "a_topic_sheet_opens_only_from_an_object_that_declares_its_component"
        Paquete = "redes-core"
        Que = "abrir la ficha de tema desde otra familia que tenga un atributo del mismo nombre (F20-09c)"
    },
    @{
        Nombre = "inspector-tema-callado"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = 'find_topic_sheets_in\(storage, dir, family, declared\)\.ok\(\)'
        Reemplazo = 'find_topic_sheets_in(storage, dir, family, declared).ok().filter(|_| false)'
        Prueba = "a_manhole_shows_the_joint_sheet_only_when_it_declares_its_joint"
        Paquete = "redes-app"
        Que = "no mostrar en el inspector la ficha de tema del componente que el objeto declara (F20-09c)"
    },
    @{
        Nombre = "septico-material-inventado"
        Archivo = "tools/blender/build_plant_septic_tank.receta.json"
        Patron = '"tee_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"tee_material": { "desde": "forma", "valor": "pvc", "sin_fuente": true }'
        Prueba = "the_septic_tank_draws_the_design_and_cites_the_ops_guide"
        Paquete = "redes-core"
        Que = "dar PVC a los tees del septico sin fuente (F20-07b)"
    },
    @{
        Nombre = "septico-reparto-sin-fuente"
        Archivo = "tools/blender/build_plant_septic_tank.receta.json"
        Patron = '"first_compartment_share": \{ "desde": "forma", "valor": 0\.6667, "fuente": "[^"]*" \}'
        Reemplazo = '"first_compartment_share": { "desde": "forma", "valor": 0.6667, "sin_fuente": true }'
        Prueba = "the_septic_tank_draws_the_design_and_cites_the_ops_guide"
        Paquete = "redes-core"
        Que = "perder la cita de OPS/CEPIS del reparto 2W y W del septico (F20-07b)"
    },
    @{
        Nombre = "septico-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '    \(Family::SewageSettler, "septico"\),'
        Reemplazo = ''
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Paquete = "redes-core"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas el septico que dibuja su receta (F20-07b)"
    },
    @{
        Nombre = "fafa-medio-sin-fuente"
        Archivo = "tools/blender/build_plant_septic_filter.receta.json"
        Patron = '"media_share": \{ "desde": "forma", "valor": 0\.85, "fuente": "[^"]*" \}'
        Reemplazo = '"media_share": { "desde": "forma", "valor": 0.85, "sin_fuente": true }'
        Prueba = "the_septic_filter_draws_the_design_and_cites_its_two_sources"
        Paquete = "redes-core"
        Que = "perder la cita del RAS 2000 del medio del filtro hasta el 85 % (F20-07b)"
    },
    @{
        Nombre = "fafa-medio-inventado"
        Archivo = "tools/blender/build_plant_septic_filter.receta.json"
        Patron = '"media_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"media_material": { "desde": "forma", "valor": "grava", "sin_fuente": true }'
        Prueba = "the_septic_filter_draws_the_design_and_cites_its_two_sources"
        Paquete = "redes-core"
        Que = "dar grava al medio del filtro anaerobio sin que el diseno lo diga (F20-07b)"
    },
    @{
        Nombre = "fafa-largo-inventado"
        Archivo = "tools/blender/build_plant_septic_filter.receta.json"
        Patron = '"filter_length_m": \{ "desde": "atributo", "clave": "largo_filtro", "unidad": "m" \}'
        Reemplazo = '"filter_length_m": { "desde": "forma", "valor": 1.5, "unidad": "m", "sin_fuente": true }'
        Prueba = "the_septic_filter_draws_the_design_and_cites_its_two_sources"
        Paquete = "redes-core"
        Que = "dibujar el filtro con un largo de la receta y no el largo_filtro del diseno (F20-07b)"
    },
    @{
        Nombre = "imhoff-rango-como-valor"
        Archivo = "tools/blender/build_plant_imhoff_tank.receta.json"
        Patron = '"slot_m": \{ "desde": "atributo_opcional", "clave": "abertura_ranura", "unidad": "m", "si_falta": \{ "desde": "forma", "valor": 0\.2, "unidad": "m", "sin_fuente": true \} \}'
        Reemplazo = '"slot_m": { "desde": "forma", "valor": 0.2, "unidad": "m", "fuente": "OS.090 5.4.2.2 d" }'
        Prueba = "the_imhoff_tank_draws_the_design_and_its_ranges_are_never_a_value"
        Paquete = "redes-core"
        Que = "tomar un valor del rango 0,15-0,20 m de la OS.090 como si fuera la ranura citada (F20-07b)"
    },
    @{
        Nombre = "imhoff-toma-sin-fuente"
        Archivo = "tools/blender/build_plant_imhoff_tank.receta.json"
        Patron = '"sludge_intake_rise_m": \{ "desde": "forma", "valor": 0\.15, "unidad": "m", "fuente": "[^"]*" \}'
        Reemplazo = '"sludge_intake_rise_m": { "desde": "forma", "valor": 0.15, "unidad": "m", "sin_fuente": true }'
        Prueba = "the_imhoff_tank_draws_the_design_and_its_ranges_are_never_a_value"
        Paquete = "redes-core"
        Que = "perder la cita de la toma de lodos 15 cm sobre el fondo (F20-07b)"
    },
    @{
        Nombre = "fafa-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '    \(Family::SewageSettler, "septico_con_filtro"\),'
        Reemplazo = ''
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Paquete = "redes-core"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas el septico con filtro que dibuja su receta (F20-07b)"
    },
    @{
        Nombre = "imhoff-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '    \(Family::SewageSettler, "imhoff"\),'
        Reemplazo = ''
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Paquete = "redes-core"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas el tanque Imhoff que dibuja su receta (F20-07b)"
    },
    @{
        Nombre = "percolador-mano-sin-fuente"
        Archivo = "tools/blender/build_plant_trickling_filter.receta.json"
        Patron = '"hand_placed_depth_m": \{ "desde": "forma", "valor": 0\.3, "unidad": "m", "fuente": "[^"]*" \}'
        Reemplazo = '"hand_placed_depth_m": { "desde": "forma", "valor": 0.3, "unidad": "m", "sin_fuente": true }'
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "perder la cita del medio colocado a mano 30 cm sobre los desagues (F20-07b paso 4)"
    },
    @{
        Nombre = "percolador-minimo-como-valor"
        Archivo = "tools/blender/build_plant_trickling_filter.receta.json"
        Patron = '"arm_clearance_m": \{ "desde": "forma", "valor": 0\.3, "unidad": "m", "sin_fuente": true \}'
        Reemplazo = '"arm_clearance_m": { "desde": "forma", "valor": 0.15, "unidad": "m", "fuente": "RAS 2000 E.4.6.3.4" }'
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "tomar el minimo de 15 cm bajo los brazos del RAS como si fuera un valor citado (F20-07b paso 4)"
    },
    @{
        Nombre = "percolador-brazos-inventados"
        Archivo = "tools/blender/build_plant_trickling_filter.receta.json"
        Patron = '"arm_count": \{ "desde": "atributo_opcional", "clave": "numero_brazos", "si_falta": \{ "desde": "forma", "valor": 2, "sin_fuente": true \} \}'
        Reemplazo = '"arm_count": { "desde": "forma", "valor": 2 }'
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "dibujar siempre dos brazos sin leer numero_brazos del diseno ni decirlo en ambar (F20-07b paso 4)"
    },
    @{
        Nombre = "percolador-pozos-inventados"
        Archivo = "tools/blender/build_plant_trickling_filter.receta.json"
        Patron = '"vent_well_count": \{ "desde": "atributo_opcional", "clave": "numero_pozos_ventilacion", "si_falta": \{ "desde": "sin_dato" \} \}'
        Reemplazo = '"vent_well_count": { "desde": "atributo_opcional", "clave": "numero_pozos_ventilacion", "si_falta": { "desde": "forma", "valor": 2, "sin_fuente": true } }'
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "dibujar dos pozos de ventilacion cuando el diseno no dice cuantos tiene el filtro (F20-07d, D92)"
    },
    @{
        Nombre = "percolador-pozos-material-inventado"
        Archivo = "tools/blender/build_plant_trickling_filter.receta.json"
        Patron = '"vent_well_material": \{ "desde": "sin_dato" \}'
        Reemplazo = '"vent_well_material": { "desde": "atributo", "clave": "material" }'
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "dar a los pozos de ventilacion el material del muro, que ninguna fuente les da (F20-07d)"
    },
    @{
        Nombre = "percolador-pozos-sin-atributo"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '\{"clave": "numero_pozos_ventilacion", [^}]*\},'
        Reemplazo = ''
        Prueba = "the_trickling_filter_draws_the_design_and_cites_only_the_hand_placed_layer"
        Paquete = "redes-core"
        Que = "leer numero_pozos_ventilacion sin que el registro de la familia lo declare (F20-07d, D92)"
    },
    @{
        Nombre = "percolador-sin-pieza"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = '    \(Family::TricklingFilter, "tasa_baja"\),'
        Reemplazo = ''
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Paquete = "redes-core"
        Destino = "integridad"
        Que = "olvidar en la tabla de piezas el filtro percolador que dibuja su receta (F20-07b paso 4)"
    },
    @{
        Nombre = "percolador-respaldo-cilindro"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '    Family::GreaseTrap,\r?\n    Family::TricklingFilter,'
        Reemplazo = '    Family::GreaseTrap,'
        Prueba = "a_trickling_filter_without_its_piece_is_drawn_from_its_declared_plan"
        Paquete = "redes-core"
        Destino = "piezas_de_respaldo"
        Que = "dibujar el filtro percolador sin pieza como un cilindro de diametro de dibujo y no con su planta declarada (F20-07b paso 4)"
    },
    @{
        Nombre = "percolador-fuera-del-caserio"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '            \("profundidad_lecho", 1\.5\),'
        Reemplazo = ''
        Prueba = "every_demo_treatment_unit_has_the_data_to_bake_on_its_floor"
        Paquete = "redes-core"
        Destino = "planta_horneada"
        Que = "dejar el filtro percolador de la cadena demo sin la profundidad del lecho que su receta pide (F20-07b paso 4)"
    },
    @{
        Nombre = "imhoff-etiqueta-ranura"
        Archivo = "crates/redes-core/src/piece_labels.rs"
        Patron = '    \("slot_m", "abertura de la ranura del sedimentador"\),'
        Reemplazo = ''
        Prueba = "adaptable_measures_say_whether_the_design_gave_them"
        Paquete = "redes-core"
        Que = "mostrar en el inspector el nombre interno slot_m del Imhoff (F20-07b)"
    },
    @{
        Nombre = "tanque-colocacion-ambar"
        Archivo = "tools/blender/build_tank.receta.json"
        Patron = '"accessory_azimuth_deg": \{ "desde": "forma", "valor": 90\.0, "unidad": "deg", "dibujo": true \}'
        Reemplazo = '"accessory_azimuth_deg": { "desde": "forma", "valor": 90.0, "unidad": "deg", "sin_fuente": true }'
        Prueba = "the_tank_accessories_placement_is_a_drawing_choice_not_an_amber_shape"
        Paquete = "redes-core"
        Destino = "cadena_horneada"
        Que = "volver a dar la posicion de los accesorios del tanque como medida en ambar (consejo 01/12, F20-08)"
    },
    @{
        Nombre = "tanque-rebose-sin-clave"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '\.ok_or_else\(\|\| key\.to_string\(\)\)\?;'
        Reemplazo = '.ok_or_else(String::new)?;'
        Prueba = "a_tank_without_its_overflow_level_is_not_baked_and_names_the_key"
        Paquete = "redes-core"
        Destino = "cadena_horneada"
        Que = "no nombrar cota_rebose cuando el tanque no la trae (consejo 01/12, F20-08, Q2)"
    },
    @{
        Nombre = "aforador-funcion-deducida"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = '_ => SIN_DATO\.to_string\(\),'
        Reemplazo = '_ => "mezcla".to_string(),'
        Prueba = "a_flume_shows_the_function_the_design_declares_or_a_dash"
        Paquete = "redes-core"
        Que = "dar a la Parshall una funcion que el diseno no declara (consejo 01/12, F20-08, Q3)"
    },
    @{
        Nombre = "compartida-con-mano"
        Archivo = "crates/redes-core/src/port_frame.rs"
        Patron = 'std::cmp::Ordering::Greater => i,'
        Reemplazo = 'std::cmp::Ordering::Greater => j,'
        Prueba = "a_left_and_a_right_elbow_are_one_piece_turned"
        Paquete = "redes-core"
        Que = "dar a un codo a la derecha otra pieza que al de la izquierda (F20-13)"
    },
    @{
        Nombre = "compartida-material-escrito"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Json::String\(text\) if key == "material" =>'
        Reemplazo = 'Json::String(text) if key == "material_no" =>'
        Prueba = "a_piece_on_a_line_is_the_same_however_a_project_writes_it"
        Paquete = "redes-core"
        Que = "dar otra clave al codo que un proyecto escribe PVC y otro pvc (F20-13)"
    },
    @{
        Nombre = "compartida-sin-ancla-boca"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = '    crate::port_frame::NEUTRAL_PORT,\r?\n'
        Reemplazo = ''
        Prueba = "every_port_has_its_anchor_on_its_axis_pointing_to_its_pipe"
        Paquete = "redes-core"
        Destino = "accesorios_horneados"
        Que = "perder las anclas boca__N de codos y tees: el tubo no nace en su boca (F20-13)"
    },
    @{
        Nombre = "compartida-sin-copiar"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = '\.filter\(\|k\| !in_project\(k\) && shared\.has\(k\)\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "two_projects_draw_the_same_shared_elbow_without_blender"
        Paquete = "redes-cli"
        Destino = "biblioteca_compartida"
        Que = "no tomar de la biblioteca compartida el codo que otro proyecto ya horneo (F20-13)"
    },
    @{
        Nombre = "pieza-propia-sin-tolerancia"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = '\(declared - measured\)\.abs\(\) <= \(VOLUME_TOLERANCE_REL \* measured\.abs\(\)\)\.max\(VOLUME_TOLERANCE_M3\)'
        Reemplazo = 'true'
        Prueba = "a_volume_is_checked_within_the_stated_tolerance"
        Que = "aceptar cualquier volumen declarado de una pieza propia (F20-15)"
    },
    @{
        Nombre = "pieza-propia-piso-grande"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'pub const VOLUME_TOLERANCE_M3: f64 = 1e-6;'
        Reemplazo = 'pub const VOLUME_TOLERANCE_M3: f64 = 0.0001;'
        Prueba = "a_small_part_declared_wrong_is_caught_by_the_floor"
        Que = "volver al piso de 0,0001 m3, que oculta un vastago mal declarado (consejo de F20-15, Q1)"
    },
    @{
        Nombre = "pieza-propia-sin-piso"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = '\.max\(VOLUME_TOLERANCE_M3\)'
        Reemplazo = '.max(0.0)'
        Todas = $true
        Prueba = "a_small_part_declared_wrong_is_caught_by_the_floor"
        Que = "quitar el piso de 1 cm3 y exigir solo el 0,5 % (consejo de F20-15, Q1)"
    },
    @{
        Nombre = "pieza-propia-piezas-fraccionarias"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = '\.filter\(\|n\| \*n < 1\.0 \|\| n\.fract\(\) != 0\.0\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "an_object_without_declared_pieces_is_one_piece_only_in_a_pieces_row"
        Que = "aceptar redes_piezas que no es un entero de piezas (consejo de F20-15, Q2)"
    },
    @{
        Nombre = "malla-solo-aristas-sueltas"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'uses\.values\(\)\.filter\(\|n\| \*\*n != 2\)\.count\(\)'
        Reemplazo = 'uses.values().filter(|n| **n == 1).count()'
        Prueba = "an_edge_used_by_more_than_two_faces_is_not_closed"
        Que = "contar solo las aristas sueltas y no las de tres o mas caras (consejo de F20-15)"
    },
    @{
        Nombre = "malla-soldadura-por-redondeo"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'for dx in -1\.\.=1 \{'
        Reemplazo = 'for dx in 0..=0 {'
        Prueba = "copies_of_a_vertex_across_a_rounding_boundary_are_welded"
        Que = "soldar solo dentro de la misma celda: dos copias de un vertice a ambos lados del limite quedan separadas (consejo de F20-15)"
    },
    @{
        Nombre = "despiece-cifras-pequenas"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'Some\(v\) if v\.abs\(\) >= 0\.1 =>'
        Reemplazo = 'Some(v) if true =>'
        Prueba = "a_small_nonzero_volume_never_reads_as_zero"
        Que = "mostrar un volumen pequeno como 0.000 (consejo de F20-15)"
    },
    @{
        Nombre = "horneado-temporal-sin-pid"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'cache\.join\(format!\("\{key\}\.tmp\.\{pid\}\.\{ext\}"\)\)'
        Reemplazo = '{ let _ = pid; cache.join(format!("{key}.tmp.{ext}")) }'
        Prueba = "two_bakes_stage_the_same_piece_under_different_names"
        Paquete = "redes-cli"
        Que = "nombrar igual el temporal de Blender en dos horneados a la vez (consejo de F20-15)"
    },
    @{
        Nombre = "pieza-propia-objeto-sin-declarar"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'Some\(part\) if !rows\.iter\(\)\.any\(\|r\| r\.name == part\) && !not_counted\.contains\(part\) => \{'
        Reemplazo = 'Some(part) if part.is_empty() => {'
        Prueba = "an_object_no_component_declares_is_undeclared"
        Que = "dejar pasar un objeto dibujado que el despiece no declara (F20-15)"
    },
    @{
        Nombre = "pieza-propia-componente-sin-objeto"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = '\.filter\(\|name\| !drawn\.contains\(name\)\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "a_component_with_no_object_is_reported"
        Que = "dejar pasar un componente declarado que no tiene objeto (F20-15)"
    },
    @{
        Nombre = "pieza-propia-malla-abierta"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'if unit == VOLUME_UNIT && !o\.closed\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "an_open_mesh_has_no_volume_to_count"
        Que = "contar el volumen de una malla abierta (F20-15)"
    },
    @{
        Nombre = "pieza-propia-sin-motivo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = '\.sin_despiece\s*\.clone\(\)'
        Reemplazo = '.sin_despiece.clone().filter(|_| false)'
        Todas = $true
        Prueba = "a_piece_without_breakdown_is_drawn_but_not_counted"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "dar el motivo generico de las recetas a una pieza propia sin despiece (F20-15)"
    },
    @{
        Nombre = "pieza-propia-despiece-perdido"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'breakdown: user_breakdown\.rows\.clone\(\),'
        Reemplazo = 'breakdown: Vec::new(),'
        Prueba = "without_a_layer_the_piece_enters_the_project_library_with_its_breakdown"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "no guardar en el manifiesto el despiece valido de una pieza propia (F20-15)"
    },
    @{
        Nombre = "compartida-sin-cerrojo"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let _lock = storage\.lock\(path\)\?;'
        Reemplazo = 'let _lock = ();'
        Prueba = "concurrent_publishers_keep_each_others_pieces"
        Paquete = "redes-core"
        Que = "actualizar el manifiesto compartido sin cerrojo: dos proyectos se pisan las piezas (consejo de F20-13, B1)"
    },
    @{
        Nombre = "compartida-sin-releer"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let mut manifest = Biblioteca::cargar_de\(storage, path\)\?;\r?\n        change\(&mut manifest\);'
        Reemplazo = "let mut manifest = Biblioteca::default();`n        change(&mut manifest);"
        Prueba = "concurrent_publishers_keep_each_others_pieces"
        Paquete = "redes-core"
        Que = "no releer el manifiesto bajo el cerrojo antes de fusionar (consejo de F20-13, B1)"
    },
    @{
        Nombre = "compartida-escritura-directa"
        Archivo = "crates/redes-core/src/atomic_file.rs"
        Patron = 'write_synced\(&staged, write\)\.and_then\(\|\(\)\| fs::rename\(&staged, path\)\)'
        Reemplazo = 'write_synced(path, write)'
        Prueba = "a_reader_never_sees_half_a_file"
        Paquete = "redes-core"
        Que = "escribir el manifiesto en su sitio y no por temporal y renombrado: un lector ve medio archivo (consejo de F20-13, B1)"
    },
    @{
        Nombre = "compartida-manifiesto-roto"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = 'match api::biblioteca::unreadable_manifest\(&root\) \{'
        Reemplazo = 'match None::<String> {'
        Prueba = "a_truncated_shared_manifest_warns_and_does_not_break_the_bake"
        Paquete = "redes-cli"
        Destino = "biblioteca_compartida"
        Que = "usar una biblioteca compartida con el manifiesto truncado (consejo de F20-13, B3)"
    },
    @{
        Nombre = "compartida-sin-catalogo"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '\.is_some_and\(\|line\| line != NO_MANUFACTURER_SPEC\)'
        Reemplazo = '.is_some()'
        Prueba = "a_shared_piece_without_a_catalogue_row_says_so"
        Paquete = "redes-core"
        Que = "decir catalogo de una pieza compartida dibujada sin fila de catalogo (consejo de F20-13, B2)"
    },
    @{
        Nombre = "compartida-red-del-catalogo"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'Some\(declared\) if declared != network =>'
        Reemplazo = 'Some(declared) if false && declared != network =>'
        Prueba = "a_catalogue_declaring_another_network_is_refused"
        Paquete = "redes-cli"
        Destino = "biblioteca_compartida"
        Que = "hornear --catalogo para otra red que la que declara el catalogo (consejo de F20-13, Q3)"
    },
    @{
        Nombre = "cerrojo-cuenta-desde-que-llega"
        Archivo = "crates/redes-core/src/atomic_file.rs"
        Patron = 'self\.seen = token;\s*\n\s*self\.since = Instant::now\(\);'
        Reemplazo = 'self.seen = token;'
        Prueba = "a_lock_that_keeps_changing_hands_is_waited_on_past_the_timeout"
        Paquete = "redes-core"
        Que = "contar los 10 s del cerrojo desde que llega el que espera y no desde la ultima toma: una cola larga sale con E_IO_BLOQUEADO (F18-02d)"
    },
    @{
        Nombre = "cerrojo-ficha-sin-numero"
        Archivo = "crates/redes-core/src/atomic_file.rs"
        Patron = 'format!\("\{\}\.\{n\}", std::process::id\(\)\)'
        Reemplazo = 'format!("{}", std::process::id() + 0 * n as u32)'
        Prueba = "each_hold_names_its_process_with_a_token_of_its_own"
        Paquete = "redes-core"
        Que = "escribir solo el proceso en el cerrojo: dos tomas seguidas de un proceso parecen la misma y la cola sale con E_IO_BLOQUEADO (F18-02d)"
    },
    @{
        Nombre = "limpiar-con-otro-vivo"
        Archivo = "crates/redes-core/src/shared_cleanup.rs"
        Patron = 'if survey\.busy\(\) \{'
        Reemplazo = 'if false && survey.busy() {'
        Prueba = "with_another_process_at_work_only_dead_leftovers_go"
        Paquete = "redes-core"
        Que = "borrar huerfanas y piezas sin uso mientras otro redes hornea en la compartida (F20-13c)"
    },
    @{
        Nombre = "limpiar-cerrojo-retomado"
        Archivo = "crates/redes-core/src/shared_cleanup.rs"
        Patron = '_ => lock_owner\(storage, &leftover\.path\) == leftover\.owner,'
        Reemplazo = '_ => true,'
        Prueba = "a_lock_taken_again_since_the_survey_is_not_removed"
        Paquete = "redes-core"
        Que = "borrar un cerrojo que otro proceso tomo despues de la lista (F20-13c)"
    },
    @{
        Nombre = "limpiar-pieza-anotada"
        Archivo = "crates/redes-core/src/shared_cleanup.rs"
        Patron = 'CacheFile::Piece\(key\) if !listed\.contains\(key\)'
        Reemplazo = 'CacheFile::Piece(key) if !key.is_empty()'
        Prueba = "a_survey_finds_orphan_pieces_and_dead_leftovers_and_keeps_live_ones"
        Paquete = "redes-core"
        Que = "tomar por huerfana una pieza que el manifiesto anota (F20-13c)"
    },
    @{
        Nombre = "limpiar-sin-proyectos"
        Archivo = "crates/redes-cli/src/limpiar.rs"
        Patron = 'used\.extend\(nodes\.chain\(links\)\.flatten\(\)\.cloned\(\)\);'
        Reemplazo = 'let _ = (nodes, links);'
        Prueba = "cleaning_leaves_what_the_manifest_lists_and_the_projects_draw"
        Paquete = "redes-cli"
        Destino = "biblioteca_limpiar"
        Que = "no leer que piezas dibujan los proyectos: limpiar quita las que usan (F20-13c)"
    },
    @{
        Nombre = "limpiar-todos-muertos"
        Archivo = "crates/redes-cli/src/limpiar.rs"
        Patron = '\.contains\(&format!\("\\"\{pid\}\\""\)\)'
        Reemplazo = '.contains("ningun proceso se llama asi")'
        Prueba = "with_another_redes_at_work_only_dead_leftovers_go_and_it_warns"
        Paquete = "redes-cli"
        Destino = "biblioteca_limpiar"
        Que = "dar por muerto un proceso vivo: limpiar borra los temporales de un horneado en curso (F20-13c)"
    },
    @{
        Nombre = "teselas-lru-sin-presupuesto"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'if self\.used - freeable \+ bytes > self\.budget \{'
        Reemplazo = 'if false {'
        Prueba = "the_lru_keeps_its_budget_and_what_this_frame_draws"
        Que = "admitir una tesela aunque no quepa en el presupuesto de GPU (F21-06 B)"
    },
    @{
        Nombre = "teselas-lru-desaloja-lo-dibujado"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'r\.last_frame < frame && '
        Reemplazo = ''
        Prueba = "the_lru_keeps_its_budget_and_what_this_frame_draws"
        Que = "desalojar teselas que dibuja el frame actual (F21-06 B)"
    },
    @{
        Nombre = "subidas-sin-tope"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'count >= cap\.tiles \|\| '
        Reemplazo = ''
        Prueba = "the_upload_cap_spreads_the_tiles_over_frames"
        Que = "subir todas las teselas listas en un frame, sin tope (F21-06 B)"
    },
    @{
        Nombre = "seleccion-gpu-sin-origen"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = ' - a \* origin\.x - b \* origin\.y'
        Reemplazo = ''
        Prueba = "the_camera_view_sees_what_is_in_front_and_not_behind"
        Que = "dejar los planos del tronco de vision en coordenadas locales (F21-06 B)"
    },
    @{
        Nombre = "seleccion-gpu-sin-exageracion"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = '\(2\.0 \* tan_y\) \* k,'
        Reemplazo = '(2.0 * tan_y),'
        Prueba = "the_camera_view_sees_what_is_in_front_and_not_behind"
        Que = "no agrandar el error en pantalla con la exageracion vertical (F21-06 B)"
    },
    @{
        Nombre = "teselas-origen-en-f32"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = '\[\(p\.e - origin\.x\) as f32, \(p\.n - origin\.y\) as f32,'
        Reemplazo = '[p.e as f32 - origin.x as f32, p.n as f32 - origin.y as f32,'
        Prueba = "a_far_from_origin_terrain_keeps_its_millimetres"
        Que = "restar el origen UTM en f32 en vez de f64 (docs/15, F21-06 B)"
    },
    @{
        Nombre = "teselas-sin-trocear"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'if !current\.has_room_for_a_triangle\(limit\) \{'
        Reemplazo = 'if false {'
        Prueba = "no_tile_buffer_passes_a_small_device_limit"
        Que = "no partir una tesela que pasa el max_buffer_size del dispositivo (F21-06 B)"
    },
    @{
        Nombre = "respaldo-solapado"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = '\.filter\(\|&n\| !covered\(n\)\)'
        Reemplazo = '.filter(|_| true)'
        Prueba = "a_missing_tile_is_drawn_by_its_nearest_resident_ancestor_without_overlap"
        Que = "dibujar la antecesora de respaldo encima de sus descendientes (F21-06 B)"
    },
    @{
        Nombre = "normales-sin-quiebres"
        Archivo = "crates/redes-core/src/terrain/shading.rs"
        Patron = 'match self\.creases\.get\(&v\) \{'
        Reemplazo = 'match None::<&Crease> {'
        Prueba = "a_breakline_keeps_a_sharp_edge_in_the_normals"
        Que = "suavizar las normales a traves de las lineas de quiebre (F21-06 B)"
    },
    @{
        Nombre = "clase-cpu-como-integrada"
        Archivo = "crates/redes-app/src/detail.rs"
        Patron = 'wgpu::DeviceType::Cpu => DeviceClass::Software,'
        Reemplazo = 'wgpu::DeviceType::Cpu => DeviceClass::Integrated,'
        Prueba = "the_device_type_gives_the_class"
        Paquete = "redes-app"
        Que = "tomar el adaptador por software (WARP) por una tarjeta integrada (F21-11)"
    },
    @{
        Nombre = "detalle-sin-limites"
        Archivo = "crates/redes-app/src/detail.rs"
        Patron = 'class\.class_level\(\)\.min\(fits\)'
        Reemplazo = 'class.class_level()'
        Prueba = "reduced_limits_lower_the_start"
        Paquete = "redes-app"
        Que = "empezar en el detalle de la clase aunque los bueferes del dispositivo sean pequenos (F21-11)"
    },
    @{
        Nombre = "detalle-sin-histeresis"
        Archivo = "crates/redes-app/src/detail.rs"
        Patron = 'next < LEVELS\.len\(\) && self\.ceiling\.is_none_or\(\|\(too_slow, _\)\| next < too_slow\)'
        Reemplazo = 'next < LEVELS.len()'
        Prueba = "a_level_too_slow_is_not_retried_at_once"
        Paquete = "redes-app"
        Que = "volver enseguida al nivel de detalle que fue lento (F21-11)"
    },
    @{
        Nombre = "detalle-salta-con-un-frame"
        Archivo = "crates/redes-app/src/detail.rs"
        Patron = 'const SLOW_STREAK: u32 = 8;'
        Reemplazo = 'const SLOW_STREAK: u32 = 1;'
        Prueba = "the_detail_does_not_flicker"
        Paquete = "redes-app"
        Que = "bajar el detalle con un solo frame lento (F21-11)"
    },
    @{
        Nombre = "warp-sin-aviso"
        Archivo = "crates/redes-app/src/gpu_choice.rs"
        Patron = 'AdapterStatus::Found\(a\) if a\.class == DeviceClass::Software =>'
        Reemplazo = 'AdapterStatus::Found(a) if false && a.class == DeviceClass::Software =>'
        Prueba = "a_software_adapter_warns_and_starts_low"
        Paquete = "redes-app"
        Que = "no avisar al abrir con un adaptador por software (F21-11)"
    },
    @{
        Nombre = "sin-adaptador-sin-pintor"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if self\.adapter != AdapterStatus::Missing \{'
        Reemplazo = 'if true {'
        Prueba = "without_an_adapter_the_painter_draws"
        Paquete = "redes-app"
        Que = "seguir esperando la GPU sin pasar al pintor cuando no aparece adaptador (F21-11)"
    },
    @{
        Nombre = "helmert-marco-como-vector"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'RotationConvention::CoordinateFrame => -arcsec,'
        Reemplazo = 'RotationConvention::CoordinateFrame => arcsec,'
        Prueba = "psad56_to_wgs84_with_the_igm_ecuador_parameters_matches_proj"
        Que = "girar con el convenio de vector de posicion los parametros de marco de coordenadas (F21-10)"
    },
    @{
        Nombre = "kruger-un-termino"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'for \(j, a\) in self\.alpha\.iter\(\)\.enumerate\(\) \{'
        Reemplazo = 'for (j, a) in self.alpha.iter().enumerate().take(1) {'
        Prueba = "transverse_mercator_matches_the_ordnance_survey_worked_example_to_the_millimetre"
        Que = "cortar la serie de Kruger al primer termino (F21-10)"
    },
    @{
        Nombre = "kruger-dos-terminos"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'for \(j, a\) in self\.alpha\.iter\(\)\.enumerate\(\) \{'
        Reemplazo = 'for (j, a) in self.alpha.iter().enumerate().take(2) {'
        Prueba = "every_sample_point_matches_proj_within_the_oracle_tolerance"
        Que = "cortar la serie de Kruger a dos terminos: lejos del meridiano central se nota contra PROJ (RD-T14)"
    },
    @{
        Nombre = "latitud-de-origen-cero"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 't\.xi0 = t\.xi_eta\(chi0, 0\.0\)\.0;'
        Reemplazo = 't.xi0 = 0.0;'
        Prueba = "utm_and_the_magna_origins_match_proj"
        Que = "ignorar la latitud de origen de los origenes MAGNA-SIRGAS (F21-10)"
    },
    @{
        Nombre = "psad56-supuesto"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'declared\.ok_or_else\(\|\| \{'
        Reemplazo = 'declared.or(Some(TRANSFORMATIONS[0])).ok_or_else(|| {'
        Prueba = "psad56_without_a_declared_transformation_stops_and_names_the_options"
        Que = "suponer la transformacion del IGM cuando PSAD56 no la declara (F21-10)"
    },
    @{
        Nombre = "helmert-inversa-directa"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'if !reverse \{\r?\n\s+return std::array::from_fn'
        Reemplazo = 'if true { return std::array::from_fn'
        Prueba = "psad56_to_wgs84_with_the_igm_ecuador_parameters_matches_proj"
        Que = "aplicar la transformacion directa en el sentido inverso (F21-10)"
    },
    @{
        Nombre = "inspector-lat-lon-cruzadas"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'let \(lon, lat\) = crs\.to_geographic\(e, n\);'
        Reemplazo = 'let (lat, lon) = crs.to_geographic(e, n);'
        Prueba = "the_inspector_gets_latitude_and_longitude_on_the_project_datum"
        Que = "cruzar latitud y longitud en el inspector (F21-10)"
    },
    @{
        Nombre = "plan-sin-reproyectar"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'if incoming\.reprojection\.is_identity\(\) \{\r?\n\s+return;'
        Reemplazo = 'if true { return;'
        Prueba = "un_plan_en_psad56_se_reproyecta_con_la_transformacion_que_nombra"
        Destino = "ingesta"
        Que = "importar el plan sin reproyectar sus coordenadas (F21-10)"
    },
    @{
        Nombre = "proyecto-adopta-siempre"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'let adopts = p\.is_empty\(\) && !given\.keep_project_crs && !source\.is_geographic\(\);'
        Reemplazo = 'let adopts = !source.is_geographic();'
        Prueba = "un_plan_en_psad56_se_reproyecta_con_la_transformacion_que_nombra"
        Destino = "ingesta"
        Que = "que un proyecto con red adopte el CRS de la entrega en vez de reproyectarla (F21-10)"
    },
    @{
        Nombre = "grados-sin-comprobar"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\.filter\(\|\(_, e, n\)\| degrees\(\*e, \*n\) != geographic\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "un_plan_en_grados_da_e_crs_legible"
        Destino = "ingesta"
        Que = "aceptar grados bajo un CRS proyectado (F21-10)"
    },
    @{
        Nombre = "geojson-sin-reproyectar"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'let xy = \|x: f64, y: f64\| req\.to\.map_or\(\(x, y\), \|r\| r\.apply\(x, y\)\);'
        Reemplazo = 'let xy = |x: f64, y: f64| (x, y);'
        Prueba = "el_geojson_en_grados_lleva_lon_lat_y_longitudes_en_metros"
        Destino = "ingesta"
        Que = "exportar el GeoJSON con --crs sin mover las coordenadas (F21-10)"
    },
    @{
        Nombre = "dxf-sin-crs"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'd\.info\(crs_anchor, &format!\("\{CRS_INFO_PREFIX\}\{\}", p\.crs\)\);'
        Reemplazo = 'let _ = crs_anchor;'
        Prueba = "el_dxf_en_psad56_vuelve_al_mismo_sitio_y_declara_su_crs"
        Destino = "ingesta"
        Que = "no escribir el CRS en REDES_INFO del DXF (F21-10)"
    },
    @{
        Nombre = "proyecto-nuevo-supone-crs"
        Archivo = "crates/redes-cli/src/crear.rs"
        Patron = 'let Some\(flag\) = flag\.filter\(\|f\| !f\.trim\(\)\.is_empty\(\)\) else \{'
        Reemplazo = 'let Some(flag) = flag.filter(|f| !f.trim().is_empty()).or(Some("EPSG:32717")) else {'
        Prueba = "a_new_project_without_crs_is_e_crs_and_writes_nothing"
        Paquete = "redes-cli"
        Destino = "crs"
        Que = "suponer EPSG:32717 cuando proyecto nuevo no trae --crs (F21-10, D25)"
    },
    @{
        Nombre = "normales-en-8-bits"
        Archivo = "crates/redes-core/src/terrain/shading.rs"
        Patron = '\(v \* 32767\.0\)\.round\(\)'
        Reemplazo = '((v * 127.0).round() * 258.0)'
        Prueba = "a_packed_normal_keeps_a_hundredth_of_a_degree"
        Que = "volver a la precision de 8 bits de las normales, la del bandeado (F21-01)"
    },
    @{
        Nombre = "luz-sin-azimut"
        Archivo = "crates/redes-core/src/terrain_look.rs"
        Patron = '\[az\.sin\(\) \* alt\.cos\(\), az\.cos\(\) \* alt\.cos\(\), alt\.sin\(\)\]'
        Reemplazo = '[az.cos() * alt.cos(), az.sin() * alt.cos(), alt.sin()]'
        Prueba = "the_light_comes_from_the_north_west_at_45_degrees"
        Que = "medir el azimut de la luz desde el este y no desde el norte (F21-01)"
    },
    @{
        Nombre = "sombreado-siempre"
        Archivo = "crates/redes-core/src/terrain_look.rs"
        Patron = 'if !self\.shading \{'
        Reemplazo = 'if false {'
        Prueba = "a_slope_facing_the_light_is_brighter_than_one_facing_away"
        Que = "sombrear el terreno aunque el usuario apague el sombreado (F21-01)"
    },
    @{
        Nombre = "rampa-sin-tope"
        Archivo = "crates/redes-core/src/terrain_look.rs"
        Patron = '\(\(z - lo\) / \(hi - lo\)\)\.clamp\(0\.0, 1\.0\)'
        Reemplazo = '(z - lo) / (hi - lo)'
        Prueba = "the_user_sets_the_ramp_ends"
        Que = "no recortar la rampa fuera de la cota minima y maxima (F21-01)"
    },
    @{
        Nombre = "rampa-ignora-cotas-del-usuario"
        Archivo = "crates/redes-core/src/terrain_look.rs"
        Patron = 'let lo = self\.ramp_min\.unwrap_or\(terrain_range\.0\);'
        Reemplazo = 'let lo = terrain_range.0;'
        Prueba = "the_user_sets_the_ramp_ends"
        Que = "ignorar la cota minima que fija el usuario para la rampa (F21-01)"
    },
    @{
        Nombre = "uniforme-terreno-desordenado"
        Archivo = "crates/redes-core/src/terrain_look.rs"
        Patron = '\[AMBIENT as f32, DIRECT as f32, UNSHADED as f32, 0\.0\]'
        Reemplazo = '[DIRECT as f32, AMBIENT as f32, UNSHADED as f32, 0.0]'
        Prueba = "the_gpu_uniform_gives_the_painters_colour"
        Que = "dar a la GPU otra luz que al pintor (F21-01)"
    },
    @{
        Nombre = "aspecto-terreno-sin-guardar"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'match self\.apply\(api::Comando::AspectoTerreno \{ aspecto: look \}\) \{'
        Reemplazo = 'match Ok::<(), api::RedesError>(()) {'
        Prueba = "a_changed_terrain_look_is_saved_with_the_project"
        Paquete = "redes-app"
        Que = "no llevar al proyecto el aspecto del terreno que cambio el usuario (F21-01, F15-14c)"
    },
    @{
        Nombre = "terreno-gpu-sin-luz"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'let b = select\(u\.t_weights\.z, lit, u\.t_light\.w > 0\.5\);'
        Reemplazo = 'let b = u.t_weights.z;'
        Todas = $true
        Prueba = "the_gpu_pass_shades_the_terrain_by_the_light"
        Paquete = "redes-app"
        Que = "no sombrear el terreno en el pase GPU (F21-01)"
    }
    @{
        Nombre = "color-gpu-sin-codificar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'return select\(c, srgb_encode\(c\), u\.light\.w > 0\.5\);'
        Reemplazo = 'return c;'
        Prueba = "the_gpu_pass_shows_the_colours_of_the_painter"
        Paquete = "redes-app"
        Que = "escribir el color lineal en el destino no sRGB de Rune: la vista GPU sale mas oscura que el pintor (F21-01b)"
    }
    @{
        Nombre = "fondo-gpu-sin-codificar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'if encoded \{'
        Reemplazo = 'if false {'
        Prueba = "the_gpu_pass_shows_the_colours_of_the_painter"
        Paquete = "redes-app"
        Que = "borrar el lienzo con el color lineal: el fondo de la vista GPU no es el del pintor (F21-01b)"
    }
    @{
        Nombre = "ventana-obras-sin-descartar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'if \(works_distance\(i\.plan\) >= 0\.0\) \{\s*discard;\s*\}\s*return terrain_colour'
        Reemplazo = 'return terrain_colour'
        Prueba = "the_works_window_leaves_out_the_ground_over_the_works"
        Paquete = "redes-app"
        Que = "no descartar el terreno sobre las obras en el pase GPU (F21-09)"
    }
    @{
        Nombre = "ventana-obras-pipeline-de-siempre"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'pass\.set_pipeline\(&ground\.cut\);'
        Reemplazo = 'pass.set_pipeline(&ground.plain);'
        Prueba = "the_works_window_leaves_out_the_ground_over_the_works"
        Paquete = "redes-app"
        Que = "dibujar el terreno con el pipeline sin ventana aunque haya obras visibles (F21-09)"
    }
    @{
        Nombre = "zanja-sin-diametro"
        Archivo = "crates/redes-core/src/works_footprints.rs"
        Patron = 'let half_width = half_pipe \+ margin;'
        Reemplazo = 'let half_width = margin;'
        Prueba = "a_trench_follows_the_pipe_as_wide_as_it_plus_the_margin"
        Que = "zanja sin el diametro exterior del tubo (F21-09)"
    }
    @{
        Nombre = "huella-sin-giro"
        Archivo = "crates/redes-core/src/works_footprints.rs"
        Patron = 'axis: \[cos, sin\],'
        Reemplazo = 'axis: [1.0, 0.0],'
        Prueba = "a_baked_piece_gives_its_box_turned_with_it"
        Que = "no girar la huella de la pieza horneada (F21-09)"
    }
    @{
        Nombre = "huella-sin-margen"
        Archivo = "crates/redes-core/src/works_footprints.rs"
        Patron = 'half_length: \(extent\.hi\[0\] - extent\.lo\[0\]\) \* 0\.5 \+ margin,'
        Reemplazo = 'half_length: (extent.hi[0] - extent.lo[0]) * 0.5,'
        Prueba = "a_node_footprint_is_its_piece_grown_by_the_margin"
        Que = "huella del nodo sin el margen del usuario (F21-09)"
    }
    @{
        Nombre = "seleccion-sin-sus-tramos"
        Archivo = "crates/redes-core/src/works_footprints.rs"
        Patron = '\.filter\(\|l\| link_shown\(l\) && \(l\.from == n\.id \|\| l\.to == n\.id\)\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "the_scope_says_which_works"
        Que = "alrededor de la seleccion sin los tramos del nodo (F21-09)"
    }
    @{
        Nombre = "pintor-ignora-ventana"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'Some\(window\) => ground_pieces\(window, opts\.works_style, local\),'
        Reemplazo = 'Some(_) => vec![(local, 1.0)],'
        Prueba = "the_painter_draws_the_window_translucent_or_as_a_hole"
        Que = "el pintor dibuja el terreno sobre las obras visibles (F21-09)"
    }
    @{
        Nombre = "mascara-pierde-zanjas-finas"
        Archivo = "crates/redes-core/src/works_window.rs"
        Patron = 'half_width: f\.half_width\.max\(0\.75 \* self\.cell_m\),'
        Reemplazo = 'half_width: f.half_width,'
        Prueba = "the_mask_keeps_its_side_and_is_empty_without_works"
        Que = "no ensanchar la huella hasta la celda: una zanja fina se pierde con celdas gruesas (F21-09)"
    }
    @{
        Nombre = "ventana-translucida-sin-pase"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'tiles\.draw_overlapping\(&mut pass, mask\.min, hi\);'
        Reemplazo = ''
        Prueba = "the_works_window_is_translucent_by_default"
        Paquete = "redes-app"
        Que = "no dibujar el terreno translucido sobre las obras (F21-09b)"
    }
    @{
        Nombre = "ventana-translucida-opaca"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'uniform\[WINDOW_SLOT\] = TRANSLUCENT_ALPHA;'
        Reemplazo = 'uniform[WINDOW_SLOT] = 1.0;'
        Prueba = "the_works_window_is_translucent_by_default"
        Paquete = "redes-app"
        Que = "el terreno sobre las obras sale opaco (F21-09b)"
    }
    @{
        Nombre = "ventana-borde-en-escalera"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'mag_filter: wgpu::FilterMode::Linear,'
        Reemplazo = 'mag_filter: wgpu::FilterMode::Nearest,'
        Prueba = "the_works_window_edge_has_no_steps"
        Paquete = "redes-app"
        Que = "leer la mascara sin filtro: el borde vuelve a ir en escalera (F21-09c)"
    }
    @{
        Nombre = "mascara-sin-distancia"
        Archivo = "crates/redes-core/src/works_window.rs"
        Patron = 'let level = field_level\(shown\.signed_distance\(\[x, y\]\) / self\.cell_m\);'
        Reemplazo = 'let level = if shown.contains([x, y]) { 255 } else { 0 };'
        Prueba = "the_window_edge_follows_the_outline_between_cells"
        Que = "mascara de dentro/fuera en vez de distancia: bordes en escalera (F21-09c)"
    }
    @{
        Nombre = "pintor-tira-lo-de-fuera"
        Archivo = "crates/redes-core/src/works_window.rs"
        Patron = 'kept\.push\(beyond\);'
        Reemplazo = '{}'
        Prueba = "the_painter_cuts_a_triangle_along_the_trench"
        Que = "el pintor pierde el terreno de alrededor de la zanja (F21-09d)"
    }
    @{
        Nombre = "curvas-vertice-sin-clave"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = 'let key = if pa\.z == height \{'
        Reemplazo = 'let key = if false {'
        Prueba = "a_plane_gives_one_straight_line_per_level"
        Que = "un cruce en un vertice no enlaza la curva: se parte en trozos (F21-02)"
    }
    @{
        Nombre = "curvas-sin-encadenar"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = 'let forward = walk\(&segments, &at, &mut used, b\.0\);'
        Reemplazo = 'let forward: Vec<[f64; 2]> = Vec::new();'
        Prueba = "a_plane_gives_one_straight_line_per_level"
        Que = "los segmentos no se encadenan en polilineas (F21-02)"
    }
    @{
        Nombre = "curvas-padre-sin-simplificar"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = 'lines\.push\(\(run\.level, simplify\(&points, tolerance\)\)\);'
        Reemplazo = 'lines.push((run.level, points));'
        Prueba = "the_tiles_are_traced_once_and_kept"
        Que = "las teselas lejanas llevan las curvas a resolucion completa (F21-02)"
    }
    @{
        Nombre = "curvas-cache-otro-intervalo"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = '&& \(self\.interval_m - interval_m\.max\(MIN_INTERVAL_M\)\)\.abs\(\) < 1e-12'
        Reemplazo = ''
        Prueba = "the_tiles_are_traced_once_and_kept"
        Que = "la cache de curvas sirve para otro intervalo (F21-02)"
    }
    @{
        Nombre = "curvas-lejos-con-intermedias"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = 'metres_per_px <= INTERMEDIATE_MAX_METRES_PER_PX_PER_INTERVAL \* interval_m'
        Reemplazo = 'metres_per_px >= 0.0'
        Prueba = "far_tiles_show_only_the_index_lines"
        Que = "de lejos se dibujan tambien las intermedias (F21-02)"
    }
    @{
        Nombre = "curvas-gpu-sin-elevar"
        Archivo = "crates/redes-core/src/terrain_contours.rs"
        Patron = 'settings\.interval_m \+ lift_m\) as f32;'
        Reemplazo = 'settings.interval_m) as f32;'
        Prueba = "gpu_segments_put_the_index_lines_first"
        Que = "la curva no sube el error de la tesela y queda bajo su malla (F21-02)"
    }
    @{
        Nombre = "curvas-gpu-sin-dibujar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'contours\.draw\(&mut pass\);'
        Reemplazo = ''
        Prueba = "the_gpu_pass_draws_the_contours_where_the_terrain_says"
        Paquete = "redes-app"
        Que = "el pase GPU no dibuja las curvas (F21-02)"
    }
    @{
        Nombre = "curvas-dxf-sin-maestras"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'let \(layer, colour\) = if index \{'
        Reemplazo = 'let (layer, colour) = if false {'
        Prueba = "the_contours_go_to_their_layers_and_the_round_trip_holds"
        Que = "las curvas maestras no van a su capa del DXF (F21-02)"
    }
    @{
        Nombre = "calidad-espiga-solo-arriba"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = '\} else if lowest\[i\] - p\.z > spike_m \{'
        Reemplazo = '} else if false {'
        Prueba = "a_sink_is_a_spike_downwards_and_a_summit_on_a_slope_is_not"
        Que = "las espigas hacia abajo (un hoyo) no se avisan (F21-04)"
    }
    @{
        Nombre = "calidad-lado-fijo"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'if longest <= max_edge_m \{'
        Reemplazo = 'if longest <= DEFAULT_MAX_EDGE_M {'
        Prueba = "the_threshold_is_the_users"
        Que = "el lado maximo del usuario no cuenta: siempre 50 m (F21-04)"
    }
    @{
        Nombre = "calidad-quiebre-fuera-ignorado"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = '\.find\(\|p\| t\.z_at\(\*p\)\.is_none\(\)\)'
        Reemplazo = '.find(|_| false)'
        Prueba = "a_breakline_off_the_surface_is_warned"
        Que = "un quiebre fuera de la superficie no se avisa (F21-04)"
    }
    @{
        Nombre = "aligerado-pierde-la-cima"
        Archivo = "crates/redes-core/src/terrain.rs"
        Patron = 'if p\.z > self\.points\[\*high as usize\]\.z \{'
        Reemplazo = 'if false {'
        Prueba = "the_display_copy_never_loses_the_summit_or_the_sink"
        Que = "el aligerado de la vista guarda el primer punto de la celda y pierde la cima (F21-04)"
    }
    @{
        Nombre = "densidad-pintor-sin-tinte"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'colour = crate::terrain_quality::tint_sparse\(colour\);'
        Reemplazo = ''
        Prueba = "the_painter_marks_the_gap_and_leaves_the_rest_of_the_ground"
        Que = "el pintor no marca las zonas escasas de la capa Densidad (F21-04)"
    }
    @{
        Nombre = "densidad-gpu-sin-dibujar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'pass\.set_bind_group\(1, density, &\[\]\);\s*tiles\.draw\(&mut pass\);'
        Reemplazo = 'pass.set_bind_group(1, density, &[]);'
        Prueba = "the_gpu_pass_marks_the_sparse_zone_and_nothing_else"
        Paquete = "redes-app"
        Que = "el pase GPU no dibuja la capa Densidad (F21-04)"
    }
    @{
        Nombre = "calidad-sobre-sin-avisos"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'rep\.calidad\s*\.warnings\(\)\s*\.into_iter\(\)'
        Reemplazo = 'Vec::new().into_iter()'
        Prueba = "a_sparse_survey_imports_with_long_triangle_warnings_in_the_gap"
        Paquete = "redes-cli"
        Destino = "calidad_topografia"
        Que = "importar topografia no pone los avisos W_TOPO_* en el sobre (F21-04)"
    }
    @{
        Nombre = "escena-sin-histeresis"
        Archivo = "crates/redes-core/src/scene_lod.rs"
        Patron = 'let Some\(mut lod\) = previous\.map\(\|l\| l\.min\(LOD_FULL\)\) else \{'
        Reemplazo = 'let Some(mut lod) = None::<Lod> else {'
        Prueba = "hysteresis"
        Que = "cambiar de nivel en cuanto se cruza el umbral, sin histéresis (F21-12)"
    }
    @{
        Nombre = "escena-presupuesto-sin-foco"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'candidate\.priority \*= focus\.boost_at\(bounds\.centre\(\)\.map\(f64::from\)\);'
        Reemplazo = 'let _ = bounds;'
        Prueba = "the_budget_gives_the_detail_to_the_pivot_first"
        Que = "repartir el presupuesto de la escena sin dar prioridad al pivote (F21-12)"
    }
    @{
        Nombre = "escena-tubos-sin-version-gruesa"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'LOD_BOX => self\.coarse,'
        Reemplazo = 'LOD_BOX => self.mesh,'
        Prueba = "ca01_the_cells_of_vl110_draw_the_painters_full_pipe_close_up"
        Destino = "respaldo_visual"
        Que = "dibujar siempre los tubos finos en las celdas lejanas (F21-12; reapuntada en VR-04)"
    }
    @{
        Nombre = "celda-cercana-de-seis-caras"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'if level == LOD_FULL && batch\.near_triangles > 0 \{'
        Reemplazo = 'if level > LOD_FULL && batch.near_triangles > 0 {'
        Prueba = "ca01_the_cells_of_vl110_draw_the_painters_full_pipe_close_up"
        Destino = "respaldo_visual"
        Que = "el nivel cercano de la celda vuelve a dar la malla de seis caras (VR-04, CA-01)"
    }
    @{
        Nombre = "celda-cercana-sin-juntas"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'pub const NEAR_PIPE_LOD: u8 = 2;'
        Reemplazo = 'pub const NEAR_PIPE_LOD: u8 = 1;'
        Prueba = "ca01_the_cells_of_vl110_draw_the_painters_full_pipe_close_up"
        Destino = "respaldo_visual"
        Que = "armar los tubos cercanos de la escena a nivel 1, sin juntas ni doce caras (VR-04, CA-01)"
    }
    @{
        Nombre = "celda-cercana-fuera-del-presupuesto"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\.map\(\|level\| batch\.triangles_at\(level\)\),'
        Reemplazo = '.map(|level| batch.triangles_at(level.min(LOD_SIMPLE))),'
        Prueba = "ca01_under_a_lowered_budget_the_near_level_gives_way_far_from_the_pivot"
        Destino = "respaldo_visual"
        Que = "la celda no cuenta los triangulos de su malla cercana en el presupuesto (VR-04, CA-01)"
    }
    @{
        Nombre = "celdas-cercanas-sin-contar"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'plan\.near_batches \+= 1;'
        Reemplazo = 'plan.near_batches += 0;'
        Prueba = "ca01_under_a_lowered_budget_the_near_level_gives_way_far_from_the_pivot"
        Destino = "respaldo_visual"
        Que = "el plan no cuenta las celdas dibujadas en el nivel cercano (VR-04)"
    }
    @{
        Nombre = "celda-cercana-armada-al-cargar"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'if draws \{\r?\n(\s+)self\.near_runs\.push\(run\);'
        Reemplazo = 'if draws {
$1self.add_indexed(pipe.tris.iter().map(|t| (t.p, normal_of(t.p), [t.color[0], t.color[1], t.color[2]])));
$1self.near_runs.push(run);'
        Prueba = "ca04_a_new_scene_holds_no_near_mesh"
        Destino = "respaldo_visual"
        Que = "la malla cercana de toda la red se arma y se guarda en la escena al cargar (VR-04, CA-04)"
    }
    @{
        Nombre = "celda-cercana-de-otra-celda"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\.filter\(\|t\| self\.batch_grid\.cell_of\(&t\.p\) == usize::from\(batch\.grid_cell\)\);'
        Reemplazo = '.filter(|t| self.batch_grid.cell_of(&t.p) < GRID_SIDE * GRID_SIDE);'
        Prueba = "ca01_the_near_pipes_built_on_demand_are_the_ones_built_at_load"
        Destino = "respaldo_visual"
        Que = "la malla cercana de una celda trae los triangulos de sus tramos que caen en otras celdas (VR-04, CA-01)"
    }
    @{
        Nombre = "celda-cercana-sin-tope-por-plan"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'else if built == 0 \|\| built \+ triangles <= limits\.build_per_plan \{'
        Reemplazo = 'else if built == 0 || built + triangles <= limits.build_per_plan.max(u64::MAX) {'
        Prueba = "ca04_a_plan_builds_a_bounded_share_of_the_near_pipes"
        Destino = "respaldo_visual"
        Que = "un plan arma de golpe todas las mallas cercanas que pide, sin tope por cuadro (VR-04, CA-04)"
    }
    @{
        Nombre = "celda-cercana-sin-soltar"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\*kept = None;'
        Reemplazo = 'let _ = kept;'
        Prueba = "ca04_near_pipes_are_built_when_a_plan_draws_them_and_let_go_after"
        Destino = "respaldo_visual"
        Que = "la malla cercana de una celda no se suelta cuando el plan deja de dibujarla (VR-04, CA-04)"
    }
    @{
        Nombre = "celda-cercana-rearmada-en-cada-plan"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'memory\.near\[cell\] = Some\(Arc::clone\(&mesh\)\);'
        Reemplazo = 'memory.near[cell] = None;'
        Prueba = "ca04_near_pipes_are_built_when_a_plan_draws_them_and_let_go_after"
        Destino = "respaldo_visual"
        Que = "la malla cercana no se guarda entre planes y se vuelve a armar en cada cuadro (VR-04, CA-04)"
    }
    @{
        Nombre = "celda-cercana-sin-tope-de-memoria"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '&& resident \+ triangles > limits\.resident \{'
        Reemplazo = '&& resident + triangles > limits.resident.max(u64::MAX) {'
        Prueba = "scene3d::tests::ca04_the_near_pipes_kept_at_once_are_bounded"
        Que = "las mallas cercanas guardadas a la vez no tienen tope de memoria (VR-04, CA-04)"
    }
    @{
        Nombre = "celda-cercana-sin-peso-del-pivote"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'f64::from\(size\) \* options\.focus\.map_or\(1\.0, at_pivot\)'
        Reemplazo = 'f64::from(size) * options.focus.map_or(1.0, at_pivot).min(1.0)'
        Prueba = "scene3d::tests::ca04_the_near_pipes_kept_at_once_are_bounded"
        Que = "las mallas cercanas se reparten sin el peso del pivote (VR-04, CA-01)"
    }
    @{
        Nombre = "celda-cercana-de-otra-escena"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = ' \|\| self\.near_scene != scene_id \{'
        Reemplazo = ' {'
        Prueba = "scene3d::tests::the_near_pipes_of_a_scene_let_go_are_not_drawn_in_the_next"
        Que = "una memoria dibuja en una escena las mallas cercanas de otra de la misma forma (VR-04)"
    }
    @{
        Nombre = "celda-cercana-de-escena-sin-identidad"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'generation: SCENES_BUILT\.fetch_add\(1, Ordering::Relaxed\) \+ 1,'
        Reemplazo = 'generation: SCENES_BUILT.load(Ordering::Relaxed) + 1,'
        Prueba = "scene3d::tests::the_near_pipes_of_a_scene_let_go_are_not_drawn_in_the_next"
        Que = "todas las escenas llevan la misma identidad y la memoria no distingue la nueva de la soltada (VR-04)"
    }
    @{
        Nombre = "celda-cercana-primera-bajo-el-tope"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'if resident > 0 && resident \+ triangles > limits\.resident \{'
        Reemplazo = 'if resident + triangles > limits.resident {'
        Prueba = "scene3d::tests::ca04_the_near_cell_that_matters_most_is_drawn_even_over_the_bound"
        Que = "la celda de mayor prioridad se queda en seis caras si ella sola pasa el tope de memoria (VR-04, CA-04)"
    }
    @{
        Nombre = "cerca-sin-dibujar-en-la-gpu"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = '(\s+)draw_near_cells\(&mut pass, b, plan\);'
        Reemplazo = '$1let _ = draw_near_cells;'
        Prueba = "ca01_the_near_pipes_of_a_plan_are_uploaded_drawn_and_let_go"
        Paquete = "redes-app"
        Que = "el pase GPU no dibuja las mallas cercanas que trae el plan (VR-04, CA-01)"
    }
    @{
        Nombre = "cerca-sin-soltar-en-la-gpu"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'b\.near\.retain\(\|cell, held\| drawn\(\*cell, &held\.mesh\)\);'
        Reemplazo = 'b.near.retain(|cell, held| drawn(*cell, &held.mesh) || true);'
        Prueba = "ca01_the_near_pipes_of_a_plan_are_uploaded_drawn_and_let_go"
        Paquete = "redes-app"
        Que = "el pase GPU no suelta los buferes de una celda que el plan ya no dibuja de cerca (VR-04, CA-04)"
    }
    @{
        Nombre = "cerca-captura-sin-esperar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'let mut plans_left = if all \{ self\.scene\.batches\.len\(\) \} else \{ 1 \};'
        Reemplazo = 'let mut plans_left = if all { 1 } else { 1 };'
        Prueba = "ca04_near_pipes_come_a_share_per_frame_and_all_at_once_for_a_capture"
        Paquete = "redes-app"
        Que = "una captura no espera a todas las mallas cercanas antes de su cuadro (VR-04, CA-04)"
    }
    @{
        Nombre = "pared-de-tubo-cercano-facetada"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'let sides = if lod >= 2 \{'
        Reemplazo = 'let sides = if lod >= 3 {'
        Prueba = "ca02_the_near_pipe_wall_is_lit_radially_and_its_joints_flat"
        Destino = "respaldo_visual"
        Que = "la pared del tubo cercano vuelve a la normal de su cara (VR-04, CA-02)"
    }
    @{
        Nombre = "tapa-de-barra-con-normal-radial"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'mesh\.tri\(centro, p0, p1, m\);'
        Reemplazo = 'mesh.round_tri([centro, p0, p1], [p0, p0, p1].map(|q| [0, 1, 2].map(|k| q[k] - centro[k])), m);'
        Prueba = "ca02_the_round_fallback_pieces_are_lit_radially_and_their_caps_flat"
        Destino = "respaldo_visual"
        Que = "la tapa de una barra recibe normales radiales y pierde su arista viva (VR-04, CA-02)"
    }
    @{
        Nombre = "escena-sin-normal-por-esquina"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'match &t\.round \{'
        Reemplazo = 'match &None::<crate::parts::RoundCorners> {'
        Prueba = "ca02_the"
        Destino = "respaldo_visual"
        Que = "la escena ignora la normal de cada esquina de una pared redonda (VR-04, CA-02)"
    }
    @{
        Nombre = "pared-interior-iluminada-por-dentro"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'if towards_face < 0\.0 \{'
        Reemplazo = 'if false && towards_face < 0.0 {'
        Prueba = "ca02_the_round_fallback_pieces_are_lit_radially_and_their_caps_flat"
        Destino = "respaldo_visual"
        Que = "la normal de una pared interior mira hacia dentro del sólido, al revés de su cara (VR-04, CA-02)"
    }
    @{
        Nombre = "modelo-caja-sin-girar"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'offset: full\.apply\(self\.local\.min\),'
        Reemplazo = 'offset: full.offset,'
        Prueba = "a_model_goes_down_in_detail_like_a_piece"
        Que = "poner la caja del modelo fuera de su sitio (F21-12)"
    }
    @{
        Nombre = "modelo-sin-reducir"
        Archivo = "crates/redes-core/src/scene_lod.rs"
        Patron = 'if triangles <= SMALL_MODEL_TRIANGLES \|\|'
        Reemplazo = 'if true ||'
        Prueba = "a_heavy_model_gets_a_lighter_deterministic_level"
        Que = "dar al nivel simple de un modelo pesado su malla completa (F21-12)"
    }
    @{
        Nombre = "terreno-sin-foco"
        Archivo = "crates/redes-core/src/terrain/lod.rs"
        Patron = 'screen_error\(n\) \* view\.focus_boost\(&n\.bounds\)'
        Reemplazo = 'screen_error(n)'
        Prueba = "a_tight_budget_refines_the_pivot_first"
        Que = "refinar el terreno sin dar prioridad al pivote (F21-12)"
    }
    @{
        Nombre = "teselas-sin-orden-de-foco"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'tiles\.sort_by\(\|a, b\| weight\(b\)\.total_cmp\(&weight\(a\)\)\.then\(a\.node\.cmp\(&b\.node\)\)\);'
        Reemplazo = 'let _ = weight;'
        Prueba = "missing_tiles_stream_nearest_the_pivot_first"
        Que = "subir las teselas que faltan sin empezar por las del pivote (F21-12)"
    }
    @{
        Nombre = "escena-sin-nivel-de-detalle"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'detail: SceneDetail::of_level\(self\.detail\.triangle_budget, self\.detail\.tolerance_px\),'
        Reemplazo = 'detail: SceneDetail::REFERENCE,'
        Prueba = "the_detail_level_drives_the_network_levels"
        Paquete = "redes-app"
        Que = "elegir los niveles de la red sin el detalle del controlador (F21-12)"
    }
    @{
        Nombre = "modelo-reducido-cada-vez"
        Archivo = "crates/redes-app/src/modelos.rs"
        Patron = 'if let Some\(m\) = self\.reduced\.get\(&pieza\.id\) \{'
        Reemplazo = 'if let Some(m) = None::<&Malla> {'
        Prueba = "una_pieza_se_carga_una_sola_vez_para_varios_objetos"
        Paquete = "redes-app"
        Que = "reducir la malla de una pieza en cada reconstrucción (F21-12)"
    }
    @{
        Nombre = "ortofoto-sin-histeresis"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'view\.tolerance_px / HYSTERESIS'
        Reemplazo = 'view.tolerance_px * HYSTERESIS'
        Prueba = "hysteresis_holds_the_level_across_the_threshold"
        Que = "la ortofoto cambia de nivel en el umbral, sin histéresis (F21-03)"
    }
    @{
        Nombre = "ortofoto-sin-foco"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'screen_texel_px\(index, t, view\)\s*\*\s*view\s*\.lod\s*\.focus_boost\(&tile_bounds\(index, t, view\)\)'
        Reemplazo = 'screen_texel_px(index, t, view)'
        Prueba = "ortho_lod::tests::a_tight_budget_refines_the_pivot_first"
        Que = "refinar la ortofoto sin dar prioridad al pivote (F21-03)"
    }
    @{
        Nombre = "ortofoto-sin-suplente"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'drawn_by = index\.parent\(d\);'
        Reemplazo = 'drawn_by = None;'
        Prueba = "a_missing_tile_is_drawn_by_its_nearest_resident_ancestor"
        Que = "una tesela que no llegó queda en blanco en vez de dibujarla su antecesora (F21-03)"
    }
    @{
        Nombre = "ortofoto-en-puntos"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'lod\.pixels_per_radian \* device_px_per_point\.max\(0\.1\)'
        Reemplazo = 'lod.pixels_per_radian'
        Prueba = "the_photo_view_counts_device_pixels"
        Que = "elegir el nivel de la ortofoto por puntos y no por píxeles del dispositivo: a escala 2 se queda un nivel corta (F21-03k)"
    }
    @{
        Nombre = "ortofoto-caja-de-todo-el-terreno"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = '\.and_then\(\|h\| h\.of\(index, t\)\)'
        Reemplazo = '.and(None)'
        Prueba = "ground_far_below_the_eye_is_not_refined_as_if_near"
        Que = "dar a cada tesela de la ortofoto todo el rango de cotas del terreno y gastar las ranuras en suelo fuera de la vista (F21-03k)"
    }
    @{
        Nombre = "ortofoto-alturas-solo-primera-fila"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'for y in y0\.\.=y1 \{'
        Reemplazo = 'for y in y0..=y0 {'
        Prueba = "each_tile_knows_the_ground_under_it"
        Que = "contar un triángulo solo en la primera fila de teselas que toca (F21-03k)"
    }
    @{
        Nombre = "ortofoto-un-cuarto-de-la-cache"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = 'tile_cache_budget\(max_buffer_size\);'
        Reemplazo = 'tile_cache_budget(max_buffer_size) / 4;'
        Prueba = "the_photo_takes_as_much_as_the_terrain_cache_within_the_layers"
        Que = "volver a dar a la ortofoto un cuarto de la caché del terreno (91 ranuras): una vista cercana de montaña deja las laderas a 2,4 m/px (F21-03m)"
    }
    @{
        Nombre = "ortofoto-sin-tope-de-capas"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = '\.clamp\(8, max_layers\.max\(8\) as usize\)'
        Reemplazo = '.max(8)'
        Prueba = "the_photo_takes_as_much_as_the_terrain_cache_within_the_layers"
        Que = "pedir más ranuras de la ortofoto que capas tiene el dispositivo (F21-03m)"
    }
    @{
        Nombre = "ortofoto-alturas-sin-juntar-hijas"
        Archivo = "crates/redes-core/src/ortho_lod.rs"
        Patron = '\*cell = Some\(join\(\*cell, range\)\);'
        Reemplazo = '*cell = Some(range);'
        Prueba = "each_tile_knows_the_ground_under_it"
        Que = "dar a una tesela gruesa las cotas de una sola hija (F21-03k)"
    }
    @{
        Nombre = "ortofoto-texel-borroso"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'let at = crisp_texel\(inner \+ 4\.0, dx \* scale, dy \* scale\) / 264\.0;'
        Reemplazo = 'let at = (inner + 4.0) / 264.0;'
        Prueba = "a_delivered_pixel_seen_close_keeps_its_colour"
        Paquete = "redes-app"
        Que = "muestrear la ortofoto de cerca con el bilineal que emborrona el píxel entregado (F21-03k)"
    }
    @{
        Nombre = "ortofoto-world-file-esquina"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'let \(col, row\) = \(u - 0\.5, v - 0\.5\);'
        Reemplazo = 'let (col, row) = (u, v);'
        Prueba = "a_world_file_reads_its_six_numbers_in_order"
        Que = "leer C y F del world file como la esquina y no el centro del primer píxel (F21-03)"
    }
    @{
        Nombre = "ortofoto-remuestreo-sin-reproyectar"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'let \(sx, sy\) = inverse\.apply\(x, y\);'
        Reemplazo = 'let (sx, sy) = (x, y);'
        Prueba = "an_image_in_another_crs_is_reprojected_onto_the_project"
        Que = "remuestrear una ortofoto de otro CRS sin reproyectar sus píxeles (F21-03)"
    }
    @{
        Nombre = "ortofoto-crs-en-conflicto"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'if same \{'
        Reemplazo = 'if true {'
        Prueba = "a_geotiff_says_where_it_lies_and_its_crs"
        Que = "aceptar --crs distinto del que declara el GeoTIFF (F21-03, D25)"
    }
    @{
        Nombre = "ortofoto-sombreado-ignorado"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = '\(base\[k\] \+ \(photo\[k\] - base\[k\]\) \* a\) \* brightness'
        Reemplazo = 'base[k] + (photo[k] - base[k]) * a'
        Prueba = "the_photo_mixes_over_the_terrain_as_the_settings_say"
        Que = "la ortofoto con sombreado no lleva el relieve encima (F21-03)"
    }
    @{
        Nombre = "ortofoto-pintor-sin-foto"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let photo = painter_photo\(p, &look\);'
        Reemplazo = 'let photo: Option<std::sync::Arc<crate::ortho_file::CoarsePhoto>> = None;'
        Prueba = "the_painter_drapes_the_coarse_photo"
        Que = "el pintor no dibuja la ortofoto (F21-03)"
    }
    @{
        Nombre = "ortofoto-no-se-abre-al-cargar"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'photo\.open_beside\(storage, path\);'
        Reemplazo = ''
        Prueba = "the_photo_survives_save_load_and_a_copy_elsewhere"
        Que = "al abrir el proyecto no se abre el archivo de la ortofoto (F21-03)"
    }
    @{
        Nombre = "ortofoto-gpu-sin-foto"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'Some\(photo\) => \(&r\.terrain_photo, &photo\.bind\),'
        Reemplazo = 'Some(photo) => (&r.terrain, &photo.bind),'
        Prueba = "the_gpu_pass_drapes_the_photo_where_it_lies"
        Paquete = "redes-app"
        Que = "con foto, el pase GPU usa los pipelines compilados sin ortofoto y no la dibuja (F21-03)"
    }
    @{
        Nombre = "ortofoto-sobre-sin-avisos"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'let warnings = rep\s*\.warnings\s*\.iter\(\)'
        Reemplazo = 'let warnings = rep.warnings.iter().filter(|_| false)'
        Prueba = "the_import_reports_the_photo_and_what_it_misses"
        Paquete = "redes-cli"
        Destino = "ortofoto"
        Que = "importar ortofoto no avisa de lo que la foto no cubre (F21-03)"
    }
    @{
        Nombre = "superficie-sin-promocion"
        Archivo = "crates/redes-core/src/surfaces.rs"
        Patron = 'if self\.terrain\.is_none\(\) && self\.other_surfaces\.len\(\) == 1'
        Reemplazo = 'if false && self.other_surfaces.len() == 1'
        Prueba = "removing_the_reference_of_two_leaves_the_other_as_reference"
        Que = "la unica superficie que queda no pasa a ser la de referencia (F21-07)"
    }
    @{
        Nombre = "superficie-referencia-sin-intercambio"
        Archivo = "crates/redes-core/src/surfaces.rs"
        Patron = 'self\.terrain = Some\(std::mem::replace\(&mut self\.other_surfaces\[i\], former\)\);'
        Reemplazo = 'drop(former); self.terrain = Some(self.other_surfaces.remove(i));'
        Prueba = "choosing_the_reference_swaps_it_with_the_former_one"
        Que = "elegir la referencia pierde la anterior en vez de intercambiarlas (F21-07)"
    }
    @{
        Nombre = "superficie-importar-sin-ambiguedad"
        Archivo = "crates/redes-core/src/surfaces.rs"
        Patron = 'None if self\.reference_unchosen\(\) =>'
        Reemplazo = 'None if false =>'
        Prueba = "removing_the_reference_of_three_leaves_none_chosen"
        Que = "importar sin --superficie, con varias y ninguna de referencia, no la pide (F21-07)"
    }
    @{
        Nombre = "superficie-agregar-reemplaza"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'file\.points = survey\.points\.joined\(&file\.points\);'
        Reemplazo = 'file.points = SurveyPoints::with_capacity(0).joined(&file.points);'
        Prueba = "adding_joins_the_points_and_triangulates_the_union"
        Destino = "superficies"
        Que = "--agregar olvida los puntos que ya tenia la superficie (F21-07)"
    }
    @{
        Nombre = "superficie-agregar-dos-contornos"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'if !survey\.boundary\.is_empty\(\) && !file\.boundary\.is_empty\(\)'
        Reemplazo = 'if false'
        Prueba = "adding_to_a_surface_without_its_survey_or_with_two_contours_fails"
        Destino = "superficies"
        Que = "--agregar une dos contornos y se queda con uno sin decirlo (F21-07)"
    }
    @{
        Nombre = "superficies-presupuesto-sin-reparto"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'total / visible_surfaces\.max\(1\) as u64'
        Reemplazo = 'total + 0 * visible_surfaces as u64'
        Prueba = "surfaces_share_the_budget_and_a_smaller_one_evicts_the_oldest"
        Que = "cada superficie visible se lleva el presupuesto entero (F21-07)"
    }
    @{
        Nombre = "superficies-presupuesto-sin-desalojo"
        Archivo = "crates/redes-core/src/terrain_tiles.rs"
        Patron = 'for \(_, n, bytes\) in by_age \{\s*if self\.used <= self\.budget \{'
        Reemplazo = 'for (_, n, bytes) in by_age { if true {'
        Prueba = "surfaces_share_the_budget_and_a_smaller_one_evicts_the_oldest"
        Que = "con menos presupuesto las teselas que sobran se quedan en la GPU (F21-07)"
    }
    @{
        Nombre = "superficie-archivo-borrado"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'keep\.iter\(\)\.map\(\|k\| short_hash\(&k\.blake3\)\)'
        Reemplazo = 'keep.iter().take(1).map(|k| short_hash(&k.blake3))'
        Prueba = "every_surface_comes_back_from_its_own_file"
        Que = "guardar borra el archivo de una superficie que no es la de referencia (F21-07)"
    }
    @{
        Nombre = "perfil-sin-otras-superficies"
        Archivo = "crates/redes-core/src/perfil.rs"
        Patron = 'points: stations\s*\.iter\(\)'
        Reemplazo = 'points: stations.iter().take(0)'
        Prueba = "another_surface_gets_its_own_line_with_gaps_where_it_does_not_reach"
        Que = "el perfil no trae la linea de las otras superficies (F21-07)"
    }
    @{
        Nombre = "vista-superficie-opaca"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'b \* fog \+ 0\.066 \* \(1\.0 - fog\),\s*crate::surfaces::SURFACE_OPACITY,'
        Reemplazo = 'b * fog + 0.066 * (1.0 - fog), 1.0,'
        Prueba = "another_surface_is_drawn_translucent_in_its_colour"
        Que = "el pintor dibuja opaca la otra superficie y tapa el terreno y la red (F21-07)"
    }
    @{
        Nombre = "superficies-gpu-sin-dibujar"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'for s in &self\.surfaces \{\s*s\.draw\(&mut pass\);'
        Reemplazo = 'for s in &self.surfaces { let _ = s;'
        Prueba = "another_surface_tints_the_ground_in_its_colour"
        Paquete = "redes-app"
        Que = "la vista GPU no dibuja las otras superficies visibles (F21-07)"
    }
    @{
        Nombre = "superficies-gpu-presupuesto-entero"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'api::terreno::teselas::split_budget\(\s*self\.detail\.triangle_budget as u64,\s*self\.visible_surfaces\(\),?\s*\)'
        Reemplazo = '(self.detail.triangle_budget as u64 + 0 * self.visible_surfaces() as u64)'
        Prueba = "visible_surfaces_share_one_surface_budget"
        Paquete = "redes-app"
        Que = "cada superficie visible dibuja el presupuesto de triangulos entero (F21-07)"
    }
    @{
        Nombre = "suavizado-quiebre-curvo"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = '\} else if constraints\.contains\(&key\) \{'
        Reemplazo = '} else if constraints.contains(&key) && false {'
        Prueba = "breaklines_stay_straight_and_sharp"
        Que = "la vista suavizada curva las lineas de quiebre (F21-05)"
    }
    @{
        Nombre = "suavizado-borde-partido"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = 'if uses\.get\(&key\)\.copied\(\)\.unwrap_or\(0\) < 2 \{'
        Reemplazo = 'if uses.get(&key).copied().unwrap_or(0) < 1 {'
        Prueba = "the_smoothed_tile_has_no_cracks_and_keeps_its_border"
        Que = "la vista suavizada parte el borde de la tesela y deja grietas con la vecina (F21-05)"
    }
    @{
        Nombre = "suavizado-sin-tope"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = 'let z = linear \+ \(cubic - linear\)\.clamp\(-self\.bound, self\.bound\);'
        Reemplazo = 'let z = cubic;'
        Prueba = "a_folded_survey_is_held_at_the_bound"
        Que = "la vista suavizada se aparta del triangulo levantado sin tope (F21-05)"
    }
    @{
        Nombre = "suavizado-mueve-levantados"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = 'position: c\.p,'
        Reemplazo = 'position: [c.p[0], c.p[1], c.p[2] + 0.001],'
        Prueba = "surveyed_vertices_keep_their_bytes"
        Que = "la vista suavizada mueve los vertices levantados (F21-05)"
    }
    @{
        Nombre = "suavizado-sin-presupuesto"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = 'if with <= budget \{'
        Reemplazo = 'if with <= budget || true {'
        Prueba = "the_budget_smooths_the_nearest_leaves_first"
        Que = "la vista suavizada pasa del presupuesto de triangulos (F21-05)"
    }
    @{
        Nombre = "suavizado-padres"
        Archivo = "crates/redes-core/src/terrain_smoothing.rs"
        Patron = 'if !node\.is_leaf\(\) \{\s*return \*s;'
        Reemplazo = 'if false { return *s;'
        Prueba = "the_budget_smooths_the_nearest_leaves_first"
        Que = "la vista suavizada pide tambien las teselas padre (F21-05)"
    }
    @{
        Nombre = "suavizado-no-se-guarda"
        Archivo = "crates/redes-core/src/base/terrain_look.rs"
        Patron = 'fn is_false\(v: &bool\) -> bool \{\s*!\*v'
        Reemplazo = 'fn is_false(v: &bool) -> bool { *v || true'
        Prueba = "heights_profile_validation_quantities_exports_contours_and_density_do_not_change"
        Destino = "vista_suavizada"
        Que = "vista_terreno.suavizado no se guarda en el .redes (F21-05)"
    }
    @{
        Nombre = "suavizado-sin-rotulo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'fn smoothing_legend\(s: &State\) -> Option<El> \{\s*if !s\.terrain_look\.smoothing \{'
        Reemplazo = 'fn smoothing_legend(s: &State) -> Option<El> { if true {'
        Prueba = "the_terrain_panel_labels_the_smoothed_view"
        Paquete = "redes-app"
        Que = "la vista suavizada no se rotula en la leyenda (F21-05)"
    }
    @{
        Nombre = "suavizado-sin-bandera"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if args\.iter\(\)\.any\(\|a\| a == "--suavizado"\) \{'
        Reemplazo = 'if args.iter().any(|a| a == "--suavizado-no") {'
        Prueba = "the_terrain_panel_labels_the_smoothed_view"
        Paquete = "redes-app"
        Que = "--suavizado no enciende la vista suavizada en las capturas (F21-05)"
    }
    @{
        Nombre = "suavizado-gpu-apagado"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'tiles\.set_smoothing\(look\.smoothing\.then_some\(triangle_budget\)\);'
        Reemplazo = 'tiles.set_smoothing(None::<usize>.filter(|_| look.smoothing));'
        Prueba = "the_gpu_pass_smooths_the_sparse_zone_and_nothing_else"
        Paquete = "redes-app"
        Que = "la vista GPU no dibuja las teselas suavizadas (F21-05)"
    }
    @{
        Nombre = "terrazas-sin-contar"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'terraces: terraces\(t\),'
        Reemplazo = 'terraces: Finding::default(),'
        Prueba = "the_quality_report_warns_of_the_flat_triangles_with_their_place"
        Que = "el informe de calidad no cuenta los triangulos planos (F21-08)"
    }
    @{
        Nombre = "terrazas-sin-aviso"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = '"W_TOPO_TERRAZAS",\s*&self\.terraces,'
        Reemplazo = '"W_TOPO_TERRAZAS", &Finding::default(),'
        Prueba = "the_quality_report_warns_of_the_flat_triangles_with_their_place"
        Que = "W_TOPO_TERRAZAS no sale aunque haya triangulos planos (F21-08)"
    }
    @{
        Nombre = "terrazas-cota-exacta"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'a\.max\(b\)\.max\(c\) - a\.min\(b\)\.min\(c\) <= SAME_HEIGHT_M'
        Reemplazo = 'a.max(b).max(c) - a.min(b).min(c) <= 0.0'
        Prueba = "a_flat_triangle_within_a_millimetre_counts_and_one_beyond_does_not"
        Que = "un triangulo plano exige cotas identicas, no a 1 mm (F21-08)"
    }
    @{
        Nombre = "terrazas-voltea-quiebres"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'if around\.is_constraint\(key\) \{'
        Reemplazo = 'if false && around.is_constraint(key) {'
        Prueba = "the_flip_never_touches_a_constraint"
        Que = "--sin-terrazas voltea una linea de quiebre (F21-08)"
    }
    @{
        Nombre = "terrazas-hacia-la-misma-cota"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'if \(t\.points\[d as usize\]\.z - level\)\.abs\(\) <= SAME_HEIGHT_M \{'
        Reemplazo = 'if false {'
        Prueba = "a_flat_top_inside_a_summit_contour_stays_flat"
        Que = "--sin-terrazas voltea hacia un vertice de la misma cota (F21-08)"
    }
    @{
        Nombre = "terrazas-sin-convexidad"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'if !segments_cross\(plan\(a\), plan\(b\), plan\(c\), plan\(d\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_flip_that_would_fold_a_triangle_over_is_not_made"
        Que = "--sin-terrazas voltea en un cuadrilatero no convexo y dobla triangulos (F21-08)"
    }
    @{
        Nombre = "terrazas-una-pasada"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'if flat\.is_empty\(\) \|\| flat\.len\(\) == before_pass \{'
        Reemplazo = 'if true {'
        Prueba = "without_terraces_the_tin_keeps_every_surveyed_height_and_follows_the_ground"
        Destino = "curvas_entrada"
        Que = "--sin-terrazas da una sola pasada y deja los abanicos de los codos (F21-08)"
    }
    @{
        Nombre = "terrazas-sin-reindexar"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 't\.tris = tris;\s*t\.reindexar\(\);'
        Reemplazo = 't.tris = tris;'
        Prueba = "without_terraces_the_tin_keeps_every_surveyed_height_and_follows_the_ground"
        Destino = "curvas_entrada"
        Que = "z_at sigue con el indice de los triangulos de antes del volteo (F21-08)"
    }
    @{
        Nombre = "terrazas-fuera-de-fuentes"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = '\.chain\(report\.sin_terrazas\.map\(\|f\| f\.source_note\(\)\)\)'
        Reemplazo = '.chain(None::<String>)'
        Prueba = "without_terraces_the_tin_keeps_every_surveyed_height_and_follows_the_ground"
        Destino = "curvas_entrada"
        Que = "--sin-terrazas no queda en las fuentes del proyecto (F21-08)"
    }
    @{
        Nombre = "terrazas-sin-bandera"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'flip_terraces: \*sin_terrazas,\s*\};'
        Reemplazo = 'flip_terraces: false, };'
        Prueba = "without_terraces_the_flips_are_reported_and_kept_in_the_sources"
        Paquete = "redes-cli"
        Destino = "curvas_entrada"
        Que = "importar topografia ignora --sin-terrazas (F21-08)"
    }
    @{
        Nombre = "terrazas-plan-sin-bandera"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'crs,\s*\*sin_terrazas,\s*\)\?\),'
        Reemplazo = 'crs, false, )?),'
        Prueba = "a_reimported_plan_flips_its_terraces_when_asked"
        Paquete = "redes-cli"
        Destino = "curvas_entrada"
        Que = "importar plan ignora --sin-terrazas (F21-08c)"
    }
    @{
        Nombre = "terrazas-reimportar-sin-bandera"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'flip_terraces: \*sin_terrazas,\s*\},\s*crs,'
        Reemplazo = 'flip_terraces: false, }, crs,'
        Prueba = "a_reimported_plan_flips_its_terraces_when_asked"
        Paquete = "redes-cli"
        Destino = "curvas_entrada"
        Que = "reimportar ignora --sin-terrazas (F21-08c)"
    }
    @{
        Nombre = "terrazas-preparar-sin-bandera"
        Archivo = "crates/redes-core/src/reimportar.rs"
        Patron = '&given, flip_terraces\)\?'
        Reemplazo = '&given, false)?'
        Prueba = "a_reimported_plan_flips_its_terraces_when_asked"
        Paquete = "redes-cli"
        Destino = "curvas_entrada"
        Que = "la entrega de reimportar se lee sin el volteo pedido (F21-08c)"
    }
    @{
        Nombre = "terrazas-plan-tras-los-nodos"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'flip_flat_triangles\(&mut tin\)\);'
        Reemplazo = 'flip_flat_triangles(&mut tin.clone()));'
        Prueba = "a_plan_without_terraces_gives_its_nodes_the_flipped_ground"
        Que = "los nodos del plan leen su cota de terreno del TIN sin voltear (F21-08c)"
    }
    @{
        Nombre = "terrazas-plan-fuera-de-fuentes"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'triangulation: flips\.map\(\|f\| f\.source_note\(\)\),'
        Reemplazo = 'triangulation: None,'
        Prueba = "a_plan_without_terraces_gives_its_nodes_the_flipped_ground"
        Que = "el volteo del terreno del plan no queda en las fuentes (F21-08c)"
    }
    @{
        Nombre = "terrazas-vecindad-sin-mover"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'around\.moved\(edge_key\(b, c\), flat, other\);'
        Reemplazo = ''
        Prueba = "the_compact_neighbourhood_flips_the_same_tin_as_the_map_of_every_edge"
        Que = "la vecindad compacta no pasa la arista b-c al triangulo que la tiene tras voltear (F21-06e)"
    }
    @{
        Nombre = "terrazas-vecindad-sin-restricciones"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'around\.constraint\[i\] = true;'
        Reemplazo = ''
        Prueba = "the_neighbourhood_holds_only_the_edges_of_the_flat_triangles"
        Que = "la vecindad compacta no marca las restricciones (F21-06e)"
    }
    @{
        Nombre = "terrazas-vecindad-un-dueno"
        Archivo = "crates/redes-core/src/terrain_terraces.rs"
        Patron = 'find\(\|o\| \*\*o == NONE\)'
        Reemplazo = 'take(1).find(|o| **o == NONE)'
        Prueba = "the_compact_neighbourhood_flips_the_same_tin_as_the_map_of_every_edge"
        Que = "la vecindad compacta guarda un solo triangulo por arista y no ve al vecino (F21-06e)"
    }
    @{
        Nombre = "bloques-sin-holgura"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'let r = radius \+ SIDE_CLEARANCE_M \+ 1e-6 \* radius;'
        Reemplazo = 'let r = radius;'
        Prueba = "a_circle_touching_a_side_is_not_kept"
        Que = "un bloque guarda un triangulo cuyo circulo roza su lado (F21-06c)"
    }
    @{
        Nombre = "bloques-lado-oeste-abierto"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'center\.x - r > self\.x0\s*&&'
        Reemplazo = ''
        Prueba = "the_blocks_give_the_whole_cdt_triangle_for_triangle"
        Que = "un bloque guarda triangulos cuyo circulo pasa su lado oeste (F21-06c)"
    }
    @{
        Nombre = "bloques-banda-sin-borde"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'let mut band_edges = rim_local\.clone\(\);'
        Reemplazo = 'let mut band_edges: Vec<[usize; 2]> = Vec::new();'
        Prueba = "the_band_keeps_the_rim_where_spade_would_take_the_other_diagonal"
        Que = "la banda se triangula sin el borde de lo ya guardado (F21-06c)"
    }
    @{
        Nombre = "bloques-relleno-cruza-el-borde"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'if is_rim\(ends\) \{\s*continue;\s*\}'
        Reemplazo = ''
        Prueba = "the_blocks_give_the_whole_cdt_triangle_for_triangle"
        Que = "el relleno que descarta lo ya guardado cruza el borde y vacia la banda (F21-06c)"
    }
    @{
        Nombre = "bloques-cubre-sin-mirar"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'if edge\.is_some_and\(\|d\| is_kept\(d\.face\(\)\) && is_kept\(d\.rev\(\)\.face\(\)\)\) \{'
        Reemplazo = 'if edge.is_some() || true {'
        Prueba = "the_blocks_give_the_whole_cdt_triangle_for_triangle"
        Que = "la banda pierde las lineas de quiebre que ningun bloque cubrio (F21-06c)"
    }
    @{
        Nombre = "bloques-rodeado-con-uno"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'vertex\.out_edges\(\)\.all\(\|e\| is_kept\(e\.face\(\)\)\)'
        Reemplazo = 'vertex.out_edges().any(|e| is_kept(e.face()))'
        Prueba = "the_blocks_give_the_whole_cdt_triangle_for_triangle"
        Que = "un punto del borde de lo guardado sale de la banda (F21-06c)"
    }
    @{
        Nombre = "bloques-quiebres-solo-propios"
        Archivo = "crates/redes-core/src/tin_blocks.rs"
        Patron = 'if region\.near_segment\(plan\(a\), plan\(b\)\) \{'
        Reemplazo = 'if members.binary_search(&(a as u32)).is_ok() && members.binary_search(&(b as u32)).is_ok() && region.near_segment(plan(a), plan(b)) {'
        Prueba = "the_blocks_give_the_whole_cdt_triangle_for_triangle"
        Que = "un bloque ignora las lineas de quiebre que llegan de otro (F21-06c)"
    }
    @{
        Nombre = "puntos-campo-repetido"
        Archivo = "crates/redes-core/src/survey_points.rs"
        Patron = 'if slot\.is_some\(\) \{\s*return Err\(E::duplicate_field\(field\)\);\s*\}'
        Reemplazo = ''
        Prueba = "the_derived_errors_are_kept"
        Que = "un punto con un campo repetido se lee sin error (F21-06c)"
    }
    @{
        Nombre = "puntos-numero-repetido"
        Archivo = "crates/redes-core/src/survey_points.rs"
        Patron = 'repeated\.push\(i as u32\);'
        Reemplazo = ''
        Prueba = "the_index_finds_each_number_and_lists_the_repeated_ones"
        Que = "los numeros de punto repetidos no se listan (F21-06c)"
    }
    @{
        Nombre = "levantamiento-cadenas-por-indice"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 's\.collect_seq\(self\.indices\.iter\(\)\.map\(\|&i\| self\.points\.number\(i as usize\)\)\)'
        Reemplazo = 's.collect_seq(self.indices.iter().map(|&i| self.points.number(0).len() as u32 * 0 + i))'
        Prueba = "the_survey_chains_come_back_by_point_number"
        Que = "las cadenas del levantamiento se guardan por indice y no por numero de punto (F21-06c)"
    }
    @{
        Nombre = "calidad-sin-quiebres"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'Some\(survey\) if facts\.check_breaklines =>'
        Reemplazo = 'Some(survey) if false && facts.check_breaklines =>'
        Prueba = "a_breakline_off_the_surface_is_warned"
        Que = "el informe de calidad no revisa las lineas de quiebre (F21-06c)"
    }
    @{
        Nombre = "las-retenidos-entran"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'if r\.withheld \{'
        Reemplazo = 'if false && r.withheld {'
        Prueba = "only_the_asked_classes_enter_and_withheld_points_never"
        Que = "los puntos retenidos (withheld) de la nube entran al terreno (F21-06d)"
    }
    @{
        Nombre = "las-clase-byte-equivocado"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'raw\[16\],(\s*raw\[15\] & WITHHELD_FLAG != 0,)'
        Reemplazo = 'raw[15] & 0x1F,$1'
        Prueba = "every_point_format_reads_coordinates_and_class"
        Que = "leer la clase de los formatos 6 a 10 del byte de los formatos 0 a 5 (F21-06d)"
    }
    @{
        Nombre = "las-clase-con-banderas"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = '\(raw\[15\] & 0x1F, raw\[15\] & 0x80 != 0, false\)'
        Reemplazo = '(raw[15], raw[15] & 0x80 != 0, false)'
        Prueba = "every_point_format_reads_coordinates_and_class"
        Que = "leer la clase de los formatos 0 a 5 con sus banderas sintetico, clave y retenido (F21-06d)"
    }
    @{
        Nombre = "las-sin-escala"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = '\* h\.scale\[2\] \+ h\.offset\[2\]'
        Reemplazo = '+ h.offset[2]'
        Prueba = "every_point_format_reads_coordinates_and_class"
        Que = "la cota de la nube sin el factor de escala de la cabecera (F21-06d)"
    }
    @{
        Nombre = "las-paso-el-mas-alto"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'ThinningRule::Lowest => new\.z < kept\.z,'
        Reemplazo = 'ThinningRule::Lowest => new.z > kept.z,'
        Prueba = "thinning_keeps_the_lowest_point_only_when_asked"
        Que = "--paso conserva el punto mas alto de cada celda (F21-06d)"
    }
    @{
        Nombre = "las-crs-distinto-aceptado"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'if file_crs\.datum == asked_crs\.datum && file_crs\.projection == asked_crs\.projection \{'
        Reemplazo = 'if true {'
        Prueba = "the_crs_of_the_file_and_of_the_command_line_must_agree"
        Que = "el CRS de la nube y el de --crs distintos se aceptan (F21-06d, D25)"
    }
    @{
        Nombre = "las-datum-distinto-aceptado"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = '\(Some\(f\), Some\(a\)\) if f != a => Err\('
        Reemplazo = '(Some(f), Some(a)) if false && f != a => Err('
        Prueba = "the_vertical_datum_of_the_file_and_of_the_command_line_must_agree"
        Que = "el datum vertical de la nube y el de --datum-vertical distintos se aceptan (F21-06d)"
    }
    @{
        Nombre = "las-laz-sin-aviso"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'if h\.format & 0xC0 != 0 \{'
        Reemplazo = 'if false {'
        Prueba = "a_compressed_cloud_asks_to_be_decompressed"
        Que = "una nube LAZ no pide descomprimirse (F21-06d)"
    }
    @{
        Nombre = "malla-otra-diagonal"
        Archivo = "crates/redes-core/src/grid_tin.rs"
        Patron = 'for tri in \[\[nw, sw, se\], \[nw, se, ne\]\] \{'
        Reemplazo = 'for tri in [[nw, sw, ne], [sw, se, ne]] {'
        Prueba = "the_height_inside_a_cell_is_the_plane_of_its_half"
        Que = "partir la celda por la otra diagonal de la que dice el sobre (F21-06d)"
    }
    @{
        Nombre = "malla-cruza-sin-dato"
        Archivo = "crates/redes-core/src/grid_tin.rs"
        Patron = 'if tri\.iter\(\)\.all\(\|&k\| valid\[k\]\) \{'
        Reemplazo = 'if tri.iter().any(|&k| valid[k]) {'
        Prueba = "a_nodata_node_leaves_its_triangles_out"
        Que = "triangulos de la malla sobre nodos sin dato (F21-06d, D4)"
    }
    @{
        Nombre = "malla-sola-por-delaunay"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'Some\(grid\) if file\.points\.is_empty\(\) && base\.is_none\(\) =>'
        Reemplazo = 'Some(grid) if false && file.points.is_empty() && base.is_none() =>'
        Prueba = "a_grid_alone_becomes_a_tin_and_skips_nodata"
        Destino = "topografia"
        Que = "una malla sola vuelve al Delaunay, que cruza los nodos sin dato (F21-06d)"
    }
    @{
        Nombre = "las-aligerado-sin-fuente"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'thinning: report\.las\.as_ref\(\)\.and_then\(\|l\| l\.source_note\(\)\),'
        Reemplazo = 'thinning: None,'
        Prueba = "thinning_is_asked_for_and_recorded"
        Paquete = "redes-cli"
        Destino = "nube_las"
        Que = "el aligerado con --paso no queda en fuentes (F21-06d)"
    }
    @{
        Nombre = "glb-transformacion-corta"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'Some\(a\) if a\.len\(\) == N =>'
        Reemplazo = 'Some(a) if !a.is_empty() =>'
        Prueba = "a_short_node_transform_is_ignored_not_a_panic"
        Que = "leer la traslacion, escala o giro de un nodo .glb mas corto que glTF y entrar en panico (F15-10)"
    }
    @{
        Nombre = "glb-corto-cli-en-panico"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'Some\(a\) if a\.len\(\) == N =>'
        Reemplazo = 'Some(a) if !a.is_empty() =>'
        Prueba = "a_malformed_glb_gets_an_envelope_not_a_panic"
        Paquete = "redes-cli"
        Destino = "contrato"
        Que = "biblioteca revisar con un .glb de transformaciones cortas vuelve a acabar en panico sin sobre (F15-10)"
    }
    @{
        Nombre = "ortofoto-indice-a-ceros"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'out\.copy_from_slice\(self\.take\(N\)\?\);'
        Reemplazo = 'self.take(N)?;'
        Prueba = "ortho_file::tests"
        Que = "leer el indice de la ortofoto sin copiar sus bytes: todo a cero (F15-10)"
    }
    @{
        Nombre = "hornear-parametros-sin-ruta"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\(None, Some\(params\)\) => hornear::from_given_params\(args, params, dry\),'
        Reemplazo = '(None, Some(_)) => return None,'
        Prueba = "given_sets_without_every_datum_are_refused"
        Paquete = "redes-cli"
        Destino = "hornear"
        Que = "hornear --parametros sin pasar la ruta de los juegos: cae al modo con proyecto (F15-10)"
    }
    @{
        Nombre = "escena-blender-origen-sin-restar"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'round_to\(n\.pos\.x - p\.origin\.x, 1e4\),'
        Reemplazo = 'round_to(n.pos.x, 1e4),'
        Prueba = "the_origin_is_kept_and_positions_are_local"
        Que = "la escena de Blender con la E absoluta en f32: sin restar el origen (F19-01)"
    }
    @{
        Nombre = "escena-blender-sin-terreno"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'terreno: terrain_mesh\(p, &frame, extent\),'
        Reemplazo = 'terreno: None,'
        Prueba = "the_origin_is_kept_and_positions_are_local"
        Que = "la escena de Blender sin el TIN del proyecto (F19-01)"
    }
    @{
        Nombre = "escena-blender-respaldo-callado"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'object\.propiedades\.insert\("redes_respaldo"\.into\(\), why\);'
        Reemplazo = 'let _ = why;'
        Prueba = "an_object_without_a_baked_piece_says_it_is_the_fallback"
        Que = "el respaldo parametrico de la escena sin decir por que (F19-01, D75)"
    }
    @{
        Nombre = "escena-blender-pieza-sin-archivo"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'if !self\.storage\.is_file\(&path\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_piece_whose_file_is_missing_falls_back_and_says_so"
        Que = "la escena pide a Blender un .glb que no existe en lugar del respaldo (F19-01)"
    }
    @{
        Nombre = "escena-blender-dato-sin-fuente"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'props\.insert\(format!\("\{name\}_fuente"\), source\.clone\(\)\);'
        Reemplazo = 'let _ = source;'
        Prueba = "properties_carry_each_value_with_its_source"
        Que = "las propiedades redes_* de la escena sin la fuente de cada valor (F19-01)"
    }
    @{
        Nombre = "escena-blender-estado-fijo"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'estado: n\.estado\.key\(\),'
        Reemplazo = 'estado: "pendiente",'
        Prueba = "every_object_goes_to_a_network_a_family_and_a_review_state"
        Que = "la coleccion de estado de la escena ignora la revision del nodo (F19-01)"
    }
    @{
        Nombre = "exportar-blender-ensayo-lanza-blender"
        Archivo = "crates/redes-cli/src/exportar_blender.rs"
        Patron = '    if dry \{'
        Reemplazo = '    if false {'
        Prueba = "a_dry_run_says_what_the_scene_holds_and_writes_nothing"
        Paquete = "redes-cli"
        Destino = "exportar_blender"
        Que = "exportar blender --dry-run busca Blender y escribe la escena (F19-01)"
    }
    @{
        Nombre = "ifc-pozo-sin-tipo"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'F::Manhole => \("IfcDistributionChamberElement", "MANHOLE"\),'
        Reemplazo = 'F::Manhole => ("IfcDistributionChamberElement", USER_DEFINED),'
        Prueba = "a_manhole_is_a_chamber_and_a_pipe_a_segment_with_its_subtype"
        Que = "el pozo sale en el IFC sin su tipo MANHOLE (F19-02, D77)"
    }
    @{
        Nombre = "ifc-subtipo-ignorado"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = '"retencion" => "CHECK",'
        Reemplazo = '"retencion" => USER_DEFINED,'
        Prueba = "subtypes_pick_the_predefined_type_ifc_names"
        Que = "la valvula de retencion sale sin su tipo CHECK del IFC (F19-02, D77)"
    }
    @{
        Nombre = "ifc-respaldo-callado"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'respaldo: Some\(format!\("\{family\}: \{why\}; se exporta como \{PROXY_ENTITY\}"\)\),'
        Reemplazo = 'respaldo: None,'
        Prueba = "a_family_without_an_ifc_class_is_a_proxy_that_says_why"
        Que = "el IfcBuildingElementProxy de respaldo sin decir por que (F19-02, D77)"
    }
    @{
        Nombre = "ifc-origen-perdido"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'este: p\.origin\.x,'
        Reemplazo = 'este: 0.0,'
        Prueba = "the_georeference_is_the_project_crs_with_the_origin_as_map_conversion"
        Que = "el IfcMapConversion sin el este del origen local (F19-02)"
    }
    @{
        Nombre = "ifc-crs-supuesto"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'let crs = Crs::parse_projected\(&p\.crs\)\?;'
        Reemplazo = 'let crs = Crs::parse_projected(&p.crs).or_else(|_| Crs::from_epsg(32717))?;'
        Prueba = "an_unreadable_crs_is_not_assumed"
        Que = "el IFC se georreferencia con un CRS supuesto si el del proyecto no se lee (F19-02, D25)"
    }
    @{
        Nombre = "ifc-datum-vertical-inventado"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'VerticalDatum::Undeclared => None,'
        Reemplazo = 'VerticalDatum::Undeclared => Some(String::new()),'
        Prueba = "the_vertical_datum_goes_only_when_declared"
        Que = "el IfcProjectedCRS lleva un datum vertical que no se declaro (F19-02)"
    }
    @{
        Nombre = "ifc-sistema-sin-objetos"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = '        if present \{'
        Reemplazo = '        if true {'
        Prueba = "a_network_without_objects_has_no_system"
        Que = "un IfcDistributionSystem para una red sin objetos (F19-02)"
    }
    @{
        Nombre = "ifc-etapa-sin-miembros"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'members\.entry\(stage\.clone\(\)\)\.or_default\(\)\.push\(i\);'
        Reemplazo = 'members.entry(stage.clone()).or_default();'
        Prueba = "objects_are_grouped_by_their_declared_stage"
        Que = "la etapa declarada sale en el IFC sin sus objetos (F19-03, D79)"
    }
    @{
        Nombre = "ifc-etapa-en-blanco"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'if name\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_stage_is_never_invented"
        Que = "una etapa en blanco se vuelve un IfcGroup sin nombre (F19-03, D79)"
    }
    @{
        Nombre = "ifc-etapa-inventada"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'Value::Bool\(b\) => return StageRead::Unreadable\(b\.to_string\(\)\),'
        Reemplazo = 'Value::Bool(_) => "1".to_string(),'
        Prueba = "a_stage_is_never_invented"
        Que = "un booleano se toma como etapa (F19-03, D79)"
    }
    @{
        Nombre = "registro-atributo-comun-perdido"
        Archivo = "crates/redes-core/src/families/registry_file.rs"
        Patron = '        attrs\.push\(c\.clone\(\)\);'
        Reemplazo = '        let _ = c;'
        Prueba = "every_family_has_the_common_construction_stage"
        Que = "las familias no reciben el atributo comun etapa (F19-03)"
    }
    @{
        Nombre = "exportar-ifc-sin-ifcopenshell-generico"
        Archivo = "crates/redes-cli/src/exportar_ifc.rs"
        Patron = 'if said\(MISSING_MARKER\) \{'
        Reemplazo = 'if false {'
        Prueba = "without_ifcopenshell_it_fails_with_its_own_error_and_writes_nothing"
        Paquete = "redes-cli"
        Destino = "exportar_ifc"
        Que = "sin IfcOpenShell exportar ifc da un fallo generico y no E_IFCOPENSHELL_NO_ENCONTRADO (F19-02)"
    }
    @{
        Nombre = "exportar-ifc-ensayo-lanza-blender"
        Archivo = "crates/redes-cli/src/exportar_ifc.rs"
        Patron = '    if dry \{'
        Reemplazo = '    if false {'
        Prueba = "a_dry_run_says_what_the_model_holds_and_writes_nothing"
        Paquete = "redes-cli"
        Destino = "exportar_ifc"
        Que = "exportar ifc --dry-run busca Blender y escribe el texto (F19-02)"
    }
    @{
        Nombre = "escena-blender-iso-a-ojo"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'let iso = iso_distance\(frame, centre\);'
        Reemplazo = 'let iso = extent * 3.0;'
        Prueba = "the_iso_camera_frames_the_network_not_the_terrain"
        Que = "la camara iso de la escena no encuadra la red: la red queda pequena en el render (F19-01b, D76)"
    }
    @{
        Nombre = "escena-blender-terreno-entero"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = '\.is_some_and\(\|q\| frame\.holds_plan\(\*q, margin\)\)'
        Reemplazo = '.is_some()'
        Prueba = "the_terrain_is_cut_around_the_network"
        Que = "la escena lleva el levantamiento entero y no el terreno alrededor de la red (F19-01b, D76)"
    }
    @{
        Nombre = "escena-blender-ejes-sin-grosor"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'radio_eje_m: line_radius\(perspective_pixel_m\(iso, ISO_LENS_MM\)\),'
        Reemplazo = 'radio_eje_m: 0.0,'
        Prueba = "every_link_has_a_review_line_a_few_pixels_wide_in_every_camera"
        Que = "las lineas de revision de la camara iso sin grosor de pantalla: los tubos no se leen (F19-01b, D76)"
    }
    @{
        Nombre = "escena-blender-sin-camaras-de-obra"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = '    for w in works \{'
        Reemplazo = '    for w in works.iter().take(0) {'
        Prueba = "every_works_gets_its_camera_and_every_camera_its_frame"
        Que = "la escena sin una camara por obra (F19-01b)"
    }
    @{
        Nombre = "despiece-receta-sin-forma"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if lists_origins && measured && cites_recipe && item\.shape_params\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_measured_recipe_component_without_its_shapes_is_refused"
        Que = "una receta con origenes mide un componente con receta sin nombrar sus formas: la fila dice fuente: receta aunque su forma tenga fuente (RD-M7c)"
    }
    @{
        Nombre = "despiece-losa-solo-diseno"
        Archivo = "tools/blender/build_plant_uasb.receta.json"
        Patron = '"descripcion": "losa de fondo", "fuente": \["diseño", "receta"\], "forma": \["floor_thickness_m"\]\}'
        Reemplazo = '"descripcion": "losa de fondo", "fuente": ["diseño"]}'
        Destino = "cadena_horneada"
        Prueba = "a_slab_whose_thickness_is_a_recipe_shape_names_it"
        Que = "la losa del UASB, de espesor floor_thickness_m (forma de la receta), vuelve a decir que su medida es solo del diseño (RD-M7e)"
    }
    @{
        Nombre = "dxf-nodo-sin-eje"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'zr\.or\(zt\)\.or\(zs\)\.or\(eje\)'
        Reemplazo = 'zr.or(zt).or(zs)'
        Prueba = "a_node_with_only_the_axis_height_comes_back"
        Que = "descartar en la vuelta del DXF el nudo que solo trae cota_eje (RD-B1)"
    }
    @{
        Nombre = "dxf-extremos-cruzados"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\(campos\[9\]\.trim\(\), campos\[10\]\.trim\(\)\)'
        Reemplazo = '(campos[10].trim(), campos[9].trim())'
        Prueba = "link_ends_are_resolved_by_code_not_by_distance"
        Que = "unir el tramo a sus extremos al reves en la vuelta del DXF (RD-B1)"
    }
    @{
        Nombre = "dxf-sin-dato-del-tramo-perdido"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\.filter\(\|k\| LINK_MISSING_KEYS\.contains\(k\)\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "the_link_missing_data_comes_back"
        Que = "olvidar el sin_dato del tramo que trae REDES_INFO (RD-I1)"
    }
    @{
        Nombre = "dxf-z-de-dibujo-en-3d"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'let flat = drawing_only_z\(link\);'
        Reemplazo = 'let flat = false;'
        Prueba = "drawing_only_heights_go_out_in_plan"
        Que = "escribir como polilinea 3D la Z de dibujo de un tramo (RD-I1, D35)"
    }
    @{
        Nombre = "eje-leido-como-solera"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = ' \|\| !l\.heights_are_inverts\(\)'
        Reemplazo = ''
        Destino = "referencia_z"
        Prueba = "cover_is_not_evaluated_on_an_axis_height"
        Que = "leer como solera la cota del eje de un tramo a presion en validar (RD-I2, D27)"
    }
    @{
        Nombre = "eje-subido-medio-diametro"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'HeightReference::Eje => 0\.0,'
        Reemplazo = 'HeightReference::Eje => bore_m * 0.5,'
        Prueba = "the_axis_is_placed_from_the_declared_reference"
        Que = "dibujar el tubo de eje declarado como si su cota fuera la solera (RD-I2, D27)"
    }
    @{
        Nombre = "sin-referencia-como-tubo"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'None => PipeDrawing::Line\(LineReason::NoReference\),'
        Reemplazo = 'None => PipeDrawing::Solid,'
        Destino = "referencia_z"
        Prueba = "without_reference_or_diameter_the_declared_height_is_a_line"
        Que = "dibujar como tubo un tramo cuya Z no declara referencia (RD-I2, D27)"
    }
    @{
        Nombre = "dxf-referencia-perdida"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'HeightReference::parse\(campos\[12\]\)'
        Reemplazo = 'HeightReference::parse("")'
        Prueba = "the_height_reference_comes_back"
        Que = "perder en la vuelta del DXF la referencia de Z del tramo (RD-I2, D27)"
    }
    @{
        Nombre = "pozo-di-como-exterior"
        Archivo = "crates/redes-core/src/parts.rs"
        Patron = 'let r_int = \(p\.inner_diameter \* 0\.5\)\.max\(0\.05\);'
        Reemplazo = 'let r_int = (p.inner_diameter * 0.5 - wall).max(0.05);'
        Prueba = "the_declared_inner_diameter_is_the_inside_of_the_shaft"
        Que = "leer el DI declarado del pozo como diametro exterior: la pared se come el interior (RD-I3)"
    }
    @{
        Nombre = "pared-declarada-ignorada"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'declared_wall_m\(n\)\.unwrap_or\(PRESENTATION_WALL_M\)'
        Reemplazo = 'PRESENTATION_WALL_M'
        Destino = "piezas_de_respaldo"
        Prueba = "a_manhole_is_its_declared_inner_diameter_inside_with_its_wall_outside"
        Que = "dibujar la pared de presentacion aunque el diseno declare espesor_pared (RD-I3)"
    }
    @{
        Nombre = "dn-de-tramos-sin-coincidir"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.all\(\|l\| l\.dn == Some\(first\)\)'
        Reemplazo = '.all(|_| true)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_fitting_whose_pipes_disagree_is_the_sin_dato_symbol"
        Que = "dar a un accesorio sin DN el de su primer tramo aunque los tramos no coincidan (RD-I7)"
    }
    @{
        Nombre = "codo-angulo-suplementario"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'Some\(180\.0 - between\)'
        Reemplazo = 'Some(between)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_fitting_without_dn_takes_the_dn_its_pipes_agree_on"
        Que = "tomar como desviacion del codo el angulo entre sus tramos (RD-I7, D45)"
    }
    @{
        Nombre = "planta-sin-planta-inventada"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \(length, width\) = inputs::plant_footprint_m\(n\)\?;'
        Reemplazo = 'let (length, width) = inputs::plant_footprint_m(n).unwrap_or((20.0, 20.0));'
        Destino = "piezas_de_respaldo"
        Prueba = "the_plant_shape_does_not_follow_its_flow"
        Que = "inventar la planta de una planta de tratamiento sin largo ni ancho (RD-M4)"
    }
    @{
        Nombre = "familia-por-prefijo"
        Archivo = "crates/redes-core/src/family_key.rs"
        Patron = '\.find\(\|\(_, k\)\| \*k == key\)'
        Reemplazo = '.find(|(_, k)| k.starts_with(key))'
        Prueba = "a_key_reads_back_as_its_family"
        Que = "leer como familia una clave que solo es el principio de otra (F15-04, D56)"
    }
    @{
        Nombre = "unidad-de-cadena-sin-partes"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if let Some\(Geometry::Unit\(build\)\) = geometry \{[^}]*\}\)\s*\.collect\(\);\s*\}'
        Reemplazo = ''
        Prueba = "the_chain_units_are_built_by_their_own_parts"
        Que = "dibujar las unidades de la cadena con la pieza de respaldo y no con sus partes (F15-04)"
    }
    @{
        Nombre = "bombeo-sin-bombas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if Family::SewerPumping\.is\(&n\.family\) \|\| n\.ty == "bombeo" \{'
        Reemplazo = 'if n.ty == "bombeo" {'
        Prueba = "a_pumping_well_carries_its_pumps"
        Que = "dibujar una estacion de bombeo sin sus bombas (F15-04, ManholeKind)"
    }
    @{
        Nombre = "codo-ramas-como-desviacion"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'bend_deflection_deg\(n, pipes\)\.map\(\|d\| 180\.0 - d\)'
        Reemplazo = 'bend_deflection_deg(n, pipes).map(|d| d)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes"
        Que = "dibujar el angulo declarado del codo entre ramas y no como desviacion (RD-I7b, D45)"
    }
    @{
        Nombre = "codo-sin-girar"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'turn: is_in_line\(n\)\.then\(\|\| plan_turn\(n, &legs\)\)\.flatten\(\),'
        Reemplazo = 'turn: None,'
        Destino = "piezas_de_respaldo"
        Prueba = "a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes"
        Que = "no girar el codo ni la tee hacia sus tramos en planta (RD-I7b)"
    }
    @{
        Nombre = "codo-sin-espejo"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\(angle\(run\), other\.is_some_and\(\|o\| cross\(run, o\) < 0\.0\)\)'
        Reemplazo = '(angle(run), false)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes"
        Que = "girar el codo siempre a la izquierda aunque su segundo tramo salga a la derecha (RD-I7b)"
    }
    @{
        Nombre = "tee-rama-equivocada"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.min_by\(\|x, y\| dot\(x\.0, x\.1\)\.total_cmp\(&dot\(y\.0, y\.1\)\)\)'
        Reemplazo = '.max_by(|x, y| dot(x.0, x.1).total_cmp(&dot(y.0, y.1)))'
        Destino = "piezas_de_respaldo"
        Prueba = "a_tee_turns_its_run_and_branch_toward_its_pipes"
        Que = "tomar como paso de la tee dos tramos que no estan en linea (RD-I7b)"
    }
    @{
        Nombre = "accesorio-eje-como-sin-altura"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if inputs::is_in_line\(n\) \{\s*return in_line_parts\(n, pipes, lod\);\s*\}'
        Reemplazo = ''
        Destino = "piezas_de_respaldo"
        Prueba = "a_fitting_with_only_its_axis_height_is_centred_on_it"
        Que = "dibujar como disco sin altura el accesorio que solo trae cota_eje (RD-I7c)"
    }
    @{
        Nombre = "accesorio-apoyado-en-la-solera"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'mesh: turned\(part\.mesh, pipes\.turn\)\.mover\(\[0\.0, 0\.0, lift_m\]\),'
        Reemplazo = 'mesh: turned(part.mesh, pipes.turn),'
        Destino = "piezas_de_respaldo"
        Prueba = "a_fitting_with_an_invert_is_centred_on_the_pipe_axis"
        Que = "dejar el accesorio en su solera y no en el eje del tubo (RD-I7c, D27)"
    }
    @{
        Nombre = "eje-de-tramos-ignorado"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'if let Some\(mm\) = pipes\.axis_mm \{'
        Reemplazo = 'if let Some(mm) = None::<i64> {'
        Destino = "piezas_de_respaldo"
        Prueba = "a_fitting_with_an_invert_is_centred_on_the_pipe_axis"
        Que = "no centrar el accesorio en el eje dibujado de sus tramos (RD-I7c)"
    }
    @{
        Nombre = "simbolo-de-pozo-en-accesorio"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'if !is_dn_sized\(&n\.family\) \{\s*return declared_clear_diameter_m'
        Reemplazo = 'if true { return declared_clear_diameter_m'
        Destino = "piezas_de_respaldo"
        Prueba = "the_sin_dato_symbol_of_a_fitting_is_at_the_scale_of_its_pipes"
        Que = "dibujar el simbolo sin dato de un accesorio con el disco de 1,20 m de los pozos (RD-I7c)"
    }
    @{
        Nombre = "clave-sin-eje"
        Archivo = "crates/redes-core/src/mallas.rs"
        Patron = 'lift_mm: crate::piece_inputs::axis_lift_mm\(n, pipes\),'
        Reemplazo = 'lift_mm: None,'
        Prueba = "the_key_tells_how_far_up_an_in_line_piece_is_centred"
        Que = "compartir la malla de dos accesorios centrados a distinta altura (RD-I7c)"
    }
    @{
        Nombre = "tanque-elevado-fuste-inventado"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'shaft_height_m: positive\(n\.num\("altura_fuste"\)\)\?,'
        Reemplazo = 'shaft_height_m: positive(n.num("altura_fuste")).unwrap_or(6.0),'
        Destino = "piezas_de_respaldo"
        Prueba = "a_water_tank_is_its_declared_diameter_not_one_from_its_volume"
        Que = "inventar el fuste de un tanque elevado que no lo declara (RD-M10)"
    }
    @{
        Nombre = "tanque-por-volumen"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'let \(length_m, width_m\) = plant_footprint_m\(n\)\?;'
        Reemplazo = 'let (length_m, width_m) = plant_footprint_m(n).unwrap_or((10.0, 10.0));'
        Destino = "piezas_de_respaldo"
        Prueba = "a_water_tank_is_its_declared_diameter_not_one_from_its_volume"
        Que = "dibujar un tanque sin medidas declaradas en vez del simbolo sin dato (RD-M10)"
    }
    @{
        Nombre = "camara-altura-con-tope"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'chamber_shape\(inputs::declared_plan\(n\)\?\),\s*n\.altura_dato\(\)\? as f32,'
        Reemplazo = 'chamber_shape(inputs::declared_plan(n)?), (n.altura_dato()? as f32).clamp(0.8, 4.0),'
        Destino = "piezas_de_respaldo"
        Prueba = "a_chamber_is_its_declared_plan_and_height"
        Que = "limitar la altura de la camara a 0,8-4 m (RD-M10)"
    }
    @{
        Nombre = "arqueta-siempre-0-9"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'chamber_shape\(inputs::declared_plan\(n\)\?\)'
        Reemplazo = 'chamber_shape(inputs::declared_plan(n).unwrap_or(inputs::TankPlan::Rectangle { length_m: 0.9, width_m: 0.9 }))'
        Destino = "piezas_de_respaldo"
        Prueba = "a_box_is_its_declared_plan"
        Que = "dibujar la arqueta de 0,9 m aunque no declare su planta (RD-M10)"
    }
    @{
        Nombre = "descarga-dn-minimo"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let wall = inputs::outfall_headwall\(n, dn\);'
        Reemplazo = 'let wall = inputs::outfall_headwall(n, dn.max(250));'
        Destino = "piezas_de_respaldo"
        Prueba = "an_outfall_is_its_declared_dn"
        Que = "dibujar la descarga con un DN 250 como minimo (RD-M10)"
    }
    @{
        Nombre = "losa-de-tanque-fija"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'positive\(n\.num\("espesor_losa"\)\)\.unwrap_or\(PRESENTATION_ROOF_M\)'
        Reemplazo = 'positive(n.num("espesor_losa")).map(|_| PRESENTATION_ROOF_M).unwrap_or(PRESENTATION_ROOF_M)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_tank_roof_and_shaft_are_declared_or_said"
        Que = "dibujar la losa del tanque de presentacion aunque declare su espesor (RD-M10b)"
    }
    @{
        Nombre = "dado-altura-fija"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'Some\(\(length, width, positive\(n\.num\("altura"\)\)\?\)\)'
        Reemplazo = 'Some((length, width, 0.5))'
        Destino = "piezas_de_respaldo"
        Prueba = "a_thrust_block_is_its_declared_box"
        Que = "inventar la altura del dado de anclaje (RD-M10b)"
    }
    @{
        Nombre = "hito-altura-fija"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'benchmark_height_m\(n: &Node\) -> Option<f64> \{\s*positive\(n\.num\("altura"\)\)'
        Reemplazo = 'benchmark_height_m(n: &Node) -> Option<f64> { Some(1.0).or(positive(n.num("altura")))'
        Destino = "piezas_de_respaldo"
        Prueba = "a_benchmark_stands_its_declared_height"
        Que = "dibujar el hito de 1 m aunque declare otra altura o ninguna (RD-M10b)"
    }
    @{
        Nombre = "tapa-con-minimo"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'millimetres\(n, "diametro_tapa"\)\.or_else'
        Reemplazo = 'millimetres(n, "diametro_tapa").map(|d| d.max(1.0)).or_else'
        Destino = "piezas_de_respaldo"
        Prueba = "a_cover_is_its_declared_opening"
        Que = "agrandar la tapa a 1 m como minimo (RD-M10b)"
    }
    @{
        Nombre = "receptor-ancho-fijo"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'receiving_body_width_m\(n: &Node\) -> Option<f64> \{\s*positive\(n\.num\("ancho"\)\)'
        Reemplazo = 'receiving_body_width_m(n: &Node) -> Option<f64> { positive(n.num("ancho")).map(|_| 8.0)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_receiving_body_is_its_declared_width"
        Que = "dibujar el cuerpo receptor de 8 m sin importar su ancho (RD-M10b)"
    }
    @{
        Nombre = "escalera-paso-fijo"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let step = inputs::ladder_step_m\(n\)\.unwrap_or\(inputs::PRESENTATION_LADDER_STEP_M\) as f32;'
        Reemplazo = 'let step = inputs::PRESENTATION_LADDER_STEP_M as f32;'
        Destino = "piezas_de_respaldo"
        Prueba = "a_ladder_is_its_declared_height_step_and_width"
        Que = "poner los peldanos a 0,30 m aunque la escalera declare su paso (RD-M10b)"
    }
    @{
        Nombre = "cruce-camisa-minima"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\.map_or\(inputs::SYMBOL_THICKNESS_M, \|d\| d\) \* 0\.5'
        Reemplazo = '.map_or(inputs::SYMBOL_THICKNESS_M, |d| d.max(0.6)) * 0.5'
        Destino = "piezas_de_respaldo"
        Prueba = "a_crossing_is_its_declared_length_and_sleeve"
        Que = "agrandar la camisa del cruce a 0,6 m como minimo (RD-M10b)"
    }
    @{
        Nombre = "llave-recorta-tubo"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'Some\(Family::Valve \| Family::Cock \| Family::Hydrant\) => 0\.0'
        Reemplazo = 'Some(Family::Valve | Family::Hydrant) => 0.0'
        Destino = "piezas_de_respaldo"
        Prueba = "a_pipe_runs_to_the_centre_of_a_cock"
        Que = "parar el tubo antes del centro de una llave de paso (RD-M10b)"
    }
    @{
        Nombre = "alcantarilla-sin-azimut"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.map\(\|a\| \(90\.0 - a\)\.to_radians\(\)\)'
        Reemplazo = '.map(|_| 0.0)'
        Destino = "piezas_de_respaldo"
        Prueba = "a_road_culvert_is_its_declared_barrel_axis_and_headwalls"
        Que = "dibujar la alcantarilla hacia el este aunque declare su azimut (RD-M9)"
    }
    @{
        Nombre = "alcantarilla-sin-pared"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'millimetres\(n, "diametro_alcantarilla"\)\? \+ 2\.0 \* wall'
        Reemplazo = 'millimetres(n, "diametro_alcantarilla")?'
        Destino = "piezas_de_respaldo"
        Prueba = "a_road_culvert_is_its_declared_barrel_axis_and_headwalls"
        Que = "dibujar el barril de la alcantarilla sin su pared (RD-M9)"
    }
    @{
        Nombre = "adaptador-dos-bridas"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'one_flange: n\.ty == "adaptador_brida_espiga",'
        Reemplazo = 'one_flange: false,'
        Destino = "piezas_de_respaldo"
        Prueba = "a_flange_adapter_has_one_declared_flange"
        Que = "dibujar el adaptador brida-espiga con dos bridas (RD-M9)"
    }
    @{
        Nombre = "brida-siempre-de-presentacion"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'flange_thickness_m: millimetres\(n, "espesor_brida"\)\s*\.unwrap_or'
        Reemplazo = 'flange_thickness_m: None.unwrap_or'
        Destino = "piezas_de_respaldo"
        Prueba = "a_flange_adapter_has_one_declared_flange"
        Que = "dibujar la brida de 25 mm aunque declare su espesor (RD-M9)"
    }
    @{
        Nombre = "alcantarilla-ifc-proxy"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'F::Crossing if subtype == "alcantarilla_vial" => \("IfcPipeSegment", "CULVERT"\),'
        Reemplazo = ''
        Destino = "piezas_de_respaldo"
        Prueba = "the_new_pieces_have_their_ifc_class"
        Que = "exportar la alcantarilla vial como proxy en IFC (RD-M9)"
    }
    @{
        Nombre = "junta-sin-puertos"
        Archivo = "crates/redes-core/src/pieces.rs"
        Patron = 'Family::Fitting if FLANGED_IN_LINE\.contains\(&subtype\) =>'
        Reemplazo = 'Family::Fitting if FLANGED_IN_LINE.is_empty() =>'
        Destino = "integridad"
        Prueba = "the_piece_table_says_what_the_recipes_say"
        Que = "olvidar las bocas de la junta de desmontaje y del adaptador (RD-M9)"
    }
    @{
        Nombre = "datum-superficies-sin-comparar"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = '\.filter\(\|t\| t\.name != incoming\.name && t\.vertical_datum != new\)'
        Reemplazo = '.filter(|_| false)'
        Destino = "topografia"
        Prueba = "a_new_surface_in_another_datum_than_the_others_is_warned_of"
        Que = "no comparar el datum vertical de una superficie nueva con las demas (RD-T1)"
    }
    @{
        Nombre = "datum-contra-la-que-reemplaza"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = '\.filter\(\|t\| t\.name != incoming\.name && '
        Reemplazo = '.filter(|t| '
        Destino = "topografia"
        Prueba = "a_new_surface_in_another_datum_than_the_others_is_warned_of"
        Que = "avisar del datum contra la propia superficie que la importacion reemplaza (RD-T1)"
    }
    @{
        Nombre = "nivelacion-igm-otra-clave"
        Archivo = "crates/redes-core/src/base/delivery.rs"
        Patron = '#\[serde\(rename = "nivelacion_igm"\)\]'
        Reemplazo = '#[serde(rename = "nivelacion-igm")]'
        Destino = "topografia"
        Prueba = "a_survey_on_the_igm_levelling_network_enters_and_keeps_its_datum"
        Que = "no leer el datum nivelacion_igm del archivo (RD-T2, D29)"
    }
    @{
        Nombre = "cota-imposible-sin-mirar"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'let impossible = \|z: f64\| z\.abs\(\) > MAX_ABS_HEIGHT_M;'
        Reemplazo = 'let impossible = |_z: f64| false;'
        Destino = "topografia"
        Prueba = "an_impossible_height_is_e_topo_cota"
        Que = "dejar entrar al TIN cotas de mas de 100 km (RD-T3)"
    }
    @{
        Nombre = "cota-de-punto-excluido"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = '\.filter\(\|q\| q\.class\.enters_tin\(\) && impossible\(q\.z\)\)'
        Reemplazo = '.filter(|q| impossible(q.z))'
        Destino = "topografia"
        Prueba = "an_impossible_height_is_e_topo_cota"
        Que = "rechazar por su cota un punto excluido, que no es terreno (RD-T3)"
    }
    @{
        Nombre = "cota-de-nube-sin-mirar"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'check_heights\(&file\)\?;'
        Reemplazo = ''
        Prueba = "a_ground_point_with_an_impossible_height_is_e_topo_cota"
        Que = "no mirar las cotas de una nube LAS ni de un levantamiento (RD-T3)"
    }
    @{
        Nombre = "centinela-exacto"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = '!is_nodata\(z, nd\)'
        Reemplazo = 'z != nd'
        Destino = "topografia"
        Prueba = "a_grid_value_next_to_the_nodata_sentinel_is_nodata"
        Que = "comparar el sin_dato de la malla con igualdad exacta (RD-T3)"
    }
    @{
        Nombre = "centinela-tolerancia-absoluta"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'NODATA_RELATIVE_TOLERANCE \* nodata\.abs\(\)\.max\(1\.0\)'
        Reemplazo = '0.5'
        Destino = "topografia"
        Prueba = "a_grid_value_next_to_the_nodata_sentinel_is_nodata"
        Que = "tomar por sin_dato una cota a 10 cm del centinela (RD-T3)"
    }
    @{
        Nombre = "area-de-uso-sin-mirar"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'let Some\(area\) = source\.area_of_use\(\) else \{'
        Reemplazo = 'let Some(area) = None::<crate::crs::AreaOfUse> else {'
        Destino = "topografia"
        Prueba = "coordinates_outside_the_area_of_use_are_e_crs_fuera_de_area"
        Que = "no comprobar el area de uso del CRS declarado (RD-T4)"
    }
    @{
        Nombre = "area-de-uso-solo-esquinas"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '    if outside\.is_empty\(\) \{\r?\n        return Ok\(\(\)\);'
        Reemplazo = '    if false {
        return Ok(());'
        Prueba = "only_points_outside_the_area_of_use_are_an_error"
        Que = "rechazar por las esquinas del rectangulo aunque ningun punto quede fuera (RD-T4)"
    }
    @{
        Nombre = "area-de-uso-ortofoto"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'let corners = image_corners\(&georef, source_w, source_h\);'
        Reemplazo = 'let corners: [(f64, f64); 0] = [];'
        Prueba = "a_photo_outside_the_area_of_use_of_its_crs_is_refused"
        Que = "colocar una ortofoto con numeros de otra zona sin mirar el area de uso (RD-T4)"
    }
    @{
        Nombre = "area-sin-margen-ecuador"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = '\{\s+-margin_deg\s+\}'
        Reemplazo = '{ 0.0 }'
        Prueba = "the_margin_widens_the_band_and_the_equator_side_but_not_the_pole"
        Que = "no dar margen al otro lado del ecuador: el norte de Ecuador en 17S quedaria fuera (RD-T4, D37)"
    }
    @{
        Nombre = "zona-utm-sirgas-sur"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = '31977\.\.=31985 => Some\(\(code - 31977 \+ 17, true\)\)'
        Reemplazo = '31977..=31985 => Some((code - 31977 + 18, true))'
        Prueba = "utm_codes_carry_the_epsg_band_and_hemisphere_of_their_zone"
        Que = "dar a SIRGAS 2000 / UTM sur la zona siguiente (RD-T4)"
    }
    @{
        Nombre = "recubrimiento-solo-vertices"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'if p\.terrain\.is_some\(\) && length > 0\.0 \{'
        Reemplazo = 'if false {'
        Destino = "validar"
        Prueba = "recubrimiento_a_lo_largo_del_tramo_con_abscisa"
        Que = "medir el recubrimiento solo en los vertices: un tramo que asoma a media longitud cumple (RD-I4)"
    }
    @{
        Nombre = "recubrimiento-sin-abscisa"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'h\.abscisa = Some\(chainage\);'
        Reemplazo = 'h.abscisa = None;'
        Destino = "validar"
        Prueba = "recubrimiento_a_lo_largo_del_tramo_con_abscisa"
        Que = "no decir la abscisa del hallazgo de recubrimiento (RD-I4)"
    }
    @{
        Nombre = "tapa-terreno-callada"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'if off\.abs\(\) > tolerance \+ 1e-9 \{'
        Reemplazo = 'if false {'
        Destino = "validar"
        Prueba = "a_cover_half_a_metre_under_the_tin_is_a_finding"
        Que = "no informar una tapa 0,5 m bajo el TIN de referencia (F18-07)"
    }
    @{
        Nombre = "tapa-terreno-sin-signo"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'let off = declared - ground;'
        Reemplazo = 'let off = (declared - ground).abs();'
        Destino = "validar"
        Prueba = "a_cover_half_a_metre_under_the_tin_is_a_finding"
        Que = "decir que una tapa bajo el TIN esta sobre el (F18-07)"
    }
    @{
        Nombre = "tapa-terreno-sin-tapa"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = '\.or_else\(\|\| n\.cota_tapa\(\)\.map\(\|z\| \(z, "tapa"\)\)\)'
        Reemplazo = '.or(None)'
        Destino = "validar"
        Prueba = "a_cover_half_a_metre_under_the_tin_is_a_finding"
        Que = "no comparar la tapa de un nodo que no declara rasante (F18-07)"
    }
    @{
        Nombre = "tapa-terreno-tapa-primero"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'n\.cota_terreno\(\)\s*\.map\(\|z\| \(z, "terreno"\)\)'
        Reemplazo = 'n.cota_tapa().map(|z| (z, "terreno"))'
        Destino = "validar"
        Prueba = "the_declared_ground_goes_before_the_cover_and_without_both_it_is_not_evaluable"
        Que = "comparar la tapa de un tanque con el TIN aunque declare su rasante (F18-07, D62)"
    }
    @{
        Nombre = "tapa-terreno-umbral-inventado"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'ground::cover_vs_ground\(p, reglas\.tapa_terreno_tolerancia_m, &mut cx\);'
        Reemplazo = 'ground::cover_vs_ground(p, reglas.tapa_terreno_tolerancia_m.or(Some(0.1)), &mut cx);'
        Destino = "validar"
        Prueba = "without_terrain_or_tolerance_the_ground_rules_say_so_once"
        Que = "suponer una tolerancia de la tapa frente al TIN que el usuario no dio (F18-07, D62)"
    }
    @{
        Nombre = "fuera-terreno-nodo-callado"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'if ground_at\(t, n\.pos\)\.is_some\(\) \{'
        Reemplazo = 'if true {'
        Destino = "validar"
        Prueba = "an_object_off_the_tin_is_a_finding"
        Que = "no informar un nodo sin TIN debajo (F18-07)"
    }
    @{
        Nombre = "fuera-terreno-solo-vertices"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'while length > 0\.0 && k \* COVER_SAMPLE_STEP_M < end - 1e-9 \{'
        Reemplazo = 'while false {'
        Destino = "validar"
        Prueba = "an_object_off_the_tin_is_a_finding"
        Que = "mirar un tramo fuera del TIN solo en sus vertices (F18-07)"
    }
    @{
        Nombre = "fuera-terreno-sin-terreno-callado"
        Archivo = "crates/redes-core/src/validar/ground.rs"
        Patron = 'cx\.rule_not_evaluable\(OFF_THE_GROUND, NO_REFERENCE_SURFACE\);'
        Reemplazo = ''
        Destino = "validar"
        Prueba = "without_terrain_or_tolerance_the_ground_rules_say_so_once"
        Que = "no decir que falta la superficie de referencia en fuera_terreno (F18-07)"
    }
    @{
        Nombre = "salida-sobre-llegada-muda"
        Archivo = "crates/redes-core/src/validar/outlet.rs"
        Patron = 'if rise > 1e-9 \{'
        Reemplazo = 'if false {'
        Destino = "validar"
        Prueba = "salida_por_encima_de_la_llegada"
        Que = "no informar la solera de salida por encima de la de llegada (RD-I6)"
    }
    @{
        Nombre = "salida-mezcla-referencias"
        Archivo = "crates/redes-core/src/validar/outlet.rs"
        Patron = 'if o\.0 != i\.0 \{'
        Reemplazo = 'if false {'
        Destino = "validar"
        Prueba = "salida_sobre_llegada_por_la_clave_declarada"
        Que = "comparar una clave con una solera sin convertir (RD-I6, D27)"
    }
    @{
        Nombre = "paso-centro-empate-ultimo"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'd2\(new\) < d2\(kept\)'
        Reemplazo = 'd2(new) <= d2(kept)'
        Prueba = "thinning_keeps_the_point_nearest_the_cell_centre"
        Que = "en un empate de distancia al centro quedarse con el ultimo punto del archivo (RD-T5)"
    }
    @{
        Nombre = "paso-bajo-empate-ultimo"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'ThinningRule::Lowest => new\.z < kept\.z'
        Reemplazo = 'ThinningRule::Lowest => new.z <= kept.z'
        Prueba = "thinning_keeps_the_lowest_point_only_when_asked"
        Que = "en un empate de cota quedarse con el ultimo punto del archivo (RD-T5)"
    }
    @{
        Nombre = "paso-mas-bajo-por-omision"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\} else \{\s+redes_core::api::importar::ThinningRule::NearestCentre'
        Reemplazo = '} else { redes_core::api::importar::ThinningRule::Lowest'
        Prueba = "thinning_is_asked_for_and_recorded"
        Paquete = "redes-cli"
        Destino = "nube_las"
        Que = "conservar el punto mas bajo de cada celda sin --paso-mas-bajo (RD-T5)"
    }
    @{
        Nombre = "solape-no-se-excluye"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'if r\.overlap && options\.exclude_overlap \{'
        Reemplazo = 'if false {'
        Prueba = "overlap_points_are_counted_and_left_out_on_request"
        Que = "dejar los puntos de solape con --sin-solape (RD-T6)"
    }
    @{
        Nombre = "solape-sin-bandera"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'raw\[15\] & OVERLAP_FLAG != 0,'
        Reemplazo = 'false,'
        Prueba = "overlap_points_are_counted_and_left_out_on_request"
        Que = "no leer la bandera de solape de LAS 1.4 (RD-T6)"
    }
    @{
        Nombre = "nodata-ignorado"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'let Some\(nodata\) = nodata else \{'
        Reemplazo = 'let Some(nodata) = None::<f64> else {'
        Prueba = "the_nodata_of_a_geotiff_is_transparent"
        Que = "dibujar el borde GDAL_NODATA de un GeoTIFF como imagen (RD-T7)"
    }
    @{
        Nombre = "nodata-una-banda"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = '\.all\(\|&v\| is_nodata\(v\)\)'
        Reemplazo = '.any(|&v| is_nodata(v))'
        Prueba = "the_nodata_of_a_geotiff_is_transparent"
        Que = "borrar un pixel oscuro con una sola banda en el valor GDAL_NODATA (RD-T7)"
    }
    @{
        Nombre = "epoca-sin-aviso"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'f\.epoch\.filter\(\|e\| \(e - epoch\)\.abs\(\) > EPOCH_TOLERANCE\)'
        Reemplazo = 'f.epoch.filter(|_| false)'
        Prueba = "deliveries_in_two_epochs_warn"
        Paquete = "redes-cli"
        Destino = "epoca"
        Que = "no avisar de una entrega en otra epoca (RD-T10)"
    }
    @{
        Nombre = "towgs84-sin-no-publicada"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = '; exactitud no publicada\)",'
        Reemplazo = ')",'
        Destino = "ingesta"
        Prueba = "a_declared_towgs84_says_its_accuracy_is_not_published"
        Que = "callar que un towgs84 del usuario no tiene exactitud publicada (RD-T9)"
    }
    @{
        Nombre = "towgs84-exactitud-parcial"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'accuracy_m: plan\.accuracy_m\.filter\(\|_\| !plan\.unpublished_accuracy\),'
        Reemplazo = 'accuracy_m: plan.accuracy_m,'
        Prueba = "proj_strings_need_a_datum_that_reaches_wgs84"
        Que = "dar por exactitud total la de los otros pasos cuando un towgs84 no tiene la suya (RD-T9)"
    }
    @{
        Nombre = "datum-a-otra-altura"
        Archivo = "crates/redes-core/src/crs.rs"
        Patron = 'helmert\.apply\(geocentric\(\*from, lon, lat, 0\.0\), \*reverse\)'
        Reemplazo = 'helmert.apply(geocentric(*from, lon, lat, 3000.0), *reverse)'
        Prueba = "the_datum_shift_at_height_zero_against_3000_m_in_ecuador"
        Que = "cambiar de datum a otra altura que la documentada, 0 m (RD-T11)"
    }
    @{
        Nombre = "wkt2-compuesto-sin-leer"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'const COMPOUND_KEYWORDS: \[&str; 2\] = \["COMPD_CS", "COMPOUNDCRS"\];'
        Reemplazo = 'const COMPOUND_KEYWORDS: [&str; 2] = ["COMPD_CS", "COMPD_CS"];'
        Prueba = "a_cloud_with_a_wkt2_compound_crs_gives_crs_and_vertical_datum"
        Que = "tomar un COMPOUNDCRS de WKT 2 por un CRS horizontal y perder su datum vertical (RD-T12)"
    }
    @{
        Nombre = "wkt2-id-sin-leer"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'let at = \["AUTHORITY", "ID"\]'
        Reemplazo = 'let at = ["AUTHORITY", "AUTHORITY"]'
        Prueba = "a_cloud_with_a_wkt2_compound_crs_gives_crs_and_vertical_datum"
        Que = "no leer el ID[""EPSG"",...] de WKT 2 del CRS vertical (RD-T12)"
    }
    @{
        Nombre = "wkt-palabra-dentro-de-otra"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = '\.is_some_and\(\|c\| c\.is_ascii_alphanumeric\(\) \|\| c == ''_''\)'
        Reemplazo = '.is_some_and(|_| false)'
        Prueba = "a_wkt2_compound_crs_splits_into_horizontal_and_vertical"
        Que = "tomar GEOGCRS dentro de BASEGEOGCRS por la palabra clave (RD-T12)"
    }
    @{
        Nombre = "ortofoto-ycbcr-sin-leer"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'if is_tiff\(path\)\s+&& let Some\(rgb\)'
        Reemplazo = 'if false && let Some(rgb)'
        Prueba = "a_jpeg_ycbcr_tiff_enters_as_rgb_and_other_ycbcr_is_refused_clearly"
        Que = "dejar el TIFF JPEG-YCbCr de GDAL al crate image, que no lo lee (RD-T8)"
    }
    @{
        Nombre = "ortofoto-ycbcr-sin-coeficiente"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'channel\(y \+ 1\.402 \* cr\)'
        Reemplazo = 'channel(y + cr)'
        Prueba = "a_jpeg_ycbcr_tiff_enters_as_rgb_and_other_ycbcr_is_refused_clearly"
        Que = "pasar YCbCr a RGB sin el coeficiente JFIF del rojo (RD-T8)"
    }
    @{
        Nombre = "ortofoto-16-bits-callados"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = '\.then_some\(FROM_16_BITS\);'
        Reemplazo = '.then_some(FROM_16_BITS).filter(|_| false);'
        Prueba = "a_16_bit_photo_enters_at_full_scale_and_says_so"
        Que = "llevar una ortofoto de 16 bits a 8 sin decirlo en formato_origen (RD-T8)"
    }
    @{
        Nombre = "procedencia-sin-diagonal"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'std::iter::once\(file\)\.chain\(triangulation\)'
        Reemplazo = 'std::iter::once(file).chain(triangulation.filter(|_| false))'
        Prueba = "the_provenance_names_the_grid_diagonal_under_its_file"
        Que = "callar en la Procedencia del inspector la diagonal fija de la malla (RD-T13)"
    }
    @{
        Nombre = "epoca-sin-guardar"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'epoch: incoming\.epoch,'
        Reemplazo = 'epoch: None,'
        Prueba = "deliveries_in_two_epochs_warn"
        Paquete = "redes-cli"
        Destino = "epoca"
        Que = "no guardar en fuentes la epoca de la topografia (RD-T10)"
    }
    @{
        Nombre = "epoca-doble-declaracion"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\(Some\(f\), Some\(g\)\) if \(f - g\)\.abs\(\) > EPOCH_TOLERANCE =>'
        Reemplazo = '(Some(f), Some(g)) if f.is_nan() && g.is_nan() =>'
        Prueba = "the_epoch_is_declared_once_and_is_a_decimal_year"
        Paquete = "redes-cli"
        Destino = "epoca"
        Que = "aceptar una epoca en el archivo y otra en --epoca (RD-T10)"
    }
    @{
        Nombre = "umbral-sin-fuente"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'finding\.threshold_source = sources\.of_finding\(p, finding\);'
        Reemplazo = 'finding.threshold_source = String::new();'
        Prueba = "each_finding_names_the_source_of_its_threshold"
        Paquete = "redes-cli"
        Destino = "validar"
        Que = "no decir de donde sale el umbral de cada hallazgo (RD-I8, D28)"
    }
    @{
        Nombre = "umbral-cambiado-como-referencia"
        Archivo = "crates/redes-core/src/validar/threshold_source.rs"
        Patron = 'None => UNDECLARED_PROJECT_THRESHOLD\.to_string\(\),'
        Reemplazo = 'None => REDES_REFERENCE.to_string(),'
        Prueba = "a_reference_value_is_not_a_norm_and_a_changed_one_without_file_says_so"
        Que = "llamar referencia de Redes a un umbral del proyecto que no es el de referencia (RD-I8)"
    }
    @{
        Nombre = "umbral-archivo-olvidado"
        Archivo = "crates/redes-cli/src/validar.rs"
        Patron = 'reglas\.sources\.insert\(key\.clone\(\), file_label\.clone\(\)\);'
        Reemplazo = 'let _ = (key, &file_label);'
        Prueba = "each_finding_names_the_source_of_its_threshold"
        Paquete = "redes-cli"
        Destino = "validar"
        Que = "no apuntar el archivo --reglas como fuente de sus umbrales (RD-I8)"
    }
    @{
        Nombre = "panel-sin-fuente-umbral"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'format!\("umbral: \{\}", h\.threshold_source\)'
        Reemplazo = 'String::from("umbral")'
        Prueba = "the_listed_finding_names_its_threshold_source"
        Paquete = "redes-app"
        Que = "no mostrar la fuente del umbral en el panel Validacion (RD-I8)"
    }
    @{
        Nombre = "longitud-3d-de-dibujo"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'if self\.falta\(COTA_VERTICES\) && self\.path\.len\(\) > 2 \{'
        Reemplazo = 'if false {'
        Prueba = "interpolated_vertex_heights_are_not_a_3d_length"
        Que = "dar longitud 3D con cotas de vertices interpoladas para dibujar (RD-M5, D30)"
    }
    @{
        Nombre = "longitud-planta-como-3d"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'Ok\(length\) => \(LengthMeasure::Grid3d, length\),'
        Reemplazo = 'Ok(_) => (LengthMeasure::Grid3d, l.length_2d()),'
        Prueba = "a_sloped_link_gives_its_3d_grid_length_with_the_plan_one_beside"
        Que = "rotular 3D la longitud en planta (RD-M5, D30)"
    }
    @{
        Nombre = "csv-sin-medida"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'f\.medida\.map\(LengthMeasure::label\)\.unwrap_or_default\(\),'
        Reemplazo = 'String::new(),'
        Prueba = "a_sloped_link_gives_its_3d_grid_length_with_the_plan_one_beside"
        Que = "sacar el CSV de cantidades sin decir que mide la longitud (RD-M5)"
    }
    @{
        Nombre = "inspector-longitud-en-planta"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'measured_3d\(Some\(format!\("\{length:\.2\} m"\)\), FROM_DECLARED_VERTICES_3D\)'
        Reemplazo = 'measured_3d(Some(format!("{:.2} m", l.length_2d())), FROM_DECLARED_VERTICES_3D)'
        Prueba = "the_3d_length_is_measured_on_the_declared_vertices_and_the_declared_one_stays_beside"
        Paquete = "redes-core"
        Que = "dar en el inspector la longitud en planta como 3D (RD-M5)"
    }
    @{
        Nombre = "inspector-longitud-declarada-oculta"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'rows\.extend\(declared_lengths\(p, l\)\);'
        Reemplazo = 'let _ = declared_lengths(p, l);'
        Prueba = "the_3d_length_is_measured_on_the_declared_vertices_and_the_declared_one_stays_beside"
        Paquete = "redes-core"
        Que = "callar en el inspector la longitud que declara la entrega (F18-03)"
    }
    @{
        Nombre = "inspector-diez-atributos"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'rows\.sort_by_key\(\|r\| r\.value\.is_none\(\)\);'
        Reemplazo = 'rows.sort_by_key(|r| r.value.is_none()); rows.truncate(10);'
        Prueba = "every_registry_attribute_is_listed_declared_first_with_unit_and_source"
        Paquete = "redes-core"
        Que = "volver a mostrar solo los diez primeros atributos de la familia (F18-03)"
    }
    @{
        Nombre = "inspector-atributo-sin-fuente"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'source: value\.as_ref\(\)\.map\(\|_\| source\.to_string\(\)\),'
        Reemplazo = 'source: None,'
        Prueba = "every_registry_attribute_is_listed_declared_first_with_unit_and_source"
        Paquete = "redes-core"
        Que = "mostrar un atributo declarado sin su fuente (F18-03)"
    }
    @{
        Nombre = "inspector-tapa-de-dibujo"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = '"cota_tapa" => Some\(n\.cota_tapa\(\)\),'
        Reemplazo = '"cota_tapa" => Some(Some(n.z_rim)),'
        Prueba = "the_heights_and_the_nominal_diameter_are_read_from_the_model_fields"
        Paquete = "redes-core"
        Que = "dar como atributo la cota de tapa de dibujo que la entrega no trajo (F18-03, F12-03)"
    }
    @{
        Nombre = "inspector-fuente-adivinada"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = '\(Some\(f\), None\) => format!'
        Reemplazo = '(Some(f), _) => format!'
        Prueba = "the_only_network_delivery_names_the_source_of_every_declared_attribute"
        Paquete = "redes-core"
        Que = "atribuir los atributos a la primera entrega cuando hay varias (D63)"
    }
    @{
        Nombre = "inspector-sin-linea-de-fuente"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.filter\(\|s\| Some\(\*s\) != next_source\)'
        Reemplazo = '.filter(|_| false)'
        Prueba = "the_inspector_lists_every_attribute_of_a_manhole_and_a_pipe_like_the_cli"
        Paquete = "redes-app"
        Que = "callar en el inspector la fuente de los atributos y de las longitudes (F18-03)"
    }
    @{
        Nombre = "inspector-tramo-sin-atributos"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = 'attribute_rows\(api::inspector::link_attributes\(&s\.project, l\), right\)'
        Reemplazo = 'right'
        Prueba = "the_inspector_lists_every_attribute_of_a_manhole_and_a_pipe_like_the_cli"
        Paquete = "redes-app"
        Que = "no listar los atributos del tramo en el inspector (F18-03)"
    }
    @{
        Nombre = "teclado-flechas-sin-girar"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 's\.cam\.orbit\(d_azimuth, d_elevation\);'
        Reemplazo = ''
        Prueba = "the_focus_notice_names_the_arrows_and_the_arrows_turn_the_view"
        Paquete = "redes-app"
        Que = "que las flechas no giren la vista aunque el aviso lo diga (F18-05)"
    }
    @{
        Nombre = "teclado-arriba-gira-en-azimut"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'Key::Up => Some\(\(0\.0, ELEVATION_STEP_DEG\)\),'
        Reemplazo = 'Key::Up => Some((ELEVATION_STEP_DEG, 0.0)),'
        Prueba = "the_focus_notice_names_the_arrows_and_the_arrows_turn_the_view"
        Paquete = "redes-app"
        Que = "que la flecha arriba gire alrededor del eje vertical en vez de elevar (F18-05)"
    }
    @{
        Nombre = "teclado-sin-conectar"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'on_key: Some\(keyboard::on_key\),'
        Reemplazo = 'on_key: None,'
        Prueba = "the_focus_notice_names_the_arrows_and_the_arrows_turn_the_view"
        Paquete = "redes-app"
        Que = "no conectar las flechas a la ventana (F18-05)"
    }
    @{
        Nombre = "teclado-aviso-sin-flechas"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = '"Foco: rueda para acercar, \{\}",'
        Reemplazo = '"Foco: rueda para acercar{:.0}",'
        Prueba = "the_focus_notice_names_the_arrows_and_the_arrows_turn_the_view"
        Paquete = "redes-app"
        Que = "callar en el aviso del foco lo que hacen las flechas (F18-05)"
    }
    @{
        Nombre = "teclado-flechas-con-modificador"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'if ev\.mods != Mods::default\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "other_keys_and_chords_do_not_turn_the_view"
        Paquete = "redes-app"
        Que = "girar con Mayús+flecha y quitarle los atajos a Rune (F18-05)"
    }
    @{
        Nombre = "seleccion-codigo-inexistente"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = 'if p\.node_by_code\(code\)\.is_some\(\) \|\| p\.link_by_code\(code\)\.is_some\(\) \{'
        Reemplazo = 'if true {'
        Prueba = "an_unknown_or_missing_code_is_a_clear_error"
        Paquete = "redes-app"
        Que = "capturar sin el objeto cuando el código no existe (F18-05)"
    }
    @{
        Nombre = "seleccion-solo-nodos"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = ' \|\| p\.link_by_code\(code\)\.is_some\(\)'
        Reemplazo = ''
        Prueba = "a_scene_with_a_selection_shows_the_object_in_the_inspector"
        Paquete = "redes-app"
        Que = "no dejar seleccionar un tramo con --seleccion (F18-05)"
    }
    @{
        Nombre = "seleccion-sin-codigo"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = '\.filter\(\|c\| !c\.starts_with\("--"\)\)'
        Reemplazo = ''
        Prueba = "an_unknown_or_missing_code_is_a_clear_error"
        Paquete = "redes-app"
        Que = "tomar la opción siguiente como código de --seleccion (F18-05)"
    }
    @{
        Nombre = "seleccion-sin-clave-en-el-arbol"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.key\("inspector-codigo"\)'
        Reemplazo = ''
        Prueba = "a_scene_with_a_selection_shows_the_object_in_the_inspector"
        Paquete = "redes-app"
        Que = "quitar al título del inspector la clave que busca --tree (F18-05)"
    }
    @{
        Nombre = "revision-distancia-sin-ajustar"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'view\.distance = fitting_distance\(&view, points, closest, clear, centred\);'
        Reemplazo = 'view.distance = MAX_DISTANCE_M;'
        Prueba = "every_object_of_the_chain_has_a_finite_view_that_shows_it"
        Paquete = "redes-app"
        Que = "encuadrar desde lejos sin ajustar la distancia al objeto (F18-22)"
    }
    @{
        Nombre = "revision-tramo-de-costado"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'azimuths_deg: off_axis_azimuths\(heading\),'
        Reemplazo = 'azimuths_deg: vec![(heading + 90.0) as f32],'
        Prueba = "a_framed_link_reads_as_a_tube_and_not_a_line"
        Paquete = "redes-app"
        Que = "mirar el tramo de costado, donde un colector largo es una línea (F18-22)"
    }
    @{
        Nombre = "revision-nodo-sin-tramos"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'points\.extend\(near\);'
        Reemplazo = ''
        Prueba = "a_manhole_is_framed_with_the_pipes_that_reach_it"
        Paquete = "redes-app"
        Que = "encuadrar el pozo sin los tramos que llegan y salen (F18-22)"
    }
    @{
        Nombre = "revision-cotas-sin-dato"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = '\.map\(\|\[x, y, z\]\| \[x, y, if z\.is_finite\(\) \{ z \} else \{ fallback \}\]\)'
        Reemplazo = '.map(|q| q)'
        Prueba = "a_link_without_heights_is_framed_at_a_finite_distance"
        Paquete = "redes-app"
        Que = "encuadrar un tramo sin cotas con alturas NaN (RD-M5c, F18-22)"
    }
    @{
        Nombre = "revision-sin-abrir-terreno"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'self\.works_visible = api::escena::WorksVisible::AroundSelection;'
        Reemplazo = ''
        Prueba = "the_review_view_opens_the_ground_around_the_object_unless_the_user_chose"
        Paquete = "redes-app"
        Que = "dejar lo enterrado tapado por el terreno en la vista de revisión (F18-22)"
    }
    @{
        Nombre = "revision-seleccion-sin-encuadre"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = 's\.frame_for_review\(&code\);'
        Reemplazo = ''
        Prueba = "the_selection_of_a_capture_is_framed_for_review"
        Paquete = "redes-app"
        Que = "capturar con --seleccion sin encuadrar el objeto (F18-22)"
    }
    @{
        Nombre = "validar-unidad-sin-caja"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'let mut points = Vec::from\(corners\(piece\)\);[\s\S]*?points\.extend_from_slice\(also\);'
        Reemplazo = 'let mut points = vec![middle];'
        Prueba = "the_validar_scene_frames_a_unit_s_whole_piece_in_the_clear"
        Paquete = "redes-app"
        Que = "encuadrar en validar el medio de la unidad y no su caja entera (F18-23)"
    }
    @{
        Nombre = "validar-unidad-en-la-tapa"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'shown\.is_some_and\(\|c\| s\.frame_piece_in_the_clear\(&c, ring\.as_slice\(\), shot\.distance_m\)\);'
        Reemplazo = 'shown.is_some_and(|_| false);'
        Prueba = "a_node_s_finding_is_framed_by_its_piece_with_the_ring_in_view"
        Paquete = "redes-app"
        Que = "encuadrar en validar la cota del hallazgo de una unidad y no su pieza (F18-23)"
    }
    @{
        Nombre = "validar-objeto-en-la-tapa"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'if !s\.frame_piece_in_the_clear\(code, &\[\], shot\.distance_m\) \{'
        Reemplazo = 'if true {'
        Prueba = "a_capture_of_an_object_without_findings_still_frames_and_selects_it"
        Paquete = "redes-app"
        Que = "encuadrar en validar un objeto sin hallazgos por su cota y no por su pieza (F18-23)"
    }
    @{
        Nombre = "revision-fuente-vacia"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 's\.frame_for_review\(code\);'
        Reemplazo = ''
        Prueba = "the_source_scene_of_a_long_link_is_not_empty"
        Paquete = "redes-app"
        Que = "la escena fuente de un tramo largo sin encuadrarlo (RD-M5c)"
    }
    @{
        Nombre = "revision-tecla-f-sin-foco"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'if is_focus_key\(&ev\.key\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_focus_key_frames_the_selection_for_review"
        Paquete = "redes-app"
        Que = "que la tecla F no haga lo que el botón Foco (F18-22)"
    }
    @{
        Nombre = "revision-foco-solo-nodos"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = '\.or_else\(\|\| self\.project\.link_by_code\(&code\)\.map\(\|l\| l\.id\)\);'
        Reemplazo = ';'
        Prueba = "the_focus_key_frames_the_selection_for_review"
        Paquete = "redes-app"
        Que = "no marcar como enfocado un tramo (F18-22)"
    }
    @{
        Nombre = "buscar-sin-codigo"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = 'if hit\.code\.to_lowercase\(\)\.starts_with\(query\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_code_prefix_lists_the_codes_that_start_with_it_in_natural_order"
        Paquete = "redes-app"
        Que = "no buscar por el principio del código (F18-21)"
    }
    @{
        Nombre = "buscar-sin-familia"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = '\} else if hit\.family_label\.to_lowercase\(\)\.contains\(query\) \{'
        Reemplazo = '} else if false {'
        Prueba = "a_family_name_lists_its_objects_after_the_codes"
        Paquete = "redes-app"
        Que = "no buscar por el nombre de la familia (F18-21)"
    }
    @{
        Nombre = "buscar-sin-tope"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = '\.take\(MAX_RESULTS\)'
        Reemplazo = '.take(usize::MAX)'
        Prueba = "the_list_never_passes_its_cap"
        Paquete = "redes-app"
        Que = "listar todos los objetos de un proyecto grande (F18-21)"
    }
    @{
        Nombre = "buscar-elegir-sin-encuadrar"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = 'self\.enfocar\(\);'
        Reemplazo = ''
        Prueba = "choosing_a_result_selects_it_and_frames_it_for_review"
        Paquete = "redes-app"
        Que = "seleccionar el resultado sin llevarlo a su vista de revisión (F18-21)"
    }
    @{
        Nombre = "buscar-sin-atajo"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = "Key::Command\(c\) => c\.eq_ignore_ascii_case\(&'k'\),"
        Reemplazo = 'Key::Command(_) => false,'
        Prueba = "choosing_a_result_selects_it_and_frames_it_for_review"
        Paquete = "redes-app"
        Que = "que Ctrl K no abra la búsqueda (F18-21)"
    }
    @{
        Nombre = "revision-etiqueta-sin-tramo"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'etiquetas\.extend\(selected_link_label\(p, &pr, &to_local, layers, selected\)\);'
        Reemplazo = ''
        Prueba = "the_label_of_the_reviewed_object_is_always_drawn"
        Paquete = "redes-app"
        Que = "que el pase 3D no dé la etiqueta del tramo seleccionado (F18-22b)"
    }
    @{
        Nombre = "revision-pieza-hasta-la-tapa"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'if lo\[2\] <= hi\[2\] && n\.z_invert\.is_finite\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_buried_valve_fills_its_review_view"
        Paquete = "redes-app"
        Que = "encuadrar una válvula enterrada con la columna hasta la tapa (F18-22b)"
    }
    @{
        Nombre = "revision-tubos-de-4-m"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'let reach = radius \+ pipe_reach\(radius\);'
        Reemplazo = 'let reach = radius + PIPE_REACH_BEYOND_PIECE_M;'
        Todas = $true
        Prueba = "a_buried_valve_fills_its_review_view"
        Paquete = "redes-app"
        Que = "mostrar 4 m de tubo a cada lado de una válvula pequeña (F18-22b)"
    }
    @{
        Nombre = "revision-zanja-desde-30"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'elevations_deg: vec!\[window_elevation\(&buried, NODE_AZIMUTH_DEG\)\],'
        Reemplazo = 'elevations_deg: vec![NODE_ELEVATION_DEG],'
        Prueba = "the_buried_pipes_of_a_node_show_through_the_works_window"
        Paquete = "redes-app"
        Que = "mirar un nodo siempre desde 30°, donde el borde de la zanja tapa lo enterrado (F18-22b)"
    }
    @{
        Nombre = "corte-tramo-entero"
        Archivo = "crates/redes-app/src/section_view.rs"
        Patron = '\.is_some_and\(\|shot\| crate::review_view::frame\(&mut self\.cam, &shot, clear\)\);'
        Reemplazo = '.is_some_and(|_| false);'
        Prueba = "the_section_along_a_link_frames_its_end_up_close"
        Paquete = "redes-app"
        Que = "encuadrar el tramo entero en el corte, donde el tubo es una línea (F18-04b)"
    }
    @{
        Nombre = "filtro-sin-encuadre"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = '            self\.frame_filtered\(\);'
        Reemplazo = ''
        Prueba = "a_filter_frames_what_it_leaves_in_view"
        Paquete = "redes-app"
        Que = "filtrar sin encuadrar lo que queda a la vista (F18-21b)"
    }
    @{
        Nombre = "filtro-lejos-sin-nombre"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if r_px < SYMBOL_BELOW_PX && top_px\.is_some\(\) && !filtered \{'
        Reemplazo = 'if r_px < SYMBOL_BELOW_PX && top_px.is_some() {'
        Prueba = "what_a_filter_leaves_is_named_from_afar"
        Paquete = "redes-app"
        Que = "callar de lejos el nombre de lo que el filtro deja a la vista (F18-21b)"
    }
    @{
        Nombre = "filtro-encuadrar-todo"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'run: Run::Plain\(\|s\| s\.frame_shown\(\)\),'
        Reemplazo = 'run: Run::Plain(|s| s.fit()),'
        Prueba = "a_filter_frames_what_it_leaves_in_view"
        Paquete = "redes-app"
        Que = "que «Encuadrar» con filtro encuadre la red entera (F18-21b)"
    }
    @{
        Nombre = "buscar-foco-al-selector"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = '        tx\.blur\(\);'
        Reemplazo = ''
        Prueba = "after_choosing_a_result_the_keys_go_back_to_the_view"
        Paquete = "redes-app"
        Que = "dejar el teclado en el selector de familias tras elegir con Enter (F18-21c)"
    }
    @{
        Nombre = "filtro-pintor-sin-nodos"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if !layers\.filter\.admits_node\(n\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_review_filter_hides_what_it_leaves_out"
        Paquete = "redes-core"
        Que = "dibujar en el pintor los nodos que el filtro deja fuera (F18-01)"
    }
    @{
        Nombre = "filtro-lineas-lejanas"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\|\| !layers\.filter\.admits_link\(l\)'
        Reemplazo = ''
        Todas = $true
        Prueba = "the_review_filter_hides_what_it_leaves_out"
        Paquete = "redes-core"
        Que = "dibujar como línea lejana los tramos que el filtro deja fuera (F18-01)"
    }
    @{
        Nombre = "filtro-gpu-sin-piezas"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'if !family_visible\(&n\.family, layers\) \|\| !layers\.filter\.admits_node\(n\) \{'
        Reemplazo = 'if !family_visible(&n.family, layers) {'
        Prueba = "the_observed_filter_leaves_only_those_in_view"
        Paquete = "redes-app"
        Que = "subir a la GPU las piezas que el filtro deja fuera (F18-01)"
    }
    @{
        Nombre = "filtro-sin-leyenda"
        Archivo = "crates/redes-app/src/search.rs"
        Patron = 'if !filter\.is_active\(\) \{\n        return None;'
        Reemplazo = "if true {`n        return None;"
        Prueba = "the_observed_filter_leaves_only_those_in_view"
        Paquete = "redes-app"
        Que = "filtrar sin que la leyenda lo diga (F18-01)"
    }
    @{
        Nombre = "inspector-cota-sin-ceros"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'if is_elevation\(a\) \{'
        Reemplazo = 'if false {'
        Prueba = "an_elevation_is_written_to_the_millimetre_like_the_geometry_and_other_numbers_as_declared"
        Paquete = "redes-core"
        Que = "escribir una cota en «Atributos» sin los ceros que lleva en «Geometría» (F18-03d, D65)"
    }
    @{
        Nombre = "inspector-todo-metro-es-cota"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'a\.unit == Unit::M && a\.key\.starts_with\("cota"\)'
        Reemplazo = 'a.unit == Unit::M'
        Prueba = "an_elevation_is_written_to_the_millimetre_like_the_geometry_and_other_numbers_as_declared"
        Paquete = "redes-core"
        Que = "escribir al milímetro cualquier medida en metros, no solo las cotas (F18-03d, D65)"
    }
    @{
        Nombre = "registro-etiqueta-sin-tilde"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"etiqueta": "Número entradas"'
        Reemplazo = '"etiqueta": "Numero entradas"'
        Todas = $true
        Prueba = "no_label_of_the_registry_writes_a_known_word_without_its_accent"
        Paquete = "redes-core"
        Que = "volver a rotular el registro sin tilde (F18-03e)"
    }
    @{
        Nombre = "demo-pared-del-pozo-como-dato"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = 'n\.attrs\.insert\("espesor_pared"\.into\(\), Value::Num\(0\.15\)\);'
        Reemplazo = 'n.datos.insert("espesor_pared".into(), crate::model::Dato { valor: 0.15, unidad: "m".into(), fuente: DEMO_SOURCE.into() });'
        Prueba = "a_demo_manhole_declares_its_wall_as_an_attribute_and_draws_no_presentation_wall"
        Paquete = "redes-core"
        Que = "guardar la pared del pozo demo como dato y no como atributo de su familia (F18-03f)"
    }
    @{
        Nombre = "demo-pared-del-tubo-como-dato"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = 'datos: BTreeMap::new\(\),(\s+)estado: EstadoObjeto::Pendiente,(\s+)observaciones: Vec::new\(\),(\s+)cota_solera_inicio'
        Reemplazo = 'datos: BTreeMap::from([("espesor_pared".to_string(), crate::model::Dato { valor: demo_pipe_wall_m(pipe.material, pipe.dn), unidad: "m".into(), fuente: DEMO_SOURCE.into() })]),$1estado: EstadoObjeto::Pendiente,$2observaciones: Vec::new(),$3cota_solera_inicio'
        Prueba = "no_value_of_the_chain_demo_is_a_datum_that_its_family_lists_as_attribute"
        Paquete = "redes-core"
        Que = "guardar la pared de los tubos demo también como dato que su familia lista como atributo (F18-03g)"
    }
    @{
        Nombre = "demo-pared-de-planta-como-dato"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = 'n\.attrs\s+\.insert\("espesor_pared"\.into\(\), Value::Num\(wall_thickness_m\)\);'
        Reemplazo = 'n.datos.insert("espesor_pared".into(), crate::model::Dato { valor: wall_thickness_m, unidad: "m".into(), fuente: DEMO_SOURCE.into() });'
        Prueba = "no_value_of_the_chain_demo_is_a_datum_that_its_family_lists_as_attribute"
        Paquete = "redes-core"
        Que = "guardar la pared de las unidades de planta demo como dato y no como atributo (F18-03g)"
    }
    @{
        Nombre = "demo-bafles-sin-tipo-entero"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '\("numero_bafles", Value::Int\(4\)\)'
        Reemplazo = '("numero_bafles", Value::Num(4.0))'
        Prueba = "no_value_of_the_chain_demo_is_a_datum_that_its_family_lists_as_attribute"
        Paquete = "redes-core"
        Que = "declarar los bafles en otro tipo que el entero del registro (F18-03g)"
    }
    @{
        Nombre = "atributo-entero-abre-decimal"
        Archivo = "crates/redes-core/src/family_schema.rs"
        Patron = '(?s)(    Int\(i64\),\r?\n)(    Num\(f64\),\r?\n)'
        Reemplazo = '$2$1'
        Prueba = "an_attribute_value_opens_as_it_was_saved"
        Que = "probar Num antes que Int: un atributo entero abre como decimal y se guarda como 160.0 (D145)"
    }
    @{
        Nombre = "clave-con-atributo-entero"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'Value::Int\(v\) => Some\(Json::from\(\*v as f64\)\),'
        Reemplazo = 'Value::Int(v) => Some(Json::from(*v)),'
        Prueba = "a_whole_attribute_keys_like_the_same_number_written_as_a_decimal"
        Que = "un atributo entero entra a la clave como 600 y no como 600.0: cambia la clave de los pilotos (D145)"
    }
    @{
        Nombre = "dxf-devuelve-entero-como-decimal"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'return Value::Int\(i\);'
        Reemplazo = 'return Value::Num(i as f64);'
        Prueba = "an_integer_attribute_survives_the_dxf_round_trip_as_an_integer"
        Destino = "ingesta"
        Que = "el DXF de ida y vuelta lee etapa=3 como 3.0 y la etapa sale de la escena IFC (D145)"
    }
    @{
        Nombre = "ifc-etapa-decimal-entera-ignorada"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'Some\(i\) => i\.to_string\(\),'
        Reemplazo = 'Some(_) => return StageRead::NoStage,'
        Prueba = "a_whole_decimal_stage_counts_like_an_integer"
        Que = "una etapa guardada como 3.0 no cuenta en el IFC y aparece tras el DXF de ida y vuelta (D145)"
    }
    @{
        Nombre = "inspector-dato-con-dos-decimales"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'value: Some\(datum_with_unit\(key, d\)\),'
        Reemplazo = 'value: Some(format!("{:.2} {}", d.valor, d.unidad)),'
        Prueba = "imported_data_are_written_like_attributes_and_elevations_to_the_millimetre"
        Paquete = "redes-core"
        Que = "volver a escribir cada dato importado con dos decimales fijos (F18-03h)"
    }
    @{
        Nombre = "inspector-dato-cota-sin-milimetro"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'if d\.unidad == Unit::M\.symbol\(\) && key\.starts_with\("cota"\) \{'
        Reemplazo = 'if false {'
        Prueba = "imported_data_are_written_like_attributes_and_elevations_to_the_millimetre"
        Paquete = "redes-core"
        Que = "escribir una cota importada sin sus milímetros (F18-03h, D65)"
    }
    @{
        Nombre = "inspector-dato-sin-unidad"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'unit => format!\("\{\} \{unit\}", number\(d\.valor\)\),'
        Reemplazo = 'unit => number(d.valor),'
        Prueba = "imported_data_are_written_like_attributes_and_elevations_to_the_millimetre"
        Paquete = "redes-core"
        Que = "escribir un dato importado sin su unidad (F18-03h)"
    }
    @{
        Nombre = "inspector-numero-a-tres-decimales"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'let text = format!\("\{x:\.6\}"\);'
        Reemplazo = 'let text = format!("{x:.3}");'
        Prueba = "imported_data_are_written_like_attributes_and_elevations_to_the_millimetre"
        Paquete = "redes-core"
        Que = "recortar a tres decimales un número declarado con más (F18-03h, D72)"
    }
    @{
        Nombre = "demo-solera-final-del-inicio"
        Archivo = "crates/redes-core/src/demo_cadena.rs"
        Patron = '=> \(Some\(a\.z\), Some\(b\.z\)\),'
        Reemplazo = '=> (Some(a.z), Some(a.z)),'
        Prueba = "a_demo_sewer_declares_the_inverts_of_its_ends_and_a_water_main_none"
        Paquete = "redes-core"
        Que = "declarar en el colector demo la solera de un extremo en el otro (F18-03c)"
    }
    @{
        Nombre = "inspector-referencia-sin-fuente"
        Archivo = "crates/redes-core/src/object_sheet.rs"
        Patron = 'source: l\.height_reference\.as_ref\(\)\.map\(\|r\| r\.source\.clone\(\)\),'
        Reemplazo = 'source: None,'
        Prueba = "the_inspector_lists_every_attribute_of_a_manhole_and_a_pipe_like_the_cli"
        Paquete = "redes-app"
        Que = "callar la fuente de la referencia de Z del tramo (F18-03c)"
    }
    @{
        Nombre = "peso-sin-fuente-de-densidad"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'if d\.fuente\.trim\(\)\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "no_declared_density_means_no_weight"
        Que = "pesar con una densidad sin fuente (F15-11b, D26)"
    }
    @{
        Nombre = "peso-kg-como-t"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = '"kg/m3" \| "kg/m³" => 0\.001,'
        Reemplazo = '"kg/m3" | "kg/m³" => 1.0,'
        Prueba = "no_declared_density_means_no_weight"
        Que = "leer una densidad en kg/m3 como t/m3 (F15-11b)"
    }
    @{
        Nombre = "inspector-peso-sin-fuente"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'w\.tonnes, w\.density_t_m3, w\.density_source'
        Reemplazo = 'w.tonnes, w.density_t_m3, ""'
        Prueba = "the_inspector_weighs_only_with_a_declared_density"
        Paquete = "redes-core"
        Que = "dar el peso en el inspector sin la fuente de la densidad (F15-11b)"
    }
    @{
        Nombre = "despiece-sin-origenes"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'origins\.and_then\(Json::as_object\),'
        Reemplazo = 'None,'
        Destino = "pozo_horneado"
        Prueba = "the_pilot_bill_names_the_recipes_references_and_says_fuente_receta_for_the_rest"
        Que = "rotular el despiece sin leer los origenes de la pieza: todo seria fuente: receta (RD-M7, D40)"
    }
    @{
        Nombre = "despiece-calla-fuente-receta"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = '    if unsourced \{'
        Reemplazo = '    if false {'
        Prueba = "a_row_cites_the_standards_of_its_shapes_and_says_fuente_receta_for_the_rest"
        Que = "callar fuente: receta cuando una forma no tiene fuente (RD-M7, D31)"
    }
    @{
        Nombre = "despiece-forma-no-listada-citada"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'None => unsourced = true,'
        Reemplazo = 'None => {}'
        Prueba = "a_row_cites_the_standards_of_its_shapes_and_says_fuente_receta_for_the_rest"
        Que = "dar por citada una forma cuyo origen la pieza no trae (RD-M7)"
    }
    @{
        Nombre = "despiece-cita-con-lo-que-dice"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = '\.map\(\|c\| c\.split_once\(": "\)\.map_or\(c, \|\(document, _\)\| document\)\)'
        Reemplazo = '.map(|c| c)'
        Prueba = "a_row_cites_the_standards_of_its_shapes_and_says_fuente_receta_for_the_rest"
        Que = "copiar en la fila lo que dice cada documento en vez de solo documento y seccion (RD-M7)"
    }
    @{
        Nombre = "despiece-forma-sin-comprobar"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if !params\.get\(param\)\.is_some_and\(has_listed_origin\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_shape_list_names_only_sourced_shapes_of_a_recipe_component"
        Que = "aceptar en forma un parametro que no es forma con fuente o sin_fuente (RD-M7)"
    }
    @{
        Nombre = "despiece-forma-de-dibujo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'ParamSource::Shape \{ drawing, \.\. \} => !drawing,'
        Reemplazo = 'ParamSource::Shape { .. } => true,'
        Prueba = "a_shape_list_names_only_sourced_shapes_of_a_recipe_component"
        Que = "aceptar en forma una resolucion de dibujo, que no tiene origen (RD-M7)"
    }
    @{
        Nombre = "errores-permiso-como-fallo"
        Archivo = "crates/redes-core/src/error.rs"
        Patron = 'std::io::ErrorKind::PermissionDenied => ErrorCode::IoPermission,'
        Reemplazo = 'std::io::ErrorKind::PermissionDenied => ErrorCode::IoFailed,'
        Prueba = "a_missing_project_and_a_denied_one_get_different_codes"
        Paquete = "redes-cli"
        Destino = "errores"
        Que = "dar E_IO_FALLO a un permiso denegado en vez de E_IO_PERMISSION (F15-06)"
    }
    @{
        Nombre = "errores-inexistente-como-fallo"
        Archivo = "crates/redes-core/src/error.rs"
        Patron = 'std::io::ErrorKind::NotFound => ErrorCode::IoNotFound,'
        Reemplazo = 'std::io::ErrorKind::NotFound => ErrorCode::IoFailed,'
        Prueba = "io_kinds_get_their_own_code"
        Que = "dar E_IO_FALLO a un archivo que no existe en vez de E_IO_NOT_FOUND (F15-06)"
    }
    @{
        Nombre = "errores-topo-salida-io"
        Archivo = "crates/redes-core/src/error.rs"
        Patron = 'TopoPoint => "E_TOPO_PUNTO", STATE,'
        Reemplazo = 'TopoPoint => "E_TOPO_PUNTO", IO,'
        Prueba = "each_error_exits_with_the_code_the_catalogue_publishes"
        Paquete = "redes-cli"
        Destino = "errores"
        Que = "volver a sacar E_TOPO_PUNTO con 7 en vez de 3 (RD-T4c, F15-06)"
    }
    @{
        Nombre = "errores-salida-sin-tabla"
        Archivo = "crates/redes-core/src/envelope.rs"
        Patron = 'ErrorCode::from_code\(&d\.code\)\.map_or\(exit::ERROR, ErrorCode::exit_code\)'
        Reemplazo = 'exit::ERROR'
        Prueba = "each_error_exits_with_the_code_the_catalogue_publishes"
        Paquete = "redes-cli"
        Destino = "errores"
        Que = "sacar el codigo de salida del sobre sin leer la tabla de ErrorCode (F15-06)"
    }
    @{
        Nombre = "errores-catalogo-sin-tabla"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\.map\(\|c\| \(c\.as_str\(\), c\.description\(\), c\.exit_code\(\)\)\)'
        Reemplazo = '.map(|c| (c.as_str(), c.description(), 7))'
        Prueba = "the_catalogue_is_the_table_the_envelope_reads"
        Paquete = "redes-cli"
        Que = "publicar en redes esquema un codigo de salida que no es el del sobre (RD-T4c, F15-06)"
    }
    @{
        Nombre = "errores-pista-por-texto"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '        ErrorCode::ProjectSchema => \{'
        Reemplazo = '        ErrorCode::IoFailed => {'
        Prueba = "the_hint_follows_the_typed_code_not_the_message"
        Paquete = "redes-cli"
        Que = "no dar la pista de regenerar a un .redes de otra version (F15-06)"
    }
    @{
        Nombre = "journal-usuario-sin-pedirlo"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'if !asked \{'
        Reemplazo = 'if false {'
        Prueba = "the_journal_names_the_login_only_when_the_caller_opts_in"
        Que = "anotar el usuario del sistema en el journal sin REDES_JOURNAL_USUARIO=1 (D2, F15-08)"
    }
    @{
        Nombre = "journal-usuario-sin-inyectar"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Ok\(mut p\) => \{\s*p\.set_journal_user\(journal_identity\(\|k\| std::env::var\(k\)\.ok\(\)\)\);'
        Reemplazo = 'Ok(mut p) => {'
        Prueba = "the_cli_hands_the_opted_in_login_to_the_journal_and_the_remarks"
        Paquete = "redes-cli"
        Destino = "acta"
        Que = "la CLI no pasa al nucleo el usuario pedido con REDES_JOURNAL_USUARIO=1 (F15-08)"
    }
    @{
        Nombre = "observacion-cierre-sin-autor"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'cerrar\(o, cierre, revision, author, now\);'
        Reemplazo = 'cerrar(o, cierre, revision, None, now);'
        Prueba = "the_injected_user_signs_the_journal_and_the_remarks"
        Que = "cerrar una observacion sin el autor que el llamador inyecto (F15-08)"
    }
    @{
        Nombre = "las-bytes-sin-firma"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'source\.read_exact\(&mut head\)\.ok\(\);'
        Reemplazo = 'source.read_exact(&mut head).ok(); head = *b"LASF";'
        Prueba = "bytes_without_the_las_signature_are_refused_without_a_file"
        Que = "leer una nube desde bytes sin comprobar la firma LASF (F15-08)"
    },
    @{
        Nombre = "guardado-limpia-edicion-posterior"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if edit == self\.edits \{'
        Reemplazo = 'if true {'
        Prueba = "an_edit_during_a_save_keeps_the_project_dirty"
        Paquete = "redes-app"
        Que = "dar por guardado un cambio hecho durante el guardado (F15-09)"
    },
    @{
        Nombre = "guardado-sin-contar-ediciones"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'self\.edits \+= 1;'
        Reemplazo = ''
        Prueba = "an_edit_during_a_save_keeps_the_project_dirty"
        Paquete = "redes-app"
        Que = "no contar las ediciones y no distinguir la instantanea guardada (F15-09)"
    },
    @{
        Nombre = "guardado-solapado"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'if self\.running\.is_some\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "requests_during_a_save_coalesce_into_the_newest"
        Paquete = "redes-app"
        Que = "lanzar un guardado encima de otro en vez de encolarlo (F15-09)"
    },
    @{
        Nombre = "guardado-pierde-la-cola"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'self\.start\(next\);'
        Reemplazo = 'drop(next);'
        Prueba = "waiting_finishes_the_running_save_and_the_queued_one"
        Paquete = "redes-app"
        Que = "olvidar el guardado pedido mientras otro escribia (F15-09)"
    },
    @{
        Nombre = "guardado-bloquea-la-ui"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'if !self\.running\.as_ref\(\)\?\.thread\.is_finished\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_request_returns_while_the_writer_is_still_writing"
        Paquete = "redes-app"
        Que = "esperar en el hilo de UI al guardado que aun escribe (F15-09)"
    },
    @{
        Nombre = "guardado-cierre-sin-esperar"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'for finished in self\.saver\.wait\(\) \{'
        Reemplazo = 'for finished in Vec::<saving::Finished>::new() {'
        Prueba = "a_failed_save_keeps_the_project_dirty"
        Paquete = "redes-app"
        Que = "cerrar la ventana sin esperar al guardado en curso (F15-09)"
    },
    @{
        Nombre = "guardado-drop-sin-esperar"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = '            self\.wait\(\);'
        Reemplazo = '            let _ = 0;'
        Prueba = "dropping_the_saver_finishes_the_save"
        Paquete = "redes-app"
        Que = "terminar la app sin acabar el archivo que se guardaba (F15-09)"
    },
    @{
        Nombre = "comando-invalido-muta"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'if texto\.is_empty\(\) \{\s*return Err\(ErrorRevision::TextoVacio\);\s*\}'
        Reemplazo = ''
        Prueba = "an_invalid_command_changes_neither_the_revision_nor_the_journal"
        Que = "aplicar un comando invalido (observacion vacia) y escribir el journal (F15-14a)"
    },
    @{
        Nombre = "journal-observar-sin-ubicacion"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'self\.commit\(Comando::Observar \{\s*codigo,\s*texto: texto\.to_string\(\),\s*ubicacion,'
        Reemplazo = 'self.commit(Comando::Observar { codigo, texto: texto.to_string(), ubicacion: None,'
        Prueba = "the_saved_journal_reads_back_as_commands"
        Que = "guardar en el journal una observacion sin su ubicacion (F15-14a)"
    },
    @{
        Nombre = "journal-cierre-sin-texto"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'texto: closing_text\(cierre\),'
        Reemplazo = 'texto: None,'
        Prueba = "the_journal_keeps_the_canonical_code_and_the_kept_texts"
        Que = "guardar en el journal un cierre sin su texto (F15-14a)"
    },
    @{
        Nombre = "aprobar-proyecto-con-pendientes"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'if pending > 0 \{'
        Reemplazo = 'if false {'
        Prueba = "the_project_is_approved_only_with_nothing_pending_or_observed"
        Que = "aprobar el proyecto con objetos sin revisar (F15-14a)"
    },
    @{
        Nombre = "aprobar-proyecto-con-observados"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'if observed > 0 \{'
        Reemplazo = 'if false {'
        Prueba = "the_project_is_approved_only_with_nothing_pending_or_observed"
        Que = "aprobar el proyecto con objetos observados (F15-14a)"
    },
    @{
        Nombre = "aprobar-proyecto-sin-estado"
        Archivo = "crates/redes-core/src/revision.rs"
        Patron = 'self\.estado = EstadoProyecto::Aprobado;'
        Reemplazo = 'let _ = EstadoProyecto::Aprobado;'
        Prueba = "approving_the_project_goes_through_the_channel"
        Que = "anotar la aprobacion del proyecto sin aprobarlo (F15-14a)"
    },
    @{
        Nombre = "efecto-sin-revision"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'efecto\.revision = p\.revision;'
        Reemplazo = 'efecto.revision = 0;'
        Prueba = "a_valid_command_writes_one_entry_with_the_full_command"
        Que = "devolver un efecto sin la revision que dejo el comando (F15-14a)"
    },
    @{
        Nombre = "sesion-error-no-restaura"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'self\.proyecto = before;'
        Reemplazo = 'drop(before);'
        Prueba = "a_refused_command_leaves_the_session_project_and_history_as_they_were"
        Que = "dejar a las vistas otra copia del proyecto tras un comando rechazado (F15-14a)"
    },
    @{
        Nombre = "sesion-sin-deshacer"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'historial\.record\(&before, &self\.proyecto\);'
        Reemplazo = 'drop(before);'
        Prueba = "a_session_with_history_undoes_and_redoes_what_it_applied"
        Que = "aplicar un comando sin anotar el paso para deshacerlo (F15-14a)"
    },
    @{
        Nombre = "reimportar-bajas-sin-bloqueo"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'prepared\.informe\.bloqueo\(choices\.accept_removals\)'
        Reemplazo = 'prepared.informe.bloqueo(true)'
        Destino = "reimportar"
        Prueba = "las_bajas_con_revision_no_se_pierden_en_silencio"
        Que = "reimportar bajas con revision sin aceptar_bajas (F15-14a, F15-14d)"
    },
    @{
        Nombre = "huella-sin-tamano"
        Archivo = "crates/redes-core/src/base/command.rs"
        Patron = 'size: bytes\.len\(\) as u64,'
        Reemplazo = 'size: 0,'
        Prueba = "the_fingerprint_is_the_size_and_the_blake3_of_the_bytes"
        Que = "guardar la huella de un archivo importado sin su tamano (F15-14a, D46 P4)"
    },
    @{
        Nombre = "importacion-sin-huella"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'archivo\.fingerprint = huellas\.of\(Path::new\(&archivo\.path\)\);'
        Reemplazo = 'archivo.fingerprint = None;'
        Prueba = "every_import_reads_from_memory_and_journals_the_fingerprint_of_its_bytes"
        Que = "anotar una importacion sin la huella del archivo que leyo (F15-14d, D46 P4)"
    },
    @{
        Nombre = "huella-de-otra-lectura"
        Archivo = "crates/redes-core/src/sources.rs"
        Patron = 'Fingerprint::of_reader\(&mut reader\)\.map_err'
        Reemplazo = 'Fingerprint::of_reader(&mut std::io::empty()).map_err'
        Prueba = "every_import_reads_from_memory_and_journals_the_fingerprint_of_its_bytes"
        Que = "anotar la huella de algo que no es el archivo importado (F15-14d, D46 P4)"
    },
    @{
        Nombre = "importacion-sin-contadores"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'importacion: Some\(counts\(&informe\)\),'
        Reemplazo = 'importacion: None,'
        Prueba = "the_effect_counts_what_came_in"
        Que = "devolver el efecto de una importacion sin lo que entro (F15-14d)"
    },
    @{
        Nombre = "catalogo-zona-y-tramos"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'match \(zona, tramos\.is_empty\(\)\) \{'
        Reemplazo = 'match (zona, zona.is_some() || tramos.is_empty()) {'
        Prueba = "a_catalogue_goes_to_a_zone_or_to_some_links_never_both"
        Que = "asignar un catalogo a una zona y callar los tramos pedidos a la vez (F15-14d)"
    },
    @{
        Nombre = "reimportar-tolerancia-negativa"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = 'if !\(v\.is_finite\(\) && v >= 0\.0\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_reimport_with_a_negative_or_missing_tolerance_is_refused"
        Que = "reimportar con una tolerancia negativa o sin numero (F15-14d)"
    },
    @{
        Nombre = "reloj-fijo-sin-hora"
        Archivo = "crates/redes-core/src/base/clock.rs"
        Patron = 'Clock::Fixed\(secs\) => Some\(secs\),'
        Reemplazo = 'Clock::Fixed(_) => None,'
        Prueba = "a_fixed_clock_gives_its_date_and_time_in_utc"
        Que = "un reloj fijo que no da la hora (F15-08b, D61)"
    },
    @{
        Nombre = "reloj-bisiesto-por-cuatro"
        Archivo = "crates/redes-core/src/base/clock.rs"
        Patron = '\(year % 4 == 0 && year % 100 != 0\) \|\| year % 400 == 0'
        Reemplazo = 'year % 4 == 0'
        Prueba = "leap_days_and_year_ends_fall_where_the_calendar_puts_them"
        Que = "tomar 2100 por bisiesto en la fecha del reloj (F15-08b)"
    },
    @{
        Nombre = "journal-sin-reloj-de-quien-llama"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'cuando: self\.clock\.utc_timestamp\(\),'
        Reemplazo = 'cuando: None,'
        Prueba = "el_journal_registra_usuario_y_fecha"
        Que = "el journal sin la hora del reloj que dio quien llama (F15-08b, D61)"
    },
    @{
        Nombre = "importacion-sin-fecha"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'self\.clock\.utc_date\(\)\.unwrap_or_default\(\)'
        Reemplazo = 'String::new()'
        Prueba = "el_journal_registra_usuario_y_fecha"
        Que = "las importaciones sin la fecha del reloj de quien llama (F15-08b)"
    },
    @{
        Nombre = "almacen-memoria-escribe-a-medias"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'write\(&mut bytes\)\?;'
        Reemplazo = 'let _ = write(&mut bytes);'
        Prueba = "a_failed_write_leaves_the_old_content"
        Que = "un guardado en memoria que falla deja el archivo a medias (F15-08b)"
    },
    @{
        Nombre = "terreno-viejo-no-se-borra-en-el-almacen"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'let _ = storage\.remove\(&entry\);'
        Reemplazo = 'let _ = &entry;'
        Prueba = "a_project_saves_and_opens_without_the_disk"
        Que = "guardar sin quitar del almacen el archivo del terreno anterior (F15-08b)"
    },
    @{
        Nombre = "dxf-texto-sin-fin"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 's\.push_str\("0\\nENDSEC\\n0\\nEOF\\n"\);\r?\n    \(s, written\)'
        Reemplazo = '(s, written)'
        Prueba = "the_exports_are_text_without_the_disk"
        Que = "el DXF en texto sin cerrar la seccion ni el archivo (F15-08b)"
    },
    @{
        Nombre = "salida-red-nodos-ignorada"
        Archivo = "crates/redes-core/src/export/scope.rs"
        Patron = 'self\.keeps_state\(node\.deleted, node\.estado\) && self\.node_in_network\(p, node\)'
        Reemplazo = 'self.keeps_state(node.deleted, node.estado)'
        Prueba = "a_network_export_keeps_its_objects_and_the_common_nodes_on_its_pipes"
        Que = "la salida por red deja pasar los nodos de la otra red (F18-08, D67)"
    },
    @{
        Nombre = "salida-red-tramos-ignorada"
        Archivo = "crates/redes-core/src/export/scope.rs"
        Patron = 'self\.network\.is_none_or\(\|n\| link_network\(link\) == Some\(n\)\)'
        Reemplazo = 'self.network.is_none_or(|_| true)'
        Prueba = "a_network_export_keeps_its_objects_and_the_common_nodes_on_its_pipes"
        Que = "la salida por red deja pasar los tramos de la otra red (F18-08, D67)"
    },
    @{
        Nombre = "salida-red-comun-fuera"
        Archivo = "crates/redes-core/src/export/scope.rs"
        Patron = '\.any\(\|l\| link_network\(l\) == Some\(wanted\)\)'
        Reemplazo = '.any(|_| false)'
        Prueba = "a_network_export_keeps_its_objects_and_the_common_nodes_on_its_pipes"
        Que = "un accesorio comun no sale con la red de sus tramos (F18-08, D67)"
    },
    @{
        Nombre = "salida-red-desconocida-aceptada"
        Archivo = "crates/redes-cli/src/exportar.rs"
        Patron = 'let network = match &self\.red \{'
        Reemplazo = 'let network = match &None::<String> {'
        Paquete = "redes-cli"
        Destino = "salidas"
        Prueba = "one_network_per_dxf_and_per_geojson"
        Que = "exportar con --red ignorada o desconocida sin negarse (F18-08)"
    },
    @{
        Nombre = "salida-geojson-aprobados"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = '\.filter\(\|x\| req\.scope\.keeps_node\(p, x\)\)'
        Reemplazo = '.filter(|x| !x.deleted)'
        Prueba = "the_geojson_carries_only_the_approved_when_asked"
        Que = "el GeoJSON con --solo-aprobados entrega los nodos pendientes (F18-08)"
    },
    @{
        Nombre = "salida-terreno-dxf-plano"
        Archivo = "crates/redes-core/src/export/terrain_mesh.rs"
        Patron = 'v\[0\], v\[1\], v\[2\]\r?\n\s*\)'
        Reemplazo = 'v[0], v[1], 0.0)'
        Prueba = "the_terrain_goes_out_as_its_triangles"
        Que = "el TIN del DXF sin la cota de sus vertices (F18-08, D67)"
    },
    @{
        Nombre = "salida-terreno-geojson-abierto"
        Archivo = "crates/redes-core/src/export/terrain_mesh.rs"
        Patron = 'face\.iter\(\)\.chain\(\[&face\[0\]\]\)'
        Reemplazo = 'face.iter().chain([&face[1]])'
        Prueba = "the_terrain_goes_out_as_its_triangles"
        Que = "los triangulos del GeoJSON sin cerrar su anillo (F18-08, D67)"
    },
    @{
        Nombre = "salida-terreno-sin-terreno-aceptada"
        Archivo = "crates/redes-cli/src/exportar.rs"
        Patron = 'if terreno && p\.terrain\.is_none\(\) \{'
        Reemplazo = 'if false {'
        Paquete = "redes-cli"
        Destino = "salidas"
        Prueba = "the_terrain_goes_out_as_its_triangles"
        Que = "exportar --terreno sin terreno en el proyecto sin negarse (F18-08)"
    },
    @{
        Nombre = "planta-longitud-medida"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'if let Some\(\(v, unit\)\) = link\.declared_length\(\)\.filter'
        Reemplazo = 'if let Some((v, unit)) = Some((link.length_2d(), "m")).filter'
        Prueba = "a_link_label_writes_only_what_was_declared"
        Que = "la planta rotula la longitud medida del trazado en lugar de la declarada (F19-04, D68)"
    },
    @{
        Nombre = "planta-capa-sin-estado"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'layer_name\(&link\.family\),\r?\n\s*state_key\(link\.estado\)'
        Reemplazo = 'layer_name(&link.family), "TODOS"'
        Prueba = "layers_go_by_network_family_dn_and_state"
        Que = "las capas de los tramos de la planta sin su estado de revision (F19-04, D68)"
    },
    @{
        Nombre = "planta-capa-sin-dn"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'map_or\(String::new\(\), \|dn\| format!\("_DN\{dn\}"\)\)'
        Reemplazo = 'map_or(String::new(), |_| String::new())'
        Prueba = "layers_go_by_network_family_dn_and_state"
        Que = "las capas de los tramos de la planta sin su DN (F19-04, D68)"
    },
    @{
        Nombre = "planta-valvula-como-nodo"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'Some\(Family::Valve \| Family::Cock\) => PlanSymbol::Valve,'
        Reemplazo = 'Some(Family::Cock) => PlanSymbol::Valve,'
        Prueba = "symbols_are_blocks_inserted_by_family"
        Que = "la valvula de la planta sale con el simbolo de un nodo cualquiera (F19-04, D68)"
    },
    @{
        Nombre = "planta-unidad-sin-ancho"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = '\.zip\(declared_m\(node, "ancho"\)\)'
        Reemplazo = '.map(|l| (l, l))'
        Prueba = "a_plant_unit_takes_its_declared_footprint_and_turn"
        Que = "la unidad de planta sale cuadrada sin su ancho declarado (F19-04, D68)"
    },
    @{
        Nombre = "planta-rotulo-apretado"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'let Some\(&\(least, best\)\) = scored\.iter\(\)\.min\(\) else'
        Reemplazo = 'let Some(&(least, best)) = scored.iter().max() else'
        Prueba = "a_free_place_is_taken_before_a_crowded_one"
        Que = "el rotulo de la planta toma el sitio mas ocupado (F19-04, D68)"
    },
    @{
        Nombre = "planta-sin-bordes"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'let survey_edges = p\.terrain\.as_ref\(\)\.map_or\(0, \|t\| sheet\.survey_edges\(t\)\);'
        Reemplazo = 'let survey_edges = 0;'
        Prueba = "the_survey_edges_are_drawn_when_the_terrain_has_them"
        Que = "la planta sin los bordes declarados del levantamiento (F19-04)"
    },
    @{
        Nombre = "planta-alcance-ignorado"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = '\.filter\(\|n\| scope\.keeps_node\(p, n\)\)'
        Reemplazo = '.filter(|n| !n.deleted)'
        Prueba = "the_scope_leaves_out_what_it_does_not_keep"
        Que = "la planta con --solo-aprobados entrega los nodos pendientes (F19-04)"
    },
    @{
        Nombre = "perfiles-longitud-medida"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = 'along\("Longitud", &\|t\| declared\(t, &declared_length_text\)\)'
        Reemplazo = 'along("Longitud", &|t| format!("{:.2} m", t.longitud))'
        Prueba = "the_length_and_slope_of_the_table_are_only_the_declared_ones"
        Que = "la guitarra escribe la longitud medida en planta en lugar de la declarada (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-pendiente-derivada"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = 'along\("Pendiente", &\|t\| declared\(t, &declared_slope_value\)\)'
        Reemplazo = 'along("Pendiente", &|t| t.pendiente.map_or(MISSING.into(), |i| format!("{:.2} %", i * 100.0)))'
        Prueba = "the_length_and_slope_of_the_table_are_only_the_declared_ones"
        Que = "la guitarra deriva la pendiente de las soleras en lugar de la declarada (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-solera-por-tapa"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = 'at_manholes\("Cota solera", &\|z\| height\(z\.solera\)\)'
        Reemplazo = 'at_manholes("Cota solera", &|z| height(z.tapa))'
        Prueba = "the_table_reads_the_same_heights_as_redes_perfil"
        Que = "la guitarra escribe otra cota en la fila de la solera (F19-05)"
    },
    @{
        Nombre = "perfiles-sin-exageracion"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = 'z \* self\.exaggeration'
        Reemplazo = 'z'
        Prueba = "heights_are_drawn_exaggerated_and_everything_lies_at_z_zero"
        Que = "el perfil dibuja las cotas sin la exageracion de su titulo (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-tramo-repetido"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = '!drawn\.contains\(code\) && p\.link_by_code'
        Reemplazo = 'p.link_by_code'
        Prueba = "every_main_is_drawn_once_and_profiles_go_side_by_side"
        Que = "con --todos un ramal repite el colector ya dibujado (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-con-acometidas"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = '&& !Family::SewerConnection\.is\(&l\.family\)'
        Reemplazo = ''
        Prueba = "service_connections_get_no_profile"
        Que = "con --todos sale un perfil por acometida (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-alcance-ignorado"
        Archivo = "crates/redes-core/src/export/profile_view.rs"
        Patron = '&& scope\.keeps_link\(l\)'
        Reemplazo = ''
        Prueba = "a_link_left_out_by_the_scope_cuts_the_collector"
        Que = "con --solo-aprobados el perfil dibuja los tramos pendientes (F19-05, D73)"
    },
    @{
        Nombre = "perfiles-alcance-con-colector"
        Archivo = "crates/redes-cli/src/exportar.rs"
        Patron = '\(false, false\) if scope != ExportScope::default\(\) =>'
        Reemplazo = '(false, false) if false =>'
        Paquete = "redes-cli"
        Destino = "perfiles"
        Prueba = "the_profiles_refuse_what_they_cannot_draw"
        Que = "exportar perfiles --colector acepta un alcance que no aplica (F19-05, D73)"
    },
    @{
        Nombre = "ortofoto-pendiente-sin-escribir"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Some\(crate::ortho_file::store\(storage, path, built\)\?\.file\)'
        Reemplazo = '{ let _ = built; Some(o.data.file.clone()) }'
        Prueba = "the_save_writes_the_tiles_an_import_left_in_memory"
        Que = "guardar el proyecto sin escribir las teselas de la ortofoto importada (F15-14d)"
    },
    @{
        Nombre = "cli-aprobar-dry-como-aprobado"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Ok\(_\) if dry => Envelope::ok\("proyecto\.aprobar"\)'
        Reemplazo = 'Ok(_) if false => Envelope::ok("proyecto.aprobar")'
        Paquete = "redes-cli"
        Destino = "contrato"
        Prueba = "aprobar_el_proyecto_con_observados_devuelve_e_state_observed"
        Que = "responder al --dry-run de proyecto aprobar como si se hubiera aprobado (F15-14a, F15-14b)"
    },
    @{
        Nombre = "cli-guarda-sin-cambios"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '&& p\.revision != revision_on_disk'
        Reemplazo = '&& true'
        Paquete = "redes-cli"
        Destino = "canal"
        Prueba = "a_dry_run_review_writes_nothing_and_names_the_file_as_it_is"
        Que = "reescribir el proyecto aunque el comando no lo cambio (F15-14b, D50)"
    },
    @{
        Nombre = "cli-no-guarda-el-cambio"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '&& p\.revision != revision_on_disk'
        Reemplazo = '&& false'
        Paquete = "redes-cli"
        Destino = "canal"
        Prueba = "an_applied_review_is_saved_with_its_command"
        Que = "no guardar el proyecto que un comando de revision cambio (F15-14b, D50)"
    },
    @{
        Nombre = "cli-dry-run-sin-copia"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'let work: &mut Project = if dry \{'
        Reemplazo = 'let work: &mut Project = if false {'
        Paquete = "redes-cli"
        Destino = "canal"
        Prueba = "a_dry_run_review_writes_nothing_and_names_the_file_as_it_is"
        Que = "aplicar el --dry-run sobre el proyecto abierto y guardarlo (F15-14b, D50)"
    },
    @{
        Nombre = "cli-sobre-sin-efecto"
        Archivo = "crates/redes-cli/src/observaciones.rs"
        Patron = 'json!\(efecto\.estado_objeto\.map\(\|e\| e\.key\(\)\)\)'
        Reemplazo = 'json!(None::<&str>)'
        Paquete = "redes-cli"
        Destino = "canal"
        Prueba = "a_dry_run_review_writes_nothing_and_names_the_file_as_it_is"
        Que = "no derivar del Efecto el estado del objeto en el sobre (F15-14b)"
    },
    @{
        Nombre = "cli-pista-sin-mirar-el-proyecto"
        Archivo = "crates/redes-cli/src/observaciones.rs"
        Patron = 'ErrorCode::StateNotFound if p\.observaciones_de\(codigo\)\.is_some\(\) =>'
        Reemplazo = 'ErrorCode::StateNotFound if false =>'
        Paquete = "redes-cli"
        Destino = "canal"
        Prueba = "a_refused_review_leaves_the_file_byte_identical"
        Que = "mandar a la lista de objetos a quien cerro una observacion que no existe (F15-14b)"
    },
    @{
        Nombre = "validar-guardar-sin-commit"
        Archivo = "crates/redes-cli/src/validar.rs"
        Patron = '    if guardado\s*&&'
        Reemplazo = '    if false &&'
        Paquete = "redes-cli"
        Destino = "validar"
        Prueba = "los_umbrales_salen_del_archivo_y_se_pueden_guardar"
        Que = "validar --guardar sin anotar el cambio: el guardado unico no lo escribe (F15-14b)"
    },
    @{
        Nombre = "validar-dry-run-dice-guardado"
        Archivo = "crates/redes-cli/src/validar.rs"
        Patron = 'let guardado = args\.guardar && !dry;'
        Reemplazo = 'let guardado = args.guardar;'
        Paquete = "redes-cli"
        Destino = "validar"
        Prueba = "los_umbrales_salen_del_archivo_y_se_pueden_guardar"
        Que = "decir umbrales_guardados en un --dry-run que no guarda (F15-14b)"
    },
    @{
        Nombre = "densidad-de-otro-catalogo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'let Some\(catalogue\) = catalogue\.filter\(\|c\| drawn_from\(piece, c\)\) else \{'
        Reemplazo = 'let Some(catalogue) = catalogue else {'
        Prueba = "a_piece_not_drawn_from_the_catalogue_keeps_its_own_density"
        Que = "pesar una pieza con la densidad de un catalogo con el que no se horneo (F15-11c, D51)"
    },
    @{
        Nombre = "densidad-del-catalogo-a-otro-material"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if row\.material\.as_deref\(\)\.map\(material_key\)\.as_deref\(\) == Some\(material\) \{'
        Reemplazo = 'if true {'
        Prueba = "a_component_of_the_catalogue_material_is_weighed_with_the_catalogue_density"
        Que = "pesar el caucho de la junta con la densidad del PVC del catalogo (F15-11c, D51)"
    },
    @{
        Nombre = "densidad-de-la-fila-sobre-el-catalogo"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'row\.density = Some\(density\.clone\(\)\);'
        Reemplazo = 'row.density = row.density.clone().or(Some(density.clone()));'
        Prueba = "a_piece_not_drawn_from_the_catalogue_keeps_its_own_density"
        Que = "dejar que la densidad del despiece mande sobre la del catalogo (F15-11c, D40, D51)"
    },
    @{
        Nombre = "peso-de-una-fila-de-piezas"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'let volume = self\.quantity\.filter\(\|_\| self\.unit == VOLUME_UNIT\)\?;'
        Reemplazo = 'let volume = self.quantity?;'
        Prueba = "a_component_of_the_catalogue_material_is_weighed_with_the_catalogue_density"
        Que = "pesar como volumen una fila contada en piezas (F15-11c)"
    },
    @{
        Nombre = "linea-pesada-a-medias"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'self\.tonnes = None;'
        Reemplazo = 'let _ = 0;'
        Prueba = "a_component_of_the_catalogue_material_is_weighed_with_the_catalogue_density"
        Que = "dar el peso de una linea con filas sin densidad (F15-11c, D26)"
    },
    @{
        Nombre = "receta-con-densidad"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if row\.density\.is_some\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_recipe_row_with_a_density_is_refused"
        Que = "aceptar una densidad escrita por una receta (F15-11c, D26)"
    },
    @{
        Nombre = "pieza-propia-densidad-en-piezas"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'if row\.unit != VOLUME_UNIT \{'
        Reemplazo = 'if false {'
        Prueba = "a_volume_row_may_declare_its_density_with_its_source"
        Que = "aceptar una densidad en una fila contada en piezas (F15-11c)"
    },
    @{
        Nombre = "pieza-propia-densidad-sin-comprobar"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'if let Err\(why\) = crate::cantidades::declared_density_t_m3\(d\) \{'
        Reemplazo = 'if let Some(why) = None::<&str> {'
        Prueba = "a_volume_row_may_declare_its_density_with_its_source"
        Que = "aceptar una densidad sin fuente o en otra unidad en el despiece de una pieza propia (F15-11c, D26)"
    },
    @{
        Nombre = "catalogo-densidad-no-positiva"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '&& !\(d\.value\.is_finite\(\) && d\.value > 0\.0\)'
        Reemplazo = '&& false'
        Paquete = "redes-cli"
        Destino = "catalogo"
        Prueba = "the_catalogue_may_declare_its_material_density_with_its_reference"
        Que = "aceptar en el catalogo una densidad cero o negativa (F15-11c)"
    },
    @{
        Nombre = "catalogo-densidad-a-medias"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'absent_keys\(density, REQUIRED_DENSITY, "densidad\.", &mut out\);'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "catalogo"
        Prueba = "the_catalogue_may_declare_its_material_density_with_its_reference"
        Que = "aceptar una densidad del catalogo sin su referencia (F15-11c)"
    },
    @{
        Nombre = "despiece-cli-sin-peso"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '"peso_t": w\.tonnes\.map\(\|t\| round\(t, BILL_DECIMALS\)\),'
        Reemplazo = '"peso_t": None::<f64>,'
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Prueba = "a_declared_density_weighs_its_line_of_the_bill"
        Que = "no dar en el sobre el peso de una linea con densidad declarada (F15-11c)"
    },
    @{
        Nombre = "esquema-sin-argumentos"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '"argumentos": described_arguments\(cmd\),'
        Reemplazo = '"argumentos": Vec::<serde_json::Value>::new(),'
        Prueba = "a_command_without_subcommands_lists_its_arguments"
        Paquete = "redes-cli"
        Destino = "esquema"
        Que = "publicar las ordenes en redes esquema sin sus argumentos (F15-16)"
    },
    @{
        Nombre = "esquema-grupos-como-hojas"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'if cmd\.has_subcommands\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "every_command_is_published_with_the_arguments_its_help_shows"
        Paquete = "redes-cli"
        Destino = "esquema"
        Que = "publicar los grupos (importar, objeto...) en vez de las ordenes que corren (F15-16)"
    },
    @{
        Nombre = "esquema-sin-avisos-de-hornear"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\.chain\(hornear::WARNING_CODES\)'
        Reemplazo = ''
        Prueba = "every_code_the_sources_emit_is_in_the_catalogue"
        Paquete = "redes-cli"
        Destino = "esquema"
        Que = "dejar fuera del catalogo los avisos que emite biblioteca hornear (F15-16)"
    },    @{
        Nombre = "ayuda-aprobar-sin-observados"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = ' u\s*/// observados sin resolver \(`E_STATE_OBSERVED`\)\.'
        Reemplazo = '.'
        Prueba = "the_help_names_the_refusals_the_command_makes"
        Paquete = "redes-cli"
        Destino = "esquema"
        Que = "volver a decir en la ayuda de proyecto aprobar que solo bloquean los pendientes (F18-11)"
    },
    @{
        Nombre = "ayuda-reabrir-sin-codigo"
        Archivo = "crates/redes-cli/src/observaciones.rs"
        Patron = '\(`E_STATE_OBS_ABIERTAS`\): se cierran'
        Reemplazo = 'se cierran'
        Prueba = "the_help_names_the_refusals_the_command_makes"
        Paquete = "redes-cli"
        Destino = "esquema"
        Que = "callar en la ayuda de objeto reabrir el codigo con que se niega (F18-11)"
    },
    @{
        Nombre = "deshacer-sin-superficies"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'surfaces\.put\(p, side\);'
        Reemplazo = 'let _ = (surfaces, side);'
        Prueba = "choosing_the_reference_surface_and_undoing_gives_it_back"
        Que = "deshacer sin devolver la superficie de referencia ni la quitada (F15-14c, D46 P7)"
    },
    @{
        Nombre = "deshacer-sin-aspecto-ni-reglas"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'Side::Before => before\.write\(p\),'
        Reemplazo = 'Side::Before => {}'
        Prueba = "the_terrain_look_and_the_rules_are_commands_that_undo"
        Que = "deshacer sin devolver el aspecto del terreno ni las reglas (F15-14c, D46 P7)"
    },
    @{
        Nombre = "aspecto-sin-sanear"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'let aspecto = aspecto\.sanitised\(\);'
        Reemplazo = 'let aspecto = *aspecto;'
        Prueba = "the_terrain_look_and_the_rules_are_commands_that_undo"
        Que = "guardar un aspecto del terreno fuera de rango (F15-14c)"
    },
    @{
        Nombre = "reglas-sin-comprobar"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = '\.comprobar\(\)'
        Reemplazo = '.comprobar().or(Ok::<(), String>(()))'
        Prueba = "an_invalid_command_changes_neither_the_revision_nor_the_journal"
        Que = "guardar reglas de validacion sin sentido por el canal (F15-14c)"
    },
    @{
        Nombre = "app-vista-no-sigue-al-deshacer-aspecto"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'self\.terrain_look = self\.project\.effective_terrain_look\(\);'
        Reemplazo = 'let _ = self.project.effective_terrain_look();'
        Paquete = "redes-app"
        Prueba = "the_terrain_look_is_journalled_and_undone"
        Que = "deshacer el aspecto del terreno sin que el panel lo siga (F15-14c)"
    },
    @{
        Nombre = "app-vista-no-sigue-a-la-referencia"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'self\.surface_displays\.clear\(\);\s*self\.reference_changed\(\);'
        Reemplazo = 'self.surface_displays.clear();'
        Paquete = "redes-app"
        Prueba = "choosing_the_reference_surface_and_undoing_gives_it_back"
        Que = "cambiar o deshacer la superficie de referencia sin rehacer lo que la vista saca de ella (F15-14c)"
    },
    @{
        Nombre = "cli-superficie-fuera-del-canal"
        Archivo = "crates/redes-cli/src/superficie.rs"
        Patron = 'let done = asked\.clone\(\)\.map\(\|c\| api::aplicar\(p, c\)\)\.transpose\(\);'
        Reemplazo = 'let done: Result<Option<api::Efecto>, api::RedesError> = Ok(None);'
        Paquete = "redes-cli"
        Destino = "superficies"
        Prueba = "surfaces_are_imported_listed_chosen_and_removed"
        Que = "elegir la superficie de referencia en la CLI sin pasar por el canal (F15-14c)"
    },
    @{
        Nombre = "lote-sin-copia"
        Archivo = "crates/redes-core/src/session/batch.rs"
        Patron = 'apply_in_layers\(&mut copy, command, fuentes, roots\)'
        Reemplazo = 'apply_in_layers(p, command, fuentes, roots)'
        Prueba = "session::batch"
        Que = "aplicar un lote directamente sobre el proyecto: lo que fallo deja lo anterior a medias (F15-14f, D58)"
    },
    @{
        Nombre = "lote-op-desconocido-otro-codigo"
        Archivo = "crates/redes-core/src/session/batch.rs"
        Patron = 'FormatUnsupported(?=,\s*"`\{op\}`)'
        Reemplazo = 'ArgInvalid'
        Prueba = "an_unknown_op_is_unsupported_and_names_its_place"
        Que = "rechazar un op que no existe con otro codigo que E_FMT_UNSUPPORTED (F15-14f)"
    },
    @{
        Nombre = "lote-campo-requerido-sin-mirar"
        Archivo = "crates/redes-core/src/session/batch.rs"
        Patron = 'f\.required && fields\.get'
        Reemplazo = 'false && fields.get'
        Prueba = "a_missing_field_or_op_is_arg_missing"
        Que = "dejar a serde un campo requerido ausente: E_ARG_INVALID en vez de E_ARG_MISSING (F15-14f)"
    },
    @{
        Nombre = "lote-campo-ajeno-aceptado"
        Archivo = "crates/redes-core/src/session/batch.rs"
        Patron = '\.find\(\|k\| \*k != "op" && spec\.field\(k\)\.is_none\(\)\)'
        Reemplazo = '.find(|_| false)'
        Prueba = "a_field_outside_the_contract_or_a_wrong_value_is_refused"
        Que = "ignorar en silencio un campo que no es del op, p. ej. un error de tecleo (F15-14f, D58)"
    },
    @{
        Nombre = "spec-requerido-como-opcional"
        Archivo = "crates/redes-core/src/base/command_spec.rs"
        Patron = 'required\("texto", TEXT\),'
        Reemplazo = 'optional("texto", TEXT),'
        Prueba = "the_table_says_what_serde_reads"
        Que = "publicar como opcional un campo que serde exige (F15-14f)"
    },
    @{
        Nombre = "fuentes-en-carpeta-ignora-la-carpeta"
        Archivo = "crates/redes-core/src/sources.rs"
        Patron = 'self\.folder\.join\(ruta\)'
        Reemplazo = 'ruta.to_path_buf()'
        Prueba = "a_relative_path_is_read_from_the_folder_and_an_absolute_one_as_it_is"
        Que = "leer las rutas relativas de un lote desde la carpeta actual (F15-14f, D58)"
    },
    @{
        Nombre = "cli-lote-rutas-desde-la-carpeta-actual"
        Archivo = "crates/redes-cli/src/aplicar.rs"
        Patron = 'FuentesEnCarpeta::new\(&FuentesDisco, batch_folder\(&a\.comandos\)\)'
        Reemplazo = 'FuentesEnCarpeta::new(&FuentesDisco, PathBuf::new())'
        Paquete = "redes-cli"
        Destino = "aplicar"
        Prueba = "a_batch_leaves_the_same_project_as_its_commands_one_by_one"
        Que = "leer las importaciones de un lote desde la carpeta actual y no desde la del lote (F15-14f, D58)"
    },
    @{
        Nombre = "cli-esquema-sin-ops-del-lote"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '"comandos_lote": batch_commands\(\),'
        Reemplazo = '"comandos_lote": serde_json::Value::Null,'
        Paquete = "redes-cli"
        Destino = "aplicar"
        Prueba = "the_schema_publishes_every_op_with_its_fields"
        Que = "no publicar en redes esquema los op del lote y sus campos (F15-14f)"
    },
    @{
        Nombre = "horneadas-conserva-pieza-vieja"
        Archivo = "crates/redes-core/src/session/presentation.rs"
        Patron = '\.is_some_and\(\|m\| m\.starts_with\(&stale_prefix\)\)'
        Reemplazo = '.is_some_and(|_| false)'
        Prueba = "baked_pieces_go_to_the_objects_the_recipe_draws_and_stale_ones_leave"
        Que = "dejar a un objeto sin datos la pieza horneada con datos viejos (F15-14e)"
    },
    @{
        Nombre = "ancla-por-tipo-no-se-dibuja"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\s*\.or_else\(\|\| by_name\.and_then\(\|by_name\| kind_anchor_offset\(link, node, by_name\)\)\)'
        Reemplazo = ''
        Prueba = "a_pipe_is_drawn_from_the_anchor_of_its_kind_on_a_user_piece"
        Que = "dibujar el tubo hasta la pieza de respaldo y no hasta el ancla entrada/salida de una pieza propia (F15-14e, D46 P1)"
    },
    @{
        Nombre = "ancla-por-tipo-de-otro-tubo"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '!name\.contains\("__"\) && '
        Reemplazo = ''
        Prueba = "a_pipe_is_drawn_from_the_anchor_of_its_kind_on_a_user_piece"
        Que = "recortar un tubo en el ancla de otro tubo porque su nombre contiene entrada (F15-14e)"
    },
    @{
        Nombre = "ancla-por-tipo-al-reves"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = '\("salida", "entrada"\)\s*\} else \{'
        Reemplazo = '("entrada", "salida") } else {'
        Prueba = "a_pipe_is_drawn_from_the_anchor_of_its_kind_on_a_user_piece"
        Que = "hacer nacer el tubo que sale del nodo en el ancla de entrada del nodo (F15-14e)"
    },
    @{
        Nombre = "deshacer-modelo-sin-biblioteca"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'p\.biblioteca = self\.library\.clone\(\);'
        Reemplazo = ''
        Prueba = "baking_in_a_session_is_undone_exactly"
        Que = "deshacer un horneado sin devolver la biblioteca que el proyecto nombraba (F15-14e)"
    },
    @{
        Nombre = "app-modelo-fuera-de-la-sesion"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let efecto = self\.sesion\.aplicar_con\(comando, fuentes\)\?;\s*self\.take_session_project\(\);'
        Reemplazo = 'let efecto = self.sesion.aplicar_con(comando, fuentes)?;'
        Paquete = "redes-app"
        Prueba = "ca08_an_orthophoto_left_in_memory_goes_with_the_rescue"
        Que = "aplicar en la sesion un comando que lee archivos sin que la vista lo vea (F15-14e)"
    },
    @{
        Nombre = "registro-tipo-valvula-sin-un-subtipo"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"altitud", "guillotina", "pinch"\], "requerido": true'
        Reemplazo = '"altitud", "guillotina"], "requerido": true'
        Prueba = "every_list_naming_the_kind_lists_exactly_the_subtypes"
        Paquete = "redes-core"
        Que = "dejar tipo_valvula sin el subtipo pinch (RD-M1)"
    },
    @{
        Nombre = "ingesta-lista-sin-comprobar"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'if !lista\.contains\(&text\) \{'
        Reemplazo = 'if false {'
        Prueba = "list_attributes_are_checked_against_the_registry_and_the_subtype"
        Paquete = "redes-core"
        Que = "importar un valor fuera de la lista de la familia sin avisar (RD-M1)"
    },
    @{
        Nombre = "ingesta-tipo-sin-contrastar-con-subtipo"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\} else if kind == Some\(key\.as_str\(\)\) && text != subtipo \{'
        Reemplazo = '} else if false {'
        Prueba = "list_attributes_are_checked_against_the_registry_and_the_subtype"
        Paquete = "redes-core"
        Que = "no avisar cuando el tipo declarado contradice el subtipo (RD-M1)"
    },
    @{
        Nombre = "registro-dn-ramal-sin-unidad"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '\{"clave": "dn_ramal", "etiqueta": "Dn ramal", "unidad": "mm"'
        Reemplazo = '{"clave": "dn_ramal", "etiqueta": "Dn ramal", "unidad": "none"'
        Prueba = "every_length_has_a_unit_and_pipe_sizes_share_the_dn_unit"
        Paquete = "redes-core"
        Que = "dejar el DN del ramal sin unidad en el registro (RD-M2)"
    },
    @{
        Nombre = "validar-diametro-exterior-en-m"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = '\.filter\(\|d\| \*d > 0\.0\)\s*\.map\(\|d\| d / 1000\.0\)\?;'
        Reemplazo = '.filter(|d| *d > 0.0)?;'
        Prueba = "the_wall_from_the_outside_diameter_reads_it_in_mm"
        Paquete = "redes-core"
        Destino = "validar"
        Que = "leer en m el diametro exterior del tubo, que el registro da en mm (RD-M2)"
    },
    @{
        Nombre = "registro-con-valor-por-omision"
        Archivo = "crates/redes-core/data/familias.json"
        Patron = '"requerido": true, "grupo": "estructural", "restricciones": \[\{"min": 0\.6\}'
        Reemplazo = '"requerido": true, "grupo": "estructural", "defecto": 1.2, "restricciones": [{"min": 0.6}'
        Prueba = "the_registry_brings_no_default_design_value"
        Paquete = "redes-core"
        Que = "devolver al registro el diametro interior por omision del pozo (RD-M3)"
    },
    @{
        Nombre = "validar-separacion-sin-decir-ejes"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'm de \{\} entre ejes en planta \(mín'
        Reemplazo = 'm en planta de {} (mín'
        Prueba = "separacion_agua_alcantarillado"
        Paquete = "redes-core"
        Destino = "validar"
        Que = "no decir que la separacion se mide entre ejes en planta (RD-M6)"
    },
    @{
        Nombre = "validar-longitud-3d-con-z-de-dibujo"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'match l\.length_3d_from_data\(\) \{'
        Reemplazo = 'match Ok::<f64, &''static str>(l.length_3d()) {'
        Prueba = "a_link_without_heights_as_data_is_measured_in_plan_only"
        Paquete = "redes-core"
        Destino = "validar"
        Que = "comparar la longitud declarada con la 3D aunque la Z sea de dibujo (RD-M5b)"
    },
    @{
        Nombre = "geojson-longitud-siempre-en-planta"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = '"longitud_m": length,'
        Reemplazo = '"longitud_m": l.length_2d(),'
        Prueba = "the_geojson_says_what_each_length_measures"
        Paquete = "redes-core"
        Que = "dar en el GeoJSON la longitud en planta como principal aunque las cotas sean dato (RD-M5b)"
    },
    @{
        Nombre = "cli-lista-longitud-siempre-en-planta"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = '"longitud_m": round\(longitud, 2\)'
        Reemplazo = '"longitud_m": round(l.length_2d(), 2)'
        Prueba = "the_object_list_says_what_each_length_measures"
        Paquete = "redes-cli"
        Destino = "contrato"
        Que = "dar en objeto lista la longitud en planta como principal aunque las cotas sean dato (RD-M5b)"
    },
    @{
        Nombre = "acciones-aprobar-otro-comando"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = 'match self\.apply\(Comando::AprobarProyecto\) \{'
        Reemplazo = 'match self.apply(Comando::ReabrirObjeto { codigo: String::new() }) {'
        Paquete = "redes-app"
        Prueba = "the_cli_and_the_app_approve_the_project_and_reopen_alike"
        Que = "el boton Aprobar proyecto no manda proyecto aprobar (F18-02)"
    },
    @{
        Nombre = "acciones-error-sin-codigo"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = 'format!\("\{\}: \{\}", e\.code\(\)\.as_str\(\), e\.message\(\)\)'
        Reemplazo = 'e.message()'
        Paquete = "redes-app"
        Prueba = "a_failed_export_tells_the_cli_code"
        Que = "el aviso de una accion fallida sin su codigo E_* (F18-02)"
    },
    @{
        Nombre = "acciones-reimportar-siempre-acepta-bajas"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = 'Formato::por_extension\(path\),\s*accept_removals,'
        Reemplazo = 'Formato::por_extension(path), true,'
        Paquete = "redes-app"
        Prueba = "the_cli_and_the_app_reimport_alike"
        Que = "reimportar desde la app aceptando bajas sin que se pida (F18-02)"
    },
    @{
        Nombre = "acciones-gltf-sin-terreno"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = 'OpcionesGltf \{ con_terreno: true \}'
        Reemplazo = 'OpcionesGltf { con_terreno: false }'
        Paquete = "redes-app"
        Prueba = "the_cli_and_the_app_write_the_same_files"
        Que = "el glTF de la app sin el terreno que lleva exportar gltf (F18-02)"
    },
    @{
        Nombre = "acciones-sin-dialogo-no-escribe"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = 'Some\(path\) => \{\s*self\.write_output\(output, &path\);'
        Reemplazo = 'Some(_path) => {'
        Paquete = "redes-app"
        Prueba = "a_failed_export_tells_the_cli_code"
        Que = "sin dialogo de archivos no se escribe junto al proyecto (F18-02, D78)"
    },
    @{
        Nombre = "deshacer-importacion-por-diferencias"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'Ok\(efecto\) if imports => \{'
        Reemplazo = 'Ok(efecto) if imports && false => {'
        Paquete = "redes-app"
        Prueba = "the_cli_and_the_app_reimport_alike"
        Que = "deshacer una reimportacion solo por diferencias: quedan sus fuentes (F18-02)"
    },
    @{
        Nombre = "epoca-dxf-sin-escribir"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'if let Some\(epoch\) = p\.declared_epoch\(\) \{'
        Reemplazo = 'if let Some(epoch) = p.declared_epoch().filter(|_| false) {'
        Paquete = "redes-cli"
        Destino = "epoca"
        Prueba = "the_round_trip_through_the_own_dxf_keeps_the_epoch"
        Que = "no escribir la época en REDES_INFO: la ida y vuelta por DXF la pierde (RD-T10b)"
    },
    @{
        Nombre = "epoca-dxf-sin-leer"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'let epoch_in_file = dxf_epoch\(&textos\)\?;'
        Reemplazo = 'let epoch_in_file: Option<f64> = None;'
        Paquete = "redes-cli"
        Destino = "epoca"
        Prueba = "the_round_trip_through_the_own_dxf_keeps_the_epoch"
        Que = "no leer la época de REDES_INFO al importar el DXF propio (RD-T10b)"
    },
    @{
        Nombre = "epoca-mezclada-elige-una"
        Archivo = "crates/redes-core/src/model.rs"
        Patron = 'epochs\.all\(\|e\| e == first\)\.then_some\(first\)'
        Reemplazo = 'Some(first)'
        Paquete = "redes-cli"
        Destino = "epoca"
        Prueba = "the_round_trip_through_the_own_dxf_keeps_the_epoch"
        Que = "escribir en el DXF la época de la primera entrega aunque otra declare otra (RD-T10b, D38)"
    },
    @{
        Nombre = "epoca-las-wkt2-sin-leer"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'epoch: declared\.epoch,'
        Reemplazo = 'epoch: None,'
        Prueba = "a_wkt2_coordinate_metadata_gives_the_crs_and_its_epoch"
        Que = "no leer la época de COORDINATEMETADATA de una nube LAS (RD-T10b)"
    },
    @{
        Nombre = "angulo-codo-umbral-inventado"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'bend_angle::bend_angle\(p, reglas\.codo_angulo_tolerancia_grados, &mut cx\);'
        Reemplazo = 'bend_angle::bend_angle(p, reglas.codo_angulo_tolerancia_grados.or(Some(1.0)), &mut cx);'
        Destino = "validar"
        Prueba = "the_bend_angle_rule_needs_the_users_tolerance_and_two_pipes"
        Que = "suponer una tolerancia del ángulo del codo que el usuario no dio (RD-I7d, D83)"
    },
    @{
        Nombre = "angulo-codo-callado"
        Archivo = "crates/redes-core/src/validar/bend_angle.rs"
        Patron = 'if off\.abs\(\) <= tolerance \+ 1e-9 \{'
        Reemplazo = 'if true {'
        Destino = "validar"
        Prueba = "a_45_degree_bend_between_pipes_turning_60_is_a_discrepancy_with_both_angles"
        Que = "no marcar un codo de 45° entre tramos que se desvían 60° (RD-I7d)"
    },
    @{
        Nombre = "angulo-codo-sin-tramos"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'between_pipes_deg: deflection\(&legs_of\(p, n\)\),'
        Reemplazo = 'between_pipes_deg: deflection(&legs_of(p, n)).or(Some(0.0)),'
        Destino = "validar"
        Prueba = "the_bend_angle_rule_needs_the_users_tolerance_and_two_pipes"
        Que = "comparar el ángulo de un codo sin sus dos tramos (RD-I7d)"
    },
    @{
        Nombre = "abscisa-panel-oculta"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'let chainage = h\.abscisa\.filter\(\|a\| a\.is_finite\(\)\)\?;'
        Reemplazo = 'let chainage = h.abscisa.filter(|_| false)?;'
        Paquete = "redes-app"
        Prueba = "a_finding_along_a_pipe_shows_its_chainage_apart"
        Que = "no mostrar aparte la abscisa del hallazgo en el panel Validación (RD-I4c)"
    },
    @{
        Nombre = "captura-distancia-ignorada"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = 'if let Some\(distance\) = asked\.distance_m \{'
        Reemplazo = 'if let Some(distance) = asked.distance_m.filter(|_| false) {'
        Paquete = "redes-app"
        Prueba = "a_capture_keeps_the_distance_and_angles_it_asks_for"
        Que = "la captura con --seleccion o corte dibuja a la distancia de su vista y no a la pedida (RD-I7e)"
    },
    @{
        Nombre = "etiqueta-tramo-tras-el-pozo"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\.filter\(\|s\| !shadows\.iter\(\)\.any\(\|n\| n\.hides\(\*\*s\)\)\),'
        Reemplazo = '.filter(|_| true),'
        Paquete = "redes-app"
        Prueba = "the_label_of_a_reviewed_link_is_not_where_its_end_nodes_hide_the_pipe"
        Que = "poner la etiqueta del tramo en el eje que tapa su pozo (F18-22c)"
    },
    @{
        Nombre = "filtro-rombo-legible"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\(_, true\) => FILTERED_NODE_PX\.max\(SELECTED_FAR_NODE_PX\),'
        Reemplazo = '(_, true) => FAR_NODE_PX,'
        Prueba = "what_a_filter_leaves_far_away_is_a_legible_mark"
        Que = "dibujar lo filtrado lejos con el rombo diminuto de siempre (F18-21d)"
    },
    @{
        Nombre = "filtro-marcas-sobre-el-3d"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if !layers\.filter\.is_active\(\) \|\| !layers\.nodos \{'
        Reemplazo = 'if true {'
        Prueba = "what_a_filter_leaves_far_away_is_a_legible_mark"
        Que = "no marcar sobre el pase 3D lo filtrado lejos (F18-21d)"
    },
    @{
        Nombre = "etiqueta-dentro-del-lienzo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let x = if right \+ size\[0\] <= right_edge \{'
        Reemplazo = 'let x = if true {'
        Paquete = "redes-app"
        Prueba = "a_label_by_the_edge_of_the_canvas_stays_whole_beside_its_object"
        Que = "dejar la etiqueta a la derecha aunque el borde la corte o tape su objeto (F18-21d)"
    },
    @{
        Nombre = "etiqueta-de-objeto-fuera-del-lienzo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if !view_room::is_clear\(anchor, clear\) \{'
        Reemplazo = 'if false {'
        Paquete = "redes-app"
        Prueba = "a_label_by_the_edge_of_the_canvas_stays_whole_beside_its_object"
        Que = "meter en el lienzo la etiqueta de un objeto que no está a la vista (F18-21d)"
    },
    @{
        Nombre = "acta-ruta-en-separadores"
        Archivo = "crates/redes-app/src/project_actions.rs"
        Patron = "if c == '\\\\' \|\| c == '/' \{"
        Reemplazo = 'if false {'
        Paquete = "redes-app"
        Prueba = "the_record_path_breaks_at_separators_and_keeps_the_file_name_whole"
        Que = "partir la ruta del acta en cualquier letra (F18-02e)"
    },
    @{
        Nombre = "ortofoto-nula-remuestreada"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'shift_px < NULL_SHIFT_TOLERANCE_PX\)'
        Reemplazo = 'shift_px < 0.0)'
        Prueba = "a_photo_across_a_null_transformation_goes_in_untouched"
        Que = "remuestrear una foto en WGS 84 sobre un proyecto SIRGAS aunque la reproyección no la mueva (F21-03g)"
    },
    @{
        Nombre = "ortofoto-desplazamiento-sin-tope"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'shift_px < NULL_SHIFT_TOLERANCE_PX\)'
        Reemplazo = 'shift_px >= 0.0)'
        Prueba = "an_image_in_another_crs_is_reprojected_onto_the_project"
        Que = "colocar tal cual una foto de otro huso UTM sin mirar cuánto la mueve la reproyección (F21-03g)"
    },
    @{
        Nombre = "ortofoto-desplazamiento-sin-reproyectar"
        Archivo = "crates/redes-core/src/orthophoto.rs"
        Patron = 'let \(moved_x, moved_y\) = reprojection\.apply\(x, y\);'
        Reemplazo = 'let (moved_x, moved_y) = (x, y);'
        Prueba = "an_image_in_another_crs_is_reprojected_onto_the_project"
        Que = "medir el desplazamiento de la foto sin reproyectar sus esquinas (F21-03g)"
    },
    @{
        Nombre = "entrega-ruta-en-journal"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = '\*archivo = archivo\.named_only\(\);'
        Reemplazo = ''
        Prueba = "every_import_reads_from_memory_and_journals_the_fingerprint_of_its_bytes"
        Que = "guardar en el journal la carpeta de la entrega y no solo su nombre (F21-03i, D86)"
    },
    @{
        Nombre = "entrega-world-con-carpeta"
        Archivo = "crates/redes-core/src/session/imports.rs"
        Patron = '\*world = delivery_file_name\(world\);'
        Reemplazo = '*world = world.clone();'
        Prueba = "the_journal_keeps_the_world_files_name_without_its_folder"
        Que = "guardar en el journal la carpeta del world file de la ortofoto (F21-03i, D86)"
    },
    @{
        Nombre = "entrega-nombre-solo-barra"
        Archivo = "crates/redes-core/src/base/command.rs"
        Patron = 'path\.rsplit\(\[''/'', ''\\\\''\]\)'
        Reemplazo = 'path.rsplit(''/'')'
        Prueba = "a_delivery_keeps_its_file_name_and_drops_its_folder"
        Que = "cortar la ruta solo en / y dejar la carpeta de Windows en el .redes (F21-03i, D86)"
    },
    @{
        Nombre = "entrega-plan-con-carpeta"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'archivo: crate::base::delivery_file_name\(&if proyecto'
        Reemplazo = 'archivo: String::clone(&if proyecto'
        Prueba = "importa_un_plan_minimo"
        Que = "guardar en fuentes la ruta del plan con su carpeta (F21-03i, D86)"
    },
    @{
        Nombre = "entrega-topografia-con-carpeta"
        Archivo = "crates/redes-core/src/survey.rs"
        Patron = 'archivo: crate::base::delivery_file_name\(&path\.to_string_lossy\(\)\),'
        Reemplazo = 'archivo: path.display().to_string(),'
        Prueba = "an_import_by_absolute_path_keeps_only_the_file_name"
        Paquete = "redes-cli"
        Destino = "topografia"
        Que = "guardar en fuentes la ruta absoluta de la topografía (F21-03i, D86)"
    },
    @{
        Nombre = "capas-comunes-con-alcantarillado"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'NetworkLayer::Shared => self\.comunes,'
        Reemplazo = 'NetworkLayer::Shared => self.alcantarillado,'
        Paquete = "redes-core"
        Prueba = "the_shared_structures_have_a_layer_of_their_own"
        Que = "las estructuras comunes se apagan con el alcantarillado y no con su capa (F18-13)"
    },
    @{
        Nombre = "capas-comun-es-alcantarillado"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '_ => NetworkLayer::Shared,'
        Reemplazo = '_ => NetworkLayer::Sewer,'
        Paquete = "redes-app"
        Prueba = "the_shared_structures_are_a_layer_with_their_count"
        Que = "las familias comun.* cuentan como alcantarillado (F18-13)"
    },
    @{
        Nombre = "tema-no-cambia"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'self\.theme = Some\(theme\);'
        Reemplazo = 'let _ = theme;'
        Paquete = "redes-app"
        Prueba = "the_theme_changes_the_look"
        Que = "los botones Oscuro y Claro no cambian el aspecto (F18-13)"
    },
    @{
        Nombre = "cifras-sin-alinear"
        Archivo = "crates/redes-app/src/look.rs"
        Patron = '\(widest - own\)\.max\(0\.0\)'
        Reemplazo = '0.0 * (widest - own)'
        Paquete = "redes-app"
        Prueba = "values_line_up_by_their_decimal_point"
        Que = "los valores no se alinean por el punto decimal (F18-13)"
    },
    @{
        Nombre = "cifras-proporcionales"
        Archivo = "crates/redes-app/src/look.rs"
        Patron = 'features: TABULAR,'
        Reemplazo = 'features: "",'
        Paquete = "redes-app"
        Prueba = "the_figures_are_all_one_width"
        Que = "las cifras sin tnum: cada digito con su ancho (F18-13)"
    },
    @{
        Nombre = "cinta-alto-sin-panel"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'STRIP_H \+ if open \{ PANEL_H \}'
        Reemplazo = 'STRIP_H + if open { 0.0 }'
        Paquete = "redes-app"
        Prueba = "the_first_canvas_is_the_laid_out_one"
        Que = "el primer lienzo no descuenta el panel de la cinta y deja una franja (F18-14e)"
    },
    @{
        Nombre = "cinta-filtro-sin-ancho"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = '\.max_w\(line_width\("Filtro"\)\)'
        Reemplazo = '.max_w(2000.0)'
        Paquete = "redes-app"
        Prueba = "every_tab_fits_the_window_and_the_view_keeps_its_height"
        Que = "el filtro de la cinta se sale de la ventana (F18-14d)"
    },
    @{
        Nombre = "cinta-desplegable-no-abre"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'self\.ribbon\.dropped = \(self\.ribbon\.dropped != Some\(key\)\)\.then_some\(key\);'
        Reemplazo = 'self.ribbon.dropped = None;'
        Paquete = "redes-app"
        Prueba = "the_findings_drop_under_the_validation_group"
        Que = "la flecha de un grupo de la cinta no despliega nada (F18-14d)"
    },
    @{
        Nombre = "vista-tinta-del-tema"
        Archivo = "crates/redes-app/src/look.rs"
        Patron = '    wear\(Look::new\(Theme::Dark\)\);\n    let built = build\(\);'
        Reemplazo = '    let built = build();'
        Paquete = "redes-app"
        Prueba = "the_view_keeps_the_dark_ink_in_the_light_theme"
        Que = "lo dibujado sobre la vista toma la tinta del tema claro (F18-14c)"
    },
    @{
        Nombre = "vidrio-tecla-muda"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = '        \.on_press_tx\(press\(action\)\)'
        Reemplazo = '        .on_press_tx(|_: &mut State, _: &mut Tx| {})'
        Paquete = "redes-app"
        Prueba = "the_glass_bar_and_the_view_tab_do_the_same"
        Que = "una tecla de la barra de vidrio no hace nada (F18-16)"
    },
    @{
        Nombre = "vidrio-camara-siempre-encendida"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'turn\.min\(360\.0 - turn\) < 0\.5 && '
        Reemplazo = 'true || '
        Paquete = "redes-app"
        Prueba = "the_glass_bar_and_the_view_tab_do_the_same"
        Que = "la tecla de una vista sigue encendida al girar la camara (F18-16)"
    },
    @{
        Nombre = "arbol-sin-avisos"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = '\.filter\(\|h\| matches!\(h\.severidad, Severidad::Grave \| Severidad::Aviso\)\)'
        Reemplazo = '.filter(|_| false)'
        Paquete = "redes-app"
        Prueba = "a_row_wears_its_state_and_the_failures_of_the_last_validation"
        Que = "el arbol no marca lo que la validacion encontro incumpliendo (F18-15)"
    },
    @{
        Nombre = "arbol-no-revela"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = '            Some\(code\) => self\.reveal_in_tree\(&code\),'
        Reemplazo = '            Some(_) => {}'
        Paquete = "redes-app"
        Prueba = "the_selection_goes_from_the_tree_to_the_view_and_back"
        Que = "lo seleccionado en la vista no se revela en el arbol (F18-15)"
    },
    @{
        Nombre = "arbol-no-selecciona"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = '        self\.choose_search_result\(id\);'
        Reemplazo = '        let _ = id;'
        Paquete = "redes-app"
        Prueba = "the_selection_goes_from_the_tree_to_the_view_and_back"
        Que = "elegir un objeto en el arbol no lo selecciona (F18-15)"
    },
    @{
        Nombre = "arbol-fila-cortada"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = '\(room / ROW_H\)\.floor\(\)\.max\(0\.0\) \* ROW_H'
        Reemplazo = 'room.max(0.0)'
        Paquete = "redes-app"
        Prueba = "the_selection_goes_from_the_tree_to_the_view_and_back"
        Que = "el arbol no mide filas enteras y la de arriba queda cortada (F18-15)"
    },
    @{
        Nombre = "cinta-pestana-no-cambia"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'self\.ribbon = Ribbon::showing\(tab\);'
        Reemplazo = 'self.ribbon.open = true;'
        Paquete = "redes-app"
        Prueba = "the_ribbon_changes_tab_and_folds"
        Que = "pulsar una pestana de la cinta no la abre (F18-14)"
    },
    @{
        Nombre = "cinta-no-se-pliega"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'self\.ribbon\.open = !self\.ribbon\.open;'
        Reemplazo = 'self.ribbon.open = true;'
        Paquete = "redes-app"
        Prueba = "the_ribbon_changes_tab_and_folds"
        Que = "pulsar la pestana abierta no pliega la cinta (F18-14)"
    },
    @{
        Nombre = "cinta-pestana-de-captura"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = '\.find\(\|t\| t\.key\(\)\.strip_prefix\("pestana-"\) == Some\(name\.as_str\(\)\)\)'
        Reemplazo = '.find(|_| false)'
        Paquete = "redes-app"
        Prueba = "the_ribbon_changes_tab_and_folds"
        Que = "--pestana no abre la pestana pedida en la captura (F18-14)"
    },
    @{
        Nombre = "cinta-boton-en-todas"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'for a in all\.iter\(\)\.filter\(\|a\| a\.tab == tab\) \{'
        Reemplazo = 'for a in all.iter() {'
        Paquete = "redes-app"
        Prueba = "each_button_is_on_its_tab"
        Que = "cada pestana muestra los botones de todas (F18-14)"
    },
    @{
        Nombre = "cinta-aprobar-observa"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'run: Run::Plain\(\|s\| on_selection\(s, \|s, c\| s\.aprobar\(c\)\)\),'
        Reemplazo = 'run: Run::Plain(|s| on_selection(s, |s, c| s.observar(c))),'
        Paquete = "redes-app"
        Prueba = "the_ribbon_reviews_the_selection_as_the_inspector_does"
        Que = "Aprobar de la cinta no manda el comando del Aprobar del inspector (F18-14)"
    },
    @{
        Nombre = "cinta-planta-isometrica"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'look_from\(s, PLAN\);'
        Reemplazo = 'look_from(s, ISO);'
        Paquete = "redes-app"
        Prueba = "the_header_and_the_view_tab_do_what_they_did"
        Que = "Planta de la cinta mira desde la isometrica (F18-14)"
    },
    @{
        Nombre = "cabecera-validar-no-valida"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = '\.key\("cab-validar"\)\s*\.on_press\(\|s: &mut State\| s\.validar\(\)\)'
        Reemplazo = '.key("cab-validar").on_press(|_: &mut State| {})'
        Paquete = "redes-app"
        Prueba = "the_header_and_the_view_tab_do_what_they_did"
        Que = "Validar de la cabecera no valida como el de la cinta (F18-14)"
    },
    @{
        Nombre = "barra-aviso-entero"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if chars\.len\(\) <= STATUS_NOTICE_CHARS \{'
        Reemplazo = 'if true {'
        Paquete = "redes-app"
        Prueba = "a_long_notice_leaves_the_review_state_in_the_status_bar"
        Que = "la barra escribe la ruta entera del acta y deja fuera el estado de la revision (F18-02f)"
    },
    @{
        Nombre = "arbol-revela-al-fondo"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = 'if object < network \+ fit \{'
        Reemplazo = 'if false {'
        Paquete = "redes-app"
        Prueba = "the_reveal_shows_the_network_then_the_family_then_the_object_in_the_middle"
        Que = "al revelar un objeto su red y su familia quedan fuera del arbol (F18-15b)"
    },
    @{
        Nombre = "arbol-revela-sin-centrar"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = 'object - \(fit - 1\) / 2'
        Reemplazo = 'object'
        Paquete = "redes-app"
        Prueba = "the_reveal_shows_the_network_then_the_family_then_the_object_in_the_middle"
        Que = "un objeto lejos de su familia se revela en la ultima fila y no en el medio (F18-15b)"
    },
    @{
        Nombre = "libre-bajo-la-barra"
        Archivo = "crates/redes-app/src/view_room.rs"
        Patron = '\(GLASS_BAND, h - GLASS_BAND\)'
        Reemplazo = '(0.0, h)'
        Paquete = "redes-app"
        Prueba = "the_clear_area_leaves_out_the_bar_and_the_card"
        Que = "lo libre de la vista incluye la franja de la barra de vidrio (F18-16b)"
    },
    @{
        Nombre = "libre-bajo-la-tarjeta"
        Archivo = "crates/redes-app/src/view_room.rs"
        Patron = 'let right = CARD_BAND;'
        Reemplazo = 'let right = 0.0;'
        Paquete = "redes-app"
        Prueba = "the_clear_area_leaves_out_the_bar_and_the_card"
        Que = "lo libre de la vista incluye lo que tapa la tarjeta del inspector (F18-16b)"
    },
    @{
        Nombre = "revision-sin-mirar-mas-bajo"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'if again\.as_ref\(\)\.map\(\|a\| a\.0\) > best\.as_ref\(\)\.map\(\|b\| b\.0\) \{'
        Reemplazo = 'if false {'
        Paquete = "redes-app"
        Prueba = "a_framed_link_reads_as_a_tube_and_not_a_line"
        Que = "un tubo largo que la barra deja fino no se mira desde mas abajo (F18-16b)"
    },
    @{
        Nombre = "arbol-sin-ruta-fijada"
        Archivo = "crates/redes-app/src/network_tree.rs"
        Patron = 'self\.tree\.pinned = \(top > family_row\)'
        Reemplazo = 'self.tree.pinned = (top > usize::MAX)'
        Paquete = "redes-app"
        Prueba = "a_revealed_object_keeps_its_family_in_view"
        Que = "un objeto revelado lejos de su familia queda sin su red ni su familia a la vista (F18-15b)"
    },
    @{
        Nombre = "hallazgo-al-centro-del-lienzo"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'self\.cam = moved\(&base, step\);'
        Reemplazo = 'let _ = (&base, step);'
        Paquete = "redes-app"
        Prueba = "validar_y_navegar_a_un_hallazgo"
        Que = "el viaje a un hallazgo deja el anillo al centro del lienzo, bajo la barra (F18-16b)"
    },
    @{
        Nombre = "inspector-sin-hallazgo"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.children\(finding_of\(s, &l\.code\)\.map\(finding_card\)\)'
        Reemplazo = '.children(None::<El>)'
        Paquete = "redes-app"
        Prueba = "the_finding_is_a_card_on_top_of_the_inspector"
        Que = "la tarjeta del hallazgo no sale en el inspector del objeto que incumple (F18-17)"
    },
    @{
        Nombre = "inspector-sin-historial"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = '\.filter\(\|e\| is_about\(&e\.command, \|c\| c == code\)\)'
        Reemplazo = '.filter(|_| false)'
        Paquete = "redes-app"
        Prueba = "the_card_s_actions_go_to_the_journal_and_its_history"
        Que = "el historial del objeto no dice lo que la revision hizo con el (F18-17)"
    },
    @{
        Nombre = "inspector-pierde-atributos"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = 'right = attribute_rows\(api::inspector::node_attributes\(&s\.project, n\), right\);'
        Reemplazo = ''
        Paquete = "redes-app"
        Prueba = "the_card_keeps_everything_the_panel_showed"
        Que = "la tarjeta pierde los atributos que mostraba el panel (F18-17)"
    },
    @{
        Nombre = "perfil-no-sigue"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'if current\.is_some\(\) \{'
        Reemplazo = 'if true {'
        Paquete = "redes-app"
        Prueba = "the_profile_of_the_selection_is_always_under_the_view"
        Que = "el perfil no sigue a la seleccion (F18-18)"
    },
    @{
        Nombre = "perfil-clic-mudo"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = '\.on_press\(move \|s: &mut State\| s\.choose_search_result\(&code\)\)'
        Reemplazo = '.on_press(move |_: &mut State| { let _ = &code; })'
        Paquete = "redes-app"
        Prueba = "a_click_on_the_profile_selects"
        Que = "un clic en el perfil no selecciona (F18-18)"
    },
    @{
        Nombre = "perfil-sin-hallazgos"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'let failing = crate::network_tree::failing_codes\(s\);'
        Reemplazo = 'let failing = std::collections::HashSet::<String>::new();'
        Paquete = "redes-app"
        Prueba = "the_findings_are_marked_in_the_profile"
        Que = "el perfil no marca lo que la validacion encontro incumpliendo (F18-18)"
    },
    @{
        Nombre = "perfil-plegado-ocupa"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'if self\.folded \{ FOLDED_H \} else \{ OPEN_H \}'
        Reemplazo = 'OPEN_H'
        Paquete = "redes-app"
        Prueba = "the_profile_folds_and_the_view_grows"
        Que = "plegado, el perfil sigue ocupando su alto y la vista no crece (F18-18)"
    },
    @{
        Nombre = "inspector-observaciones-arriba"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.child\(review_buttons\(&n\.code, n\.estado\)\)'
        Reemplazo = '.child(review_buttons(&n.code, n.estado)).child(observaciones::panel(s, &n.code, &n.observaciones))'
        Paquete = "redes-app"
        Prueba = "the_geometry_comes_right_after_the_review_keys"
        Que = "las observaciones vuelven a ir antes de la geometria de la tarjeta (F18-17b)"
    },
    @{
        Nombre = "inspector-latitud-otra-fila"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = 'value_row\(&format!\("Latitud \(\{datum\}\)"\), format!\("\{lat:\.7\} °"\)\)'
        Reemplazo = 'kv(&format!("Latitud ({datum})"), format!("{lat:.7}°"))'
        Paquete = "redes-app"
        Prueba = "latitude_and_longitude_are_rows_like_the_others"
        Que = "la latitud vuelve a otra fila, sin la unidad aparte (F18-17c)"
    },
    @{
        Nombre = "perfil-exageracion-plegado"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = '\.and_then\(\|pf\| frame\(pf, &s\.hidden_surfaces, w\)\)'
        Reemplazo = '.filter(|_| !s.profile.folded).and_then(|pf| frame(pf, &s.hidden_surfaces, w))'
        Paquete = "redes-app"
        Prueba = "the_exaggeration_is_the_same_open_and_folded"
        Que = "plegado, el perfil dice otra exageracion que abierto (F18-18d)"
    },
    @{
        Nombre = "perfil-escala-al-final"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'text\(exaggeration_label\(exaggeration\)\)\s+\.key\(EXAGGERATION_KEY\)'
        Reemplazo = 'text(exaggeration_label(exaggeration)).truncate().w(0.0).key(EXAGGERATION_KEY)'
        Paquete = "redes-app"
        Prueba = "the_exaggeration_reads_whole_at_1280"
        Que = "a 1280 la exageracion vertical queda cortada y no se lee (F18-18d)"
    },
    @{
        Nombre = "perfil-seleccion-como-hallazgo"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'selected_pipe\(t, f, lk, d\);'
        Reemplazo = 'let _ = (t, f, lk);'
        Paquete = "redes-app"
        Prueba = "the_selected_pipe_reads_apart_from_the_findings"
        Que = "el tubo elegido del perfil no se distingue de los que incumplen (F18-18e)"
    },
    @{
        Nombre = "perfil-sin-tabla"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'crate::profile_table::drop_up\(s, kit, layer\),'
        Reemplazo = 'None,'
        Paquete = "redes-app"
        Prueba = "the_table_of_the_profile_drops_from_its_header"
        Que = "el perfil pierde la tabla de pozos y tramos (F18-18c)"
    },
    @{
        Nombre = "perfil-tabla-ancha"
        Archivo = "crates/redes-app/src/profile_table.rs"
        Patron = 'const TABLE_W: f32 = 300\.0;'
        Reemplazo = 'const TABLE_W: f32 = 470.0;'
        Paquete = "redes-app"
        Prueba = "the_table_of_the_profile_fits_inside_its_drop"
        Que = "la tabla del perfil se sale de su desplegable y tapa la tarjeta (F18-18c)"
    },
    @{
        Nombre = "perfil-tabla-sin-desplazar"
        Archivo = "crates/redes-app/src/profile_table.rs"
        Patron = '\.max_h\(TABLE_MAX_H\);'
        Reemplazo = ';'
        Paquete = "redes-app"
        Prueba = "the_table_of_the_profile_fits_inside_its_drop"
        Que = "las filas de la tabla del perfil bajan sobre el perfil en vez de desplazarse (F18-18c)"
    },
    @{
        Nombre = "linea-elegida-color-red"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if sel \{ SELECTED_PIPE \} else \{ colour \}'
        Reemplazo = 'colour'
        Paquete = "redes-core"
        Prueba = "a_distant_selected_pipe_is_a_line_in_the_selection_s_colour"
        Que = "de lejos, el tubo elegido va en el naranja de la red, como los que incumplen (F18-18e)"
    },
    @{
        Nombre = "arbol-captura-sin-revelar"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = 's\.reveal_selection_in_tree\(\);'
        Reemplazo = ''
        Paquete = "redes-app"
        Prueba = "a_capture_shows_the_revealed_row_on_its_first_frame"
        Que = "en una captura el arbol no llega a la fila revelada (F18-15c)"
    },
    @{
        Nombre = "validar-reencuadra"
        Archivo = "crates/redes-app/src/snapshot_scenes.rs"
        Patron = 'if s\.sel\.as_deref\(\) != Some\(code\.as_str\(\)\) \{'
        Reemplazo = 'if true {'
        Paquete = "redes-app"
        Prueba = "the_validar_scene_with_its_object_selected_keeps_the_ring_in_the_middle"
        Que = "--seleccion vuelve a mover la camara de la escena validar y el anillo sale del medio (F18-16c)"
    },
    @{
        Nombre = "validar-marco-fuera"
        Archivo = "crates/redes-app/src/review_view.rs"
        Patron = 'points\.extend\(corners\(wrapped\)\);'
        Reemplazo = 'let _ = wrapped;'
        Paquete = "redes-app"
        Prueba = "a_frame_bigger_than_the_baked_piece_stays_in_the_clear"
        Que = "la escena validar encuadra la pieza horneada y no el recuadro de la seleccion, que asoma bajo la barra de vidrio (F18-23b)"
    },
    @{
        Nombre = "hallazgo-sin-abrir-terreno"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'self\.open_the_ground_around_the_selection\(\);\s+self\.rebuild\(\);'
        Reemplazo = 'self.rebuild();'
        Paquete = "redes-app"
        Prueba = "going_to_a_finding_opens_the_ground_over_its_buried_pipe"
        Que = "ir a un hallazgo no abre el terreno alrededor y el tubo enterrado queda oculto bajo el anillo (F18-16e)"
    },
    @{
        Nombre = "luz-calida-lava-el-halo"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = '\.intensity\(if dark \{ 0\.6 \} else \{ 0\.3 \}'
        Reemplazo = '.intensity(if dark { 0.9 } else { 0.45 }'
        Paquete = "redes-app"
        Prueba = "the_middle_of_an_amber_halo_stays_amber_under_the_warm_light"
        Que = "la luz calida vuelve a lavar el centro del halo ambar a amarillo palido (F18-20b)"
    },
    @{
        Nombre = "cinta-abierta-en-ventana-baja"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'if !asked_open && window_h < ROOMY_WINDOW_H \{'
        Reemplazo = 'if false {'
        Paquete = "redes-app"
        Prueba = "the_ribbon_opens_folded_in_a_low_window"
        Que = "en una ventana baja la cinta abre desplegada y la vista queda pequena (F18-18b)"
    },
    @{
        Nombre = "tarjeta-sin-desplazar"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.key\(CARD_SCROLL_KEY\)\s+\.grow\(1\.0\)\s+\.min_h\(0\.0\)'
        Reemplazo = '.key(CARD_SCROLL_KEY)'
        Paquete = "redes-app"
        Prueba = "what_is_under_the_card_s_fold_scrolls_into_it"
        Que = "lo que queda bajo el pliegue de la tarjeta no se puede desplazar a la vista (F18-17b)"
    },
    @{
        Nombre = "luz-siempre-apagada"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = 'DetailSetting::Auto => class == DeviceClass::Discrete,'
        Reemplazo = 'DetailSetting::Auto => false,'
        Paquete = "redes-app"
        Prueba = "the_light_is_on_by_itself_only_on_a_dedicated_card"
        Que = "la luz del redisenio no se enciende sola en una tarjeta dedicada (F18-19)"
    },
    @{
        Nombre = "luz-sin-lampara"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = 'if let Some\(Lamp \{ at: \[x, y\], tone \}\) = lamp \{'
        Reemplazo = 'if let Some(Lamp { at: [x, y], tone }) = None::<Lamp> {'
        Paquete = "redes-app"
        Prueba = "a_cool_light_always_and_a_warm_one_over_the_selection_in_its_tone"
        Que = "no cuelga la luz calida sobre la seleccion (F18-20)"
    },
    @{
        Nombre = "luz-severo-como-seleccion"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = 'Tone::Severe => \[1\.0, 0\.34, 0\.28\]'
        Reemplazo = 'Tone::Severe => [1.0, 0.66, 0.36]'
        Paquete = "redes-app"
        Prueba = "a_cool_light_always_and_a_warm_one_over_the_selection_in_its_tone"
        Que = "un hallazgo grave no tine de rojo la luz (F18-20)"
    },
    @{
        Nombre = "luz-panel-por-cada-fila"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = 'out\.prims\.push\(panel_prim\(ins, scale\)\);\s+waiting_for_background = false;'
        Reemplazo = 'out.prims.push(panel_prim(ins, scale));'
        Paquete = "redes-app"
        Prueba = "each_marked_panel_casts_from_its_background_and_text_is_lit_apart"
        Que = "cada fila de un panel proyecta sombra, no solo su fondo (F18-19)"
    },
    @{
        Nombre = "luz-texto-sale-de-su-capa"
        Archivo = "crates/redes-app/src/lighting.rs"
        Patron = 'if is_glyph\(ins\) && depth == 0 \{'
        Reemplazo = 'if is_glyph(ins) {'
        Paquete = "redes-app"
        Prueba = "each_marked_panel_casts_from_its_background_and_text_is_lit_apart"
        Que = "el texto de una capa aislada sale de ella al iluminarlo (F18-19)"
    },
    @{
        Nombre = "luz-3d-codificado-en-hdr"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'srgb_blend\.unwrap_or_else\(\|\| target_needs_encoding\(format\)\)'
        Reemplazo = 'target_needs_encoding(format)'
        Paquete = "redes-app"
        Prueba = "the_3d_pass_writes_the_lit_frame_linear"
        Que = "el pase 3D escribe sRGB en el cuadro lineal de la luz y se ve lavado (F18-19)"
    },
    @{
        Nombre = "halo-tono-mas-leve"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = '\.map\(\|h\| h\.severidad\)\s+\.min\(\)'
        Reemplazo = '.map(|h| h.severidad).max()'
        Paquete = "redes-app"
        Prueba = "the_light_takes_the_gravest_finding_of_the_selected_object"
        Que = "el halo toma el hallazgo mas leve del objeto y no el mas grave (F18-20)"
    },
    @{
        Nombre = "halo-luz-en-la-esquina"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = 'at: \[\(r\[0\] \+ r\[2\] \* 0\.5\) \* scale'
        Reemplazo = 'at: [r[0] * scale'
        Paquete = "redes-app"
        Prueba = "the_selection_glows_on_the_view_and_the_light_hangs_over_it"
        Que = "la luz calida cuelga de la esquina del halo y no de su medio (F18-20)"
    },
    @{
        Nombre = "etiqueta-cruza-anillo"
        Archivo = "crates/redes-app/src/validacion.rs"
        Patron = 'if !crosses \{'
        Reemplazo = 'if true {'
        Paquete = "redes-app"
        Prueba = "a_label_on_the_ring_moves_off_it_sideways"
        Que = "la etiqueta del objeto anillado vuelve a cruzar el anillo (F18-16d)"
    },
    @{
        Nombre = "halo-tubo-largo-sin-anillo"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = 'ringed\s+\.and_then\(shown\)'
        Reemplazo = 'ringed.and_then(|_| None::<[f32; 2]>)'
        Paquete = "redes-app"
        Prueba = "a_long_pipe_glows_at_its_finding_s_ring"
        Que = "un tubo largo pierde su halo cuando su medio queda fuera de la vista de su hallazgo (F18-20)"
    },
    @{
        Nombre = "vidrio-con-otra-clave"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'format!\("vidrio-\{action_key\}"\)'
        Reemplazo = 'format!("cristal-{action_key}")'
        Paquete = "redes-app"
        Prueba = "every_versioned_walkthrough_finds_each_key_it_presses"
        Que = "las teclas de la barra de vidrio cambian de clave y los guiones de docs/demo ya no las encuentran (F18-25)"
    },
    @{
        Nombre = "guion-sin-comprobar-claves"
        Archivo = "crates/redes-app/src/versioned_scripts.rs"
        Patron = '\.ok_or_else\(\|\| format!\("no element with key \{key:\?\} on screen"\)\)'
        Reemplazo = '.or(Some((0.0, 0.0))).ok_or_else(String::new)'
        Paquete = "redes-app"
        Prueba = "a_key_that_is_not_on_screen_fails_the_replay"
        Que = "la reproduccion de los guiones pulsa en un rincon una clave que no esta en pantalla (F18-25)"
    },
    @{
        Nombre = "opcion-perfil-plegado-renombrada"
        Archivo = "crates/redes-app/src/profile_strip.rs"
        Patron = 'a == "--perfil-plegado"'
        Reemplazo = 'a == "--perfil-cerrado"'
        Paquete = "redes-app"
        Prueba = "the_guide_names_only_options_the_app_reads"
        Que = "la app deja de leer una opcion que docs/04 sigue nombrando (F18-25)"
    },
    @{
        Nombre = "glb-normales-ignoradas"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let normales = world_normals\(&doc, bin, atributos, &mundo\)\.unwrap_or_default\(\);'
        Reemplazo = 'let normales: Vec<Option<[f64; 3]>> = Vec::new();'
        Prueba = "the_baked_normals_are_read_not_recomputed"
        Que = "el lector del .glb vuelve a ignorar el NORMAL de la primitiva y lo redondo se ve en facetas (F20-07e)"
    },
    @{
        Nombre = "glb-normales-sin-inversa-traspuesta"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let \[c0, c1, c2\] = normal_matrix\(mundo\)\?;'
        Reemplazo = 'let _ = normal_matrix(mundo)?; let column = |c: usize| [mundo[c * 4], mundo[c * 4 + 1], mundo[c * 4 + 2]]; let [c0, c1, c2] = [column(0), column(1), column(2)];'
        Prueba = "a_scaled_mirrored_node_carries_normals_by_the_inverse_transpose"
        Que = "las normales cruzan el nodo con su matriz y no con la inversa traspuesta: una escala las tuerce (F20-07e)"
    },
    @{
        Nombre = "glb-normales-espejo-del-reves"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'Some\(cofactors\.map\(\|c\| c\.map\(\|v\| v \* det\.signum\(\)\)\)\)'
        Reemplazo = 'Some(cofactors)'
        Prueba = "a_scaled_mirrored_node_carries_normals_by_the_inverse_transpose"
        Que = "un nodo en espejo da la vuelta a las normales (F20-07e)"
    },
    @{
        Nombre = "normalizar-recalcula-normales"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'let normals = t\.corner_normals\(\);'
        Reemplazo = 'let normals = [crate::glb::normal_de(p); 3];'
        Prueba = "normalising_keeps_the_baked_normals"
        Que = "normalizar un .glb vuelve a cambiar sus normales por las de cara (F20-07e)"
    },
    @{
        Nombre = "prototipo-de-modelo-por-cara"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = '\.flat_map\(\|t\| t\.iter\(\)\.map\(\|v\| \(v\.pos, v\.normal, t\[0\]\.color\)\)\)'
        Reemplazo = '.flat_map(|t| t.iter().map(|v| (v.pos, t[0].normal, t[0].color)))'
        Prueba = "a_model_prototype_keeps_the_normal_of_each_corner"
        Que = "el pase 3D toma la normal de la primera esquina para todo el triangulo de un modelo (F20-07e)"
    },
    @{
        Nombre = "tubo-horneado-por-cara"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'for \(q, normal\) in pos\.into_iter\(\)\.zip\(t\.corner_normals\(\)\)'
        Reemplazo = 'for (q, normal) in pos.into_iter().zip([crate::glb::normal_de(pos); 3])'
        Prueba = "a_segment_keeps_the_normals_it_was_baked_with"
        Que = "el tramo de tubo horneado vuelve a una normal por cara (F20-07e)"
    },
    @{
        Nombre = "visor-glb-por-cara"
        Archivo = "crates/redes-app/src/modelos.rs"
        Patron = 'for \(q, normal\) in pos\.into_iter\(\)\.zip\(t\.corner_normals\(\)\)'
        Reemplazo = 'for (q, normal) in pos.into_iter().zip([[0.0f32, 0.0, 1.0]; 3])'
        Paquete = "redes-app"
        Prueba = "a_glb_mesh_keeps_the_normals_it_was_baked_with"
        Que = "el visor vuelve a ignorar las normales del .glb (F20-07e)"
    },
    @{
        Nombre = "r12-nombre-sin-acortar"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = 'if clean\.len\(\) <= MAX_NAME_CHARS \{'
        Reemplazo = 'if true {'
        Prueba = "a_long_name_drops_filler_words_then_trims_the_longest_ones"
        Que = "un nombre de capa de mas de 31 caracteres sale tal cual y AutoCAD no abre el DXF (F19-06, D94)"
    },
    @{
        Nombre = "r12-nombre-con-parentesis"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = 'if c\.is_ascii_uppercase\(\) \|\| c\.is_ascii_digit\(\) \|\| matches!\(c, ''\$'' \| ''-''\) \{'
        Reemplazo = "if c != ' ' {"
        Prueba = "accents_and_forbidden_characters_become_valid"
        Que = "un nombre de capa con parentesis o tildes, que R12 no admite (F19-06, D94)"
    },
    @{
        Nombre = "r12-nombres-que-chocan"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = 'while self\.owner\.get\(&name\)\.is_some_and\(\|w\| w != wanted\) \{'
        Reemplazo = 'while false {'
        Prueba = "two_wanted_names_never_share_a_short_one"
        Que = "dos capas distintas acortadas al mismo nombre: se funden en el CAD (F19-06, D94)"
    },
    @{
        Nombre = "r12-texto-utf8"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = "' '\.\.='~' => out\.push\(c\),"
        Reemplazo = "c if !c.is_control() => out.push(c),"
        Prueba = "a_visible_text_is_ascii_and_fits"
        Que = "un texto con tildes o m3 en UTF-8 bajo un DXF que declara ANSI_1252 (F19-06)"
    },
    @{
        Nombre = "r12-info-sin-trozos"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = 'if whole\.len\(\) <= MAX_TEXT_BYTES \{'
        Reemplazo = 'if true {'
        Prueba = "an_info_payload_comes_back_whole_from_its_pieces"
        Que = "una carga de REDES_INFO de mas de 255 bytes en una sola cadena R12 (F19-06)"
    },
    @{
        Nombre = "r12-info-trozo-perdido"
        Archivo = "crates/redes-core/src/export/r12.rs"
        Patron = 'let complete = parts\.len\(\) == count && '
        Reemplazo = 'let complete = true || '
        Prueba = "a_payload_with_a_piece_missing_is_left_out"
        Que = "la vuelta junta una carga a la que le falta un trozo y lee un objeto a medias (F19-06)"
    },
    @{
        Nombre = "importar-dxf-sin-juntar-trozos"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'crate::export::r12::read_info_lines\(&raw_info_texts\(pairs\)\)'
        Reemplazo = 'raw_info_texts(pairs)'
        Prueba = "the_demos_come_back_whole_from_an_r12_file"
        Que = "importar dxf no junta los trozos ni decodifica \U+XXXX: la vuelta pierde datos (F19-06)"
    },
    @{
        Nombre = "dxf-capa-sin-nombre-r12"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'let name = self\.names\.name\(wanted\);'
        Reemplazo = 'let name = wanted.to_string();'
        Prueba = "the_demos_come_back_whole_from_an_r12_file"
        Que = "el DXF de ida y vuelta escribe la capa de la familia sin pasarla a R12 (F19-06, D94)"
    },
    @{
        Nombre = "planta-capa-sin-nombre-r12"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'let name = self\.names\.name\(wanted\);'
        Reemplazo = 'let name = wanted.to_string();'
        Prueba = "layers_go_by_network_family_dn_and_state"
        Que = "la planta y los perfiles escriben capas de mas de 31 caracteres (F19-06, D94)"
    },
    @{
        Nombre = "escena-blender-cota-sin-restar"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'doc\.lower_heights\(l\.height_origin\(\)\);'
        Reemplazo = 'let _ = l;'
        Prueba = "the_scene_takes_away_a_declared_height_origin"
        Que = "la escena de Blender con la cota absoluta: miles de metros sobre el origen (F19-01c, D95)"
    },
    @{
        Nombre = "escena-blender-recorte-corto"
        Archivo = "crates/redes-core/src/blender_scene/local_view.rs"
        Patron = 'recorte_fin: round_to\(distance \+ VIEWPORT_CLIP_DIAGONALS \* diagonal, 1\.0\)\.ceil\(\),'
        Reemplazo = 'recorte_fin: 1000.0,'
        Prueba = "the_view_opens_on_the_network_and_clips_to_its_size"
        Que = "la vista del .blend recorta a 1000 m y no ve la red (F19-01c)"
    },
    @{
        Nombre = "escena-ifc-con-cota-local"
        Archivo = "crates/redes-core/src/blender_scene.rs"
        Patron = 'TerrainExtent::Whole => None,'
        Reemplazo = 'TerrainExtent::Whole => Some(LocalCoordinates::of(p, &frame)),'
        Prueba = "the_ifc_scene_keeps_absolute_heights"
        Que = "el IFC hereda el origen de cota de la escena de Blender (D95 no lo alcanza)"
    },
    @{
        Nombre = "exportar-blender-sin-origen-z"
        Archivo = "crates/redes-cli/src/exportar_blender.rs"
        Patron = 'json!\(\{ "e": l\.origen\[0\], "n": l\.origen\[1\], "z": l\.origen\[2\] \}\)'
        Reemplazo = 'json!({ "e": l.origen[0], "n": l.origen[1] })'
        Paquete = "redes-cli"
        Destino = "exportar_blender"
        Prueba = "a_dry_run_says_what_the_scene_holds_and_writes_nothing"
        Que = "el sobre de exportar blender calla el origen de cota de la escena (D95)"
    },
    @{
        Nombre = "carpeta-vacia-del-proyecto"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'current_as_dot\(path\.parent\(\)\.unwrap_or\(Path::new\(""\)\)\)'
        Reemplazo = 'path.parent().unwrap_or(Path::new(""))'
        Paquete = "redes-cli"
        Destino = "exportar_blender"
        Prueba = "a_bare_project_name_finds_its_library_in_the_current_folder"
        Que = "con -p cadena.redes la carpeta del proyecto queda vacía y exportar blender falla con E_IO_FALLO (F19-01d)"
    },
    @{
        Nombre = "rayos-x-seleccion-opaca"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let alpha = if opts\.rayos_x && \(buried \|\| selected\) \{'
        Reemplazo = 'let alpha = if opts.rayos_x && buried {'
        Prueba = "x_ray_makes_the_selected_object_translucent"
        Que = "con rayos X lo seleccionado sale opaco y no deja ver su interior (F18-24)"
    },
    @{
        Nombre = "modelo-con-caras-traseras"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'if look\.cull_back_faces && !faces_camera\(\[s0, s1, s2\]\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_model_face_turned_away_from_the_camera_is_not_painted"
        Que = "el pintor dibuja las caras traseras de un modelo y el muro sale en dientes de sierra (F18-24)"
    },
    @{
        Nombre = "cara-trasera-del-reves"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\(c\[0\] - a\[0\]\) \* \(b\[1\] - a\[1\]\) < 0\.0'
        Reemplazo = '(c[0] - a[0]) * (b[1] - a[1]) > 0.0'
        Prueba = "a_model_face_turned_away_from_the_camera_is_not_painted"
        Que = "el pintor descarta las caras que miran a la cámara y deja las traseras (F18-24)"
    },
    @{
        Nombre = "caras-traseras-bajo-corte"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'cull_back_faces: is_model && opts\.section\.is_none\(\),'
        Reemplazo = 'cull_back_faces: is_model,'
        Prueba = "a_model_face_turned_away_from_the_camera_is_not_painted"
        Que = "bajo un corte el pintor descarta las caras del fondo que llenan el corte (F18-24)"
    },
    @{
        Nombre = "implantacion-unidad-libre"
        Archivo = "crates/redes-core/src/implantation.rs"
        Patron = 'if unidad != spec\.unit \{'
        Reemplazo = 'if false {'
        Prueba = "an_implantation_key_in_feet_or_a_zero_slope_is_refused_naming_object_and_key"
        Destino = "ingesta"
        Que = "una cota de implantación en ft entra como si fuera en m (F23-01, D96)"
    },
    @{
        Nombre = "implantacion-talud-cero"
        Archivo = "crates/redes-core/src/implantation.rs"
        Patron = 'Admits::MoreThanZero if valor <= 0\.0 =>'
        Reemplazo = 'Admits::MoreThanZero if valor < 0.0 =>'
        Prueba = "an_implantation_key_in_feet_or_a_zero_slope_is_refused_naming_object_and_key"
        Destino = "ingesta"
        Que = "un talud 0 entra en el plan (F23-01, D96)"
    },
    @{
        Nombre = "implantacion-margen-negativo"
        Archivo = "crates/redes-core/src/implantation.rs"
        Patron = 'Admits::ZeroOrMore if valor < 0\.0 =>'
        Reemplazo = 'Admits::ZeroOrMore if valor < -1e9 =>'
        Prueba = "an_implantation_key_in_feet_or_a_zero_slope_is_refused_naming_object_and_key"
        Destino = "ingesta"
        Que = "un margen de implantación negativo entra en el plan (F23-01, D96)"
    },
    @{
        Nombre = "implantacion-en-tramo"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'let keep = !crate::implantation::is_implantation_key\(key\);'
        Reemplazo = 'let keep = true;'
        Prueba = "implantation_keys_on_a_link_are_dropped_with_a_warning"
        Destino = "ingesta"
        Que = "un tramo guarda la cota de implantación en vez de descartarla con aviso (F23-01, D96)"
    },
    @{
        Nombre = "catalogo-dato-sin-unidad"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'match obj\.get\("unidad"\)\.and_then\(Value::as_str\)\.map\(str::trim\) \{'
        Reemplazo = 'match Some(unit.key()) {'
        Destino = "catalogo"
        Prueba = "a_joint_or_flange_datum_without_unit_or_reference_is_e_fmt_campo_naming_row_and_key"
        Que = "un dato de brida o junta sin unidad no dice la fila ni la clave (F24-25a, D106)"
    },
    @{
        Nombre = "catalogo-dato-otra-unidad"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'Some\(u\) if u != unit\.key\(\) =>'
        Reemplazo = 'Some(u) if false =>'
        Destino = "catalogo"
        Prueba = "a_joint_or_flange_datum_without_unit_or_reference_is_e_fmt_campo_naming_row_and_key"
        Que = "un perno en pulgadas entra como si fuera en mm (F24-25a, D106)"
    },
    @{
        Nombre = "catalogo-dato-sin-referencia"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if is_absent\(obj\.get\("referencia"\)\) \{'
        Reemplazo = 'if false {'
        Destino = "catalogo"
        Prueba = "a_joint_or_flange_datum_without_unit_or_reference_is_e_fmt_campo_naming_row_and_key"
        Que = "un dato de brida sin referencia entra sin fuente (F24-25a, D112)"
    },
    @{
        Nombre = "catalogo-brida-conteo-entero"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '\} else if v\.unit == SourcedUnit::Units && v\.value\.fract\(\) != 0\.0 \{'
        Reemplazo = '} else if false {'
        Destino = "catalogo"
        Prueba = "incoherent_or_repeated_flange_rows_are_refused"
        Que = "aceptar 8,5 pernos por unión (F24-25a)"
    },
    @{
        Nombre = "catalogo-brida-duplicada"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = 'if let Some\(dup\) = duplicated_flange\(&catalogue\) \{'
        Reemplazo = 'if let Some(dup) = None::<&Flange> {'
        Destino = "catalogo"
        Prueba = "incoherent_or_repeated_flange_rows_are_refused"
        Que = "aceptar dos bridas con el mismo DN y taladrado: el conteo elegiría una en silencio (F24-25a)"
    },
    @{
        Nombre = "catalogo-brida-busca-tubos"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '\.filter\(move \|c\| c\.red == network && !c\.catalogo\.is_flange_table\(\)\)'
        Reemplazo = '.filter(move |c| c.red == network)'
        Destino = "catalogo"
        Prueba = "the_users_flange_standard_gives_dn_150_pn_10_eight_bolts_with_their_reference"
        Que = "un tubo toma la norma de bridas como si fuera el catálogo de su línea (F24-25a, D116)"
    },
    @{
        Nombre = "catalogo-brida-reemplaza-linea"
        Archivo = "crates/redes-core/src/catalogue.rs"
        Patron = '&& c\.catalogo\.is_flange_table\(\) == catalogue\.is_flange_table\(\)'
        Reemplazo = '&& true'
        Destino = "catalogo"
        Prueba = "the_users_flange_standard_gives_dn_150_pn_10_eight_bolts_with_their_reference"
        Que = "importar la norma de bridas borra el catálogo de la línea (F24-25a, D116)"
    },
    @{
        Nombre = "luz-piezas-plana"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'let lit = piece_light\(i\.col, i\.normal, u\.eye\.xyz - i\.world, u\.light\.xyz\);'
        Reemplazo = 'let lit = i.col;'
        Prueba = "the_pieces_are_lit_per_pixel_on_the_interpolated_normal"
        Paquete = "redes-app"
        Que = "las piezas salen con su color sin luz: arriba y abajo, brida y cuerpo iguales (F24-02)"
    },
    @{
        Nombre = "luz-piezas-sin-sol"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'albedo \* \(ambient \+ SUN \* n_l\)'
        Reemplazo = 'albedo * (ambient + SUN * 0.7)'
        Prueba = "the_pieces_are_lit_per_pixel_on_the_interpolated_normal"
        Paquete = "redes-app"
        Que = "el sol no depende de la normal: solo queda el hemisferio (F24-02)"
    },
    @{
        Nombre = "luz-piezas-sin-ojo"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'self\.eye = eye_before_exaggeration\(cam\);'
        Reemplazo = 'let _ = eye_before_exaggeration(cam);'
        Prueba = "the_pieces_are_lit_per_pixel_on_the_interpolated_normal"
        Paquete = "redes-app"
        Que = "el pase no sabe dónde está la cámara: las caras se voltean y se apagan (F24-02)"
    },
    @{
        Nombre = "tono-rodilla-baja"
        Archivo = "crates/redes-app/src/gpu3d.rs"
        Patron = 'const KNEE: f32 = 0\.6;'
        Reemplazo = 'const KNEE: f32 = 0.2;'
        Prueba = "the_gpu_pass_shows_the_colours_of_the_painter"
        Paquete = "redes-app"
        Que = "el tono comprime los colores medios y el terreno deja de verse como en el pintor (F24-02)"
    },
    @{
        Nombre = "elemento-sin-tope-triangulos"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if measured > cap \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_heavy_mesh_warns_by_its_level_and_is_still_valid"
        Que = "no avisar de una malla propia por encima del tope de su nivel (F25-01, D143)"
    },
    @{
        Nombre = "elemento-tope-nivel-0"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = '0 => 20_000,'
        Reemplazo = '0 => 60_000,'
        Prueba = "library_element::tests::a_heavy_mesh_warns_by_its_level_and_is_still_valid"
        Que = "dar a una pieza base el tope de un equipo (F25-01, D143)"
    },
    @{
        Nombre = "elemento-triangulos-sin-medir"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if measured != element\.triangles \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::the_triangles_declared_are_the_ones_measured"
        Que = "aceptar triangulos declarados distintos de los del modelo (F25-01)"
    },
    @{
        Nombre = "elemento-id-sin-carpeta"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if element\.id != format!\("\{family\}/\{name\}"\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::the_identity_is_the_folder"
        Que = "aceptar un id que no es el de la carpeta del elemento (F25-01)"
    },
    @{
        Nombre = "elemento-campo-ajeno"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = '!REQUIRED_FIELDS\.contains\(&k\.as_str\(\)\) && !OPTIONAL_FIELDS\.contains\(&k\.as_str\(\)\)'
        Reemplazo = 'false'
        Prueba = "library_element::tests::a_foreign_field_and_another_schema_are_refused"
        Que = "perder en silencio un campo ajeno al contrato del elemento (F25-01)"
    },
    @{
        Nombre = "elemento-conexion-fuera-de-caja"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'let outside = \(0\.\.3\)\.any\(\|i\| c\.pos\[i\] < lo\[i\] - t \|\| c\.pos\[i\] > hi\[i\] \+ t\);'
        Reemplazo = 'let outside = (0..3).any(|i| c.pos[i] < lo[i] - 100.0 * t || c.pos[i] > hi[i] + 100.0 * t);'
        Prueba = "library_element::tests::a_connection_outside_the_box_of_the_model_means_another_unit"
        Que = "aceptar una conexion a mas de 1 cm fuera de la caja del modelo (F25-01)"
    },
    @{
        Nombre = "elemento-eje-sin-comprobar"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = '\(length - 1\.0\)\.abs\(\) > AXIS_LENGTH_TOLERANCE'
        Reemplazo = 'false'
        Todas = $true
        Prueba = "library_element::tests::a_bad_connection_is_named"
        Que = "aceptar una conexion con eje no unitario (F25-01)"
    },
    @{
        Nombre = "elemento-ficha-dibujo-suma"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if source\.kind == DRAWING_SOURCE && sheet\.counted \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_sheet_without_source_or_drawn_and_counted_is_not_counted"
        Que = "dejar que una ficha de dibujo sume (F25-01, D112 b)"
    },
    @{
        Nombre = "elemento-pieza-base-con-componentes"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if element\.level == 0 && !element\.components\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::the_level_family_and_components_hold"
        Que = "aceptar una pieza base (nivel 0) armada con otros elementos (F25-01)"
    },
    @{
        Nombre = "elemento-parte-de-componente-no-declarada"
        Archivo = "crates/redes-core/src/user_piece.rs"
        Patron = 'let drawable: BTreeSet<&str> = not_counted\.union\(referenced\)\.copied\(\)\.collect\(\);'
        Reemplazo = 'let drawable: BTreeSet<&str> = not_counted.clone();'
        Prueba = "library_element::tests::every_drawn_object_is_declared_or_drawn_by_a_component"
        Que = "pedir despiece a un objeto que dibuja la parte de un componente (F25-01)"
    },
    @{
        Nombre = "biblioteca-proyecto-esquema-viejo"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'if b\.schema != PROJECT_LIBRARY_SCHEMA \{'
        Reemplazo = 'if !b.schema.starts_with("redes.biblioteca") {'
        Prueba = "biblioteca::tests::the_project_manifest_is_read_only_under_its_own_schema"
        Que = "leer como biblioteca del proyecto un manifiesto con el esquema de un elemento (F25-01, D135)"
    },
    @{
        Nombre = "elemento-cli-sin-archivo-ni-campo"
        Archivo = "crates/redes-cli/src/element_check.rs"
        Patron = '\.details\(json!\(\{ "archivo": file, "campo": e\.field \}\)\)'
        Reemplazo = ''
        Prueba = "each_missing_field_gives_its_code_with_the_file_and_the_field"
        Paquete = "redes-cli"
        Destino = "biblioteca_jerarquica"
        Que = "dar un error del elemento sin el archivo ni el campo (F25-01)"
    },
    @{
        Nombre = "elemento-ruta-con-puntos"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'if name\.split\(\[''/'', ''\\\\''\]\)\.any\(\|part\| part == \"\.\.\"\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_named_path_that_leaves_the_folder_is_refused_and_not_read"
        Que = "aceptar una ruta del manifiesto que sube con .. (F25-02)"
    },
    @{
        Nombre = "elemento-ruta-absoluta"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'if name\.starts_with\(\[''/'', ''\\\\''\]\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_named_path_that_leaves_the_folder_is_refused_and_not_read"
        Que = "aceptar una ruta absoluta en el manifiesto (F25-02)"
    },
    @{
        Nombre = "elemento-ruta-unc"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'if name\.starts_with\(\"\\\\\\\\\"\) \|\| name\.starts_with\(\"//\"\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_named_path_that_leaves_the_folder_is_refused_and_not_read"
        Que = "no distinguir una ruta UNC en el manifiesto (F25-02)"
    },
    @{
        Nombre = "elemento-ruta-unidad"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'if name\.contains\('':''\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_named_path_that_leaves_the_folder_is_refused_and_not_read"
        Que = "aceptar una ruta con unidad o flujo alterno (F25-02)"
    },
    @{
        Nombre = "elemento-enlace-en-la-carpeta"
        Archivo = "crates/redes-core/src/library_element/folder.rs"
        Patron = 'if !file\.resolved\.as_ref\(\)\.is_some_and\(\|r\| r\.starts_with\(&root\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::a_link_that_leads_out_of_the_folder_is_refused_and_not_read"
        Que = "aceptar en la carpeta un enlace que lleva fuera (F25-02)"
    },
    @{
        Nombre = "elemento-enlace-nombrado"
        Archivo = "crates/redes-core/src/library_element/folder.rs"
        Patron = '&& !real\.starts_with\(&self\.root\)'
        Reemplazo = '&& false'
        Prueba = "library_element::tests::a_link_that_leads_out_of_the_folder_is_refused_and_not_read"
        Que = "leer el modelo por un enlace que sale de la carpeta (F25-02)"
    },
    @{
        Nombre = "elemento-guion-fuera-de-fuente"
        Archivo = "crates/redes-core/src/library_element/folder.rs"
        Patron = '\|\| \(in_source && SOURCE_EXTENSIONS\.contains\(&extension\.as_str\(\)\)\)'
        Reemplazo = '|| SOURCE_EXTENSIONS.contains(&extension.as_str())'
        Prueba = "library_element::tests::only_data_files_are_admitted_and_sources_only_in_their_folder"
        Que = "admitir un .py fuera de fuente/ (F25-02)"
    },
    @{
        Nombre = "elemento-tope-de-lectura"
        Archivo = "crates/redes-core/src/library_element/folder.rs"
        Patron = 'if bytes\.len\(\) as u64 > cap \{'
        Reemplazo = 'if bytes.len() as u64 >= cap {'
        Prueba = "library_element::tests::the_manifest_is_not_read_past_its_cap"
        Que = "rechazar un manifiesto que llega justo al tope (F25-02)"
    },
    @{
        Nombre = "elemento-tope-de-carpeta"
        Archivo = "crates/redes-core/src/library_element/folder.rs"
        Patron = 'if total > MAX_FOLDER_BYTES \{'
        Reemplazo = 'if total > MAX_FOLDER_BYTES + 1 {'
        Prueba = "library_element::tests::the_folder_is_not_taken_past_its_cap"
        Que = "aceptar una carpeta que pasa de 256 MB (F25-02)"
    },
    @{
        Nombre = "glb-triangulos-sin-tope"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'budget\.measure_triangles\(indices\.len\(\) / 3\)\?;'
        Reemplazo = ''
        Prueba = "library_element::tests::a_glb_that_repeats_a_mesh_stops_at_its_read_limits"
        Que = "medir sin tope un .glb que repite una malla (F25-02)"
    },
    @{
        Nombre = "glb-accesores-sin-tope"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'budget\.read_accessor\(doc, bin, position\)\?;'
        Reemplazo = ''
        Prueba = "library_element::tests::a_glb_that_rereads_an_accessor_without_triangles_stops_at_its_bytes"
        Que = "releer sin tope un accesor grande (F25-02)"
    },
    @{
        Nombre = "glb-vertices-infinitos"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'if \[p, q, r\]\.iter\(\)\.flatten\(\)\.any\(\|v\| !v\.is_finite\(\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_element::tests::vertices_a_huge_matrix_throws_to_infinity_are_not_measured"
        Que = "medir vertices que una matriz enorme lleva al infinito (F25-02)"
    },
    @{
        Nombre = "glb-soldador-desborda"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'cx\.saturating_add\(dx\),'
        Reemplazo = 'cx + dx,'
        Prueba = "library_element::tests::vertices_far_beyond_any_site_do_not_overflow_the_welder"
        Que = "desbordar el soldador con vertices a 1e30 m (F25-02)"
    },
    @{
        Nombre = "capas-sombra-cercana"
        Archivo = "crates/redes-core/src/library_layers.rs"
        Patron = '\.filter\(\|l\| l\.layer < layer\)'
        Reemplazo = '.filter(|l| l.layer != layer)'
        Prueba = "library_layers::tests::the_user_shadows_the_official_and_says_so"
        Que = "dar por sombreada una capa por otra mas lejana (F25-03, D130)"
    },
    @{
        Nombre = "capas-orden-de-cercania"
        Archivo = "crates/redes-core/src/library_ref.rs"
        Patron = 'pub const BY_CLOSENESS: \[Layer; 3\] = \[Layer::User, Layer::Company, Layer::Official\];'
        Reemplazo = 'pub const BY_CLOSENESS: [Layer; 3] = [Layer::Official, Layer::Company, Layer::User];'
        Prueba = "library_layers::tests::the_user_shadows_the_official_and_says_so"
        Que = "dar a la oficial sobre la del usuario (F25-03, D130)"
    },
    @{
        Nombre = "capas-apagar-oficial"
        Archivo = "crates/redes-core/src/library_layers.rs"
        Patron = 'official: None,'
        Reemplazo = 'official: self.official.clone(),'
        Prueba = "library_layers::tests::a_layer_turned_off_takes_no_part"
        Que = "dejar encendida la oficial con --sin-oficial (F25-03, D142)"
    },
    @{
        Nombre = "version-sin-ceros"
        Archivo = "crates/redes-core/src/library_ref.rs"
        Patron = 'let leading_zero = text\.len\(\) > 1 && text\.starts_with\(''0''\);'
        Reemplazo = 'let leading_zero = false;'
        Prueba = "library_layers::tests::versions_are_major_minor_compared_as_numbers"
        Que = "leer 01.0 como la version 1.0 (F25-03, D140)"
    },
    @{
        Nombre = "version-mayor-la-mas-alta"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = '\.next_back\(\)'
        Reemplazo = '.next()'
        Prueba = "library_layers::tests::an_exact_version_is_exact_and_a_major_takes_its_highest_minor"
        Que = "dar la menor mas baja de una mayor (F25-03, D140)"
    },
    @{
        Nombre = "indice-huella-al-usar"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'if actual == entry\.fingerprint \{'
        Reemplazo = 'if true {'
        Prueba = "library_layers::tests::a_manifest_edited_under_its_index_is_caught_when_used"
        Que = "no ver un manifiesto editado bajo un indice al dia (F25-03)"
    },
    @{
        Nombre = "indice-cuadra-con-carpetas"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'if &named == folders \{'
        Reemplazo = 'if true {'
        Prueba = "library_layers::tests::a_stale_index_warns_and_gives_the_same_answer"
        Que = "fiarse de un indice que no cuadra con las carpetas (F25-03)"
    },
    @{
        Nombre = "indice-ruta-de-su-carpeta"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'Some\(key\) if entry\.path == expected =>'
        Reemplazo = 'Some(key) =>'
        Prueba = "library_layers::tests::an_index_that_names_a_folder_out_of_its_place_is_not_trusted"
        Que = "fiarse de un indice cuya ruta no es la de su carpeta (F25-03)"
    },
    @{
        Nombre = "indice-en-orden"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'key\(a\)\.cmp\(&key\(b\)\)'
        Reemplazo = 'std::cmp::Ordering::Equal'
        Prueba = "library_layers::tests::the_index_is_written_in_order_and_says_its_schema"
        Que = "escribir el indice en el orden en que llega (F25-03)"
    },
    @{
        Nombre = "importar-valida-antes"
        Archivo = "crates/redes-core/src/library_layers/import.rs"
        Patron = '\.filter\(\|_\| imported\.check\.errors\.is_empty\(\)\)'
        Reemplazo = ''
        Prueba = "library_layers::tests::a_refused_element_leaves_the_layer_as_it_was"
        Que = "copiar a la capa un elemento rechazado (F25-03)"
    },
    @{
        Nombre = "importar-version-publicada"
        Archivo = "crates/redes-core/src/library_layers/import.rs"
        Patron = '\.is_none_or\(\|there\| &there != bytes\)'
        Reemplazo = '.is_none_or(|_| false)'
        Prueba = "library_layers::tests::a_published_version_is_never_touched"
        Que = "pisar una version publicada con otro contenido (F25-03, D140)"
    },
    @{
        Nombre = "importar-manifiesto-al-final"
        Archivo = "crates/redes-core/src/library_layers/import.rs"
        Patron = 'files\.sort_by_key\(\|\(relative, _\)\| relative\.as_path\(\) == Path::new\(MANIFEST_FILE\)\);'
        Reemplazo = ''
        Prueba = "library_layers::tests::importing_copies_a_valid_element_and_indexes_it"
        Que = "copiar el elemento.json antes que su modelo (F25-03)"
    },
    @{
        Nombre = "ensamble-ciclo"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if let Some\(start\) = path\.iter\(\)\.position\(\|above\| above == key\) \{'
        Reemplazo = 'if let Some(start) = None::<usize> {'
        Prueba = "library_assembly::tests::a_cycle_is_refused_naming_its_elements"
        Que = "no ver un ciclo en el arbol de un ensamble (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-nivel-mayor"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if level > manifest\.level \{'
        Reemplazo = 'if level > manifest.level.saturating_add(1) {'
        Prueba = "library_assembly::tests::a_component_of_a_higher_level_is_a_reference_error"
        Que = "admitir un componente de nivel mayor que su padre (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-nivel-igual"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if level > manifest\.level \{'
        Reemplazo = 'if level >= manifest.level {'
        Prueba = "library_assembly::tests::a_component_of_the_same_level_is_admitted"
        Que = "rechazar un componente del mismo nivel, una bomba con su motor (F25-04)"
    },
    @{
        Nombre = "ensamble-profundidad-al-entrar"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if path\.len\(\) > MAX_ASSEMBLY_DEPTH \{'
        Reemplazo = 'if path.len() > MAX_ASSEMBLY_DEPTH + 1 {'
        Prueba = "library_assembly::tests::more_than_six_levels_of_references_is_too_large"
        Que = "bajar un nivel de mas antes de cortar una cadena honda (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-profundidad-donde-cuelga"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if path\.len\(\) \+ height > MAX_ASSEMBLY_DEPTH \{'
        Reemplazo = 'if height > MAX_ASSEMBLY_DEPTH {'
        Prueba = "library_assembly::tests::an_element_read_below_is_measured_again_where_it_hangs"
        Que = "no medir de nuevo un elemento ya leido donde cuelga (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-instancias-multiplican"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'component\.quantity\.saturating_mul\(each\)'
        Reemplazo = 'component.quantity'
        Prueba = "library_assembly::tests::more_than_a_million_resolved_instances_is_too_large"
        Que = "no multiplicar las instancias por la cantidad del padre (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-tope-instancias"
        Archivo = "crates/redes-core/src/library_assembly/graph.rs"
        Patron = 'if instances_below > MAX_RESOLVED_INSTANCES \{'
        Reemplazo = 'if instances_below >= MAX_RESOLVED_INSTANCES {'
        Prueba = "library_assembly::tests::more_than_a_million_resolved_instances_is_too_large"
        Que = "rechazar un ensamble de justo 10^6 instancias (F25-04, D129)"
    },
    @{
        Nombre = "ensamble-parametro-paso"
        Archivo = "crates/redes-core/src/library_assembly.rs"
        Patron = 'if x < min \|\| x > max \|\| !on_step \{'
        Reemplazo = 'if x < min || x > max {'
        Prueba = "library_assembly::tests::a_parameter_out_of_its_values_or_range_is_a_reference_error"
        Que = "admitir un parametro fuera del paso de su rango (F25-04)"
    },
    @{
        Nombre = "ensamble-parametros-del-componente"
        Archivo = "crates/redes-core/src/library_assembly.rs"
        Patron = 'parameter_problems\(child, &component\.parameters\)'
        Reemplazo = 'parameter_problems(child, &Parameters::new())'
        Prueba = "library_assembly::tests::a_parameter_out_of_its_values_or_range_is_a_reference_error"
        Que = "no comprobar los parametros que pide un componente (F25-04)"
    },
    @{
        Nombre = "ensamble-orden-de-giros"
        Archivo = "crates/redes-core/src/library_assembly/transform.rs"
        Patron = 'rotation: multiply\(self\.rotation, local\.rotation\),'
        Reemplazo = 'rotation: multiply(local.rotation, self.rotation),'
        Prueba = "library_assembly::tests::composing_turns_and_moves_in_order"
        Que = "componer los giros en el orden contrario (F25-04)"
    },
    @{
        Nombre = "ensamble-subpieza-corrida"
        Archivo = "crates/redes-core/src/library_assembly.rs"
        Patron = '\*running \+= 1;'
        Reemplazo = '*running = j + 1;'
        Prueba = "library_assembly::tests::a_room_with_two_valves_and_sixteen_bolts_resolves_the_same_twice"
        Que = "reiniciar el indice de la subpieza en cada componente (F25-04, D114)"
    },
    @{
        Nombre = "ensamble-cantidad-instancias"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'if drawn > 0 && drawn != c\.quantity \{'
        Reemplazo = 'if drawn > c.quantity {'
        Prueba = "library_element::tests::components_and_joins_are_checked_as_far_as_the_manifest_tells"
        Que = "admitir menos instancias que la cantidad de un componente (F25-04)"
    },
    @{
        Nombre = "ensamble-union-parte-repetida"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'match \(named\.next\(\), named\.next\(\)\) \{'
        Reemplazo = 'match (named.next(), None::<(usize, &ComponentRef)>) {'
        Prueba = "library_element::tests::components_and_joins_are_checked_as_far_as_the_manifest_tells"
        Que = "unir una parte que nombran dos componentes (F25-04)"
    },
    @{
        Nombre = "oficial-receta-fuera-de-fuente"
        Archivo = "crates/redes-core/src/library_layers/recipes.rs"
        Patron = 'folder\.to_str\(\) == Some\(SOURCE_FOLDER\)'
        Reemplazo = 'folder.to_str().is_some()'
        Prueba = "library_layers::tests::only_a_contract_right_in_the_source_folder_is_a_recipe"
        Que = "publicar como receta un contrato fuera de fuente/ (F25-12)"
    },
    @{
        Nombre = "oficial-receta-version-baja"
        Archivo = "crates/redes-core/src/library_layers/recipes.rs"
        Patron = 'highest\.insert\(entry\.id\.as_str\(\), entry\);'
        Reemplazo = 'highest.entry(entry.id.as_str()).or_insert(entry);'
        Prueba = "library_layers::tests::a_layer_publishes_the_recipe_of_each_elements_highest_version"
        Que = "tomar la receta de la version mas baja de un elemento (F25-12)"
    },
    @{
        Nombre = "receta-corre-sin-su-contrato"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = '&self\.contract_bytes\[\.\.\],'
        Reemplazo = '&self.script_bytes[..],'
        Prueba = "bake::tests::a_recipe_runs_from_the_very_files_its_key_is_taken_from"
        Que = "dar a Blender otro contrato que el de la clave, que redes_bake.py lee (F25-12)"
    },
    @{
        Nombre = "pasamuro-no-admitido"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = '"soldada", "pasamuro"\]'
        Reemplazo = '"soldada"]'
        Prueba = "library_element::tests::a_pipe_through_a_wall_is_a_joint_of_its_own"
        Que = "rechazar la union de un tubo que atraviesa un muro de obra civil (F25-12)"
    },
    @{
        Nombre = "hornear-sin-capa-oficial"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = '\.or_else\(\|\| official\.get\(name\)\.filter\(\|c\| c\.is_file\(\)\)\.cloned\(\)\)'
        Reemplazo = '.or_else(|| None)'
        Prueba = "a_recipe_named_by_its_name_comes_from_the_official_layer_with_the_same_key"
        Paquete = "redes-cli"
        Destino = "biblioteca_oficial"
        Que = "no buscar la receta en la capa oficial (F25-12)"
    },
    @{
        Nombre = "estricto-no-falla"
        Archivo = "crates/redes-cli/src/element_check.rs"
        Patron = 'let first = warned\.first\(\)\?;'
        Reemplazo = 'let first = warned.first().filter(|_| false)?;'
        Prueba = "strict_turns_a_warning_into_a_failure_and_indexes_nothing"
        Paquete = "redes-cli"
        Destino = "biblioteca_oficial"
        Que = "dejar pasar los avisos con --estricto (F25-12)"
    },
    @{
        Nombre = "estricto-indexa-igual"
        Archivo = "crates/redes-cli/src/layers.rs"
        Patron = 'if index && !refused \{'
        Reemplazo = 'if index && !check.has_errors() {'
        Prueba = "strict_turns_a_warning_into_a_failure_and_indexes_nothing"
        Paquete = "redes-cli"
        Destino = "biblioteca_oficial"
        Que = "escribir el indice de una capa que --estricto rechaza (F25-12)"
    },
    @{
        Nombre = "suelto-sin-licencia"
        Archivo = "crates/redes-cli/src/loose_element.rs"
        Patron = 'let Some\(licence\) = piece\.licence\.filter\(\|l\| !l\.trim\(\)\.is_empty\(\)\) else \{'
        Reemplazo = 'let Some(licence) = piece.licence.or(Some("")) else {'
        Prueba = "a_loose_glb_imported_into_a_layer_becomes_an_element_of_it"
        Paquete = "redes-cli"
        Destino = "biblioteca_oficial"
        Que = "importar un .glb suelto a una capa sin pedir su licencia (F25-12, D141)"
    },
    @{
        Nombre = "suelto-triangulos-sin-medir"
        Archivo = "crates/redes-cli/src/loose_element.rs"
        Patron = 'manifest\.insert\("triangulos"\.into\(\), json!\(measured\.unwrap_or\(0\)\)\);'
        Reemplazo = ''
        Prueba = "a_loose_glb_imported_into_a_layer_becomes_an_element_of_it"
        Paquete = "redes-cli"
        Destino = "biblioteca_oficial"
        Que = "escribir el elemento de un .glb suelto sin sus triangulos medidos (F25-12)"
    },
    @{
        Nombre = "suelto-identidad-con-guiones-dobles"
        Archivo = "crates/redes-cli/src/loose_element.rs"
        Patron = '\} else if !out\.is_empty\(\) && !out\.ends_with\(''-''\) \{'
        Reemplazo = '} else {'
        Prueba = "an_identity_part_is_lowercase_letters_digits_and_single_dashes"
        Paquete = "redes-cli"
        Que = "dar una identidad con guiones dobles o al principio a un .glb suelto (F25-12)"
    },
    @{
        Nombre = "elemento-giro-contra-flujo"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'name\.contains\(\"salida\"\)'
        Reemplazo = 'name.contains("entrada")'
        Prueba = "library_placement::tests::the_valve_turns_to_its_pipes_and_each_pipe_meets_its_mouth"
        Que = "girar la valvula al reves, el agua entrando por la salida (F25-05)"
    },
    @{
        Nombre = "elemento-dn-cualquiera"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = '\(Some\(a\), Some\(b\)\) => a == b,'
        Reemplazo = '(Some(_), Some(_)) => true,'
        Prueba = "library_placement::tests::a_pipe_of_another_dn_meets_no_connection_and_a_mouth_stays_free"
        Que = "unir un tubo a una conexion de otro DN (F25-05)"
    },
    @{
        Nombre = "elemento-apoyo-signo"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = '\|support\| node\.z_invert - support\[2\]'
        Reemplazo = '|support| node.z_invert + support[2]'
        Prueba = "library_placement::tests::ca02_without_met_pipes_the_support_goes_to_the_invert_and_names_its_anchor"
        Que = "subir el elemento en vez de apoyarlo en la solera (F25-05, CA-02 de VR-01)"
    },
    @{
        Nombre = "elemento-apoyo-manda"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'if on_axes\.is_empty\(\) \{'
        Reemplazo = 'if on_axes.is_empty() || by_support.is_some() {'
        Prueba = "library_placement::tests::ca01_met_pipes_put_the_mouths_on_their_axis_and_the_support_is_only_told"
        Que = "el apoyo vuelve a mandar aunque haya tubos emparejados: la valvula 0,50 m bajo el eje (VR-01, D149)"
    },
    @{
        Nombre = "elemento-apoyo-manda-escena"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'if on_axes\.is_empty\(\) \{'
        Reemplazo = 'if on_axes.is_empty() || by_support.is_some() {'
        Prueba = "ca05_tb111_and_tb112_enter_the_flanges_of_the_pinned_valve"
        Paquete = "redes-cli"
        Destino = "vista_de_cerca"
        Que = "el apoyo vuelve a mandar: TB-111 y TB-112 no entran por las bridas de VL-111 fijada (VR-01, CA-05)"
    },
    @{
        Nombre = "elemento-bocas-sin-z"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'let origin = axis - mouths\[c\]\.connection\.pos\[2\];'
        Reemplazo = 'let origin = axis;'
        Prueba = "library_placement::tests::ca01_met_pipes_put_the_mouths_on_their_axis_and_the_support_is_only_told"
        Que = "poner el origen en el eje en vez de las bocas (VR-01, D149)"
    },
    @{
        Nombre = "elemento-un-solo-tubo"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'let base_m = on_axes\.iter\(\)\.map\(\|\(h, _\)\| h\)\.sum::<f64>\(\) / on_axes\.len\(\) as f64;'
        Reemplazo = 'let base_m = on_axes[0].0;'
        Prueba = "library_placement::tests::mouths_on_different_axes_sit_on_the_average_and_a_pipe_without_height_is_left_out"
        Que = "colocar por un solo tubo en vez del promedio de sus bocas (VR-01, D149)"
    },
    @{
        Nombre = "elemento-boca-sin-cota"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'origin\.is_finite\(\)\.then_some'
        Reemplazo = 'true.then_some'
        Prueba = "library_placement::tests::mouths_on_different_axes_sit_on_the_average_and_a_pipe_without_height_is_left_out"
        Que = "promediar una boca sin cota: el elemento sale NaN (VR-01, FIA)"
    },
    @{
        Nombre = "elemento-diferencia-apoyo-signo"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = '\|on_support\| on_support - base_m'
        Reemplazo = '|on_support| base_m - on_support'
        Prueba = "library_placement::tests::ca01_met_pipes_put_the_mouths_on_their_axis_and_the_support_is_only_told"
        Que = "dar la diferencia con el apoyo al reves (VR-01, D149)"
    },
    @{
        Nombre = "elemento-apoyo-umbral-mayor-igual"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = '\.filter\(\|offset\| offset\.abs\(\) > rules\.elemento_apoyo_tolerancia_m\)'
        Reemplazo = '.filter(|offset| offset.abs() >= rules.elemento_apoyo_tolerancia_m)'
        Prueba = "validar::element::tests::ca03_the_threshold_is_the_users_and_names_its_file"
        Que = "marcar la discrepancia del apoyo cuando iguala el umbral (VR-01, CA-03, D-1 a)"
    },
    @{
        Nombre = "elemento-apoyo-umbral-cero"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = '\.filter\(\|offset\| offset\.abs\(\) > rules\.elemento_apoyo_tolerancia_m\)'
        Reemplazo = '.filter(|offset| offset.abs() > 0.0)'
        Prueba = "validar::element::tests::ca03_the_threshold_is_the_users_and_names_its_file"
        Que = "comparar con 0 en vez del umbral del usuario (VR-01, CA-03, D6)"
    },
    @{
        Nombre = "elemento-apoyo-umbral-cero-cli"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = '\.filter\(\|offset\| offset\.abs\(\) > rules\.elemento_apoyo_tolerancia_m\)'
        Reemplazo = '.filter(|offset| offset.abs() > 0.0)'
        Prueba = "ca03_validar_tells_the_support_off_the_axis_of_vl111_and_corrects_nothing"
        Paquete = "redes-cli"
        Destino = "vista_de_cerca"
        Que = "redes validar ignora el umbral de --reglas para elemento_apoyo (VR-01, CA-03)"
    },
    @{
        Nombre = "elemento-apoyo-medido-con-signo"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = 'h\.medido = Some\(offset\.abs\(\)\);'
        Reemplazo = 'h.medido = Some(offset);'
        Prueba = "validar::element::tests::ca03_a_support_off_the_axis_is_a_warning_with_its_threshold_and_source"
        Que = "dar el medido de elemento_apoyo con signo y no como distancia (VR-01, CA-03)"
    },
    @{
        Nombre = "elemento-apoyo-sin-fuente-de-umbral"
        Archivo = "crates/redes-core/src/validar/threshold_source.rs"
        Patron = 'SUPPORT => vec!\[SUPPORT_TOLERANCE\.into\(\)\],'
        Reemplazo = 'SUPPORT => Vec::new(),'
        Prueba = "validar::element::tests::ca03_the_threshold_is_the_users_and_names_its_file"
        Que = "el hallazgo de elemento_apoyo no nombra el archivo de su umbral (VR-01, ING, D28)"
    },
    @{
        Nombre = "elemento-notas-de-respaldo"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = '(pub fn drawing_notes\(p: &Project, n: &Node, rules: &ReglasValidacion\) -> Vec<String> \{)'
        Reemplazo = '$1 if !rules.sources.is_empty() || rules.elemento_apoyo_tolerancia_m >= 0.0 { return fallback_drawing_notes(p, n); }'
        Prueba = "validar::element::tests::ca04_the_notes_of_a_pinned_element_say_how_it_sits_and_its_discrepancy"
        Que = "las notas de un elemento fijado son las de la pieza de respaldo (VR-01, CA-04)"
    },
    @{
        Nombre = "inspector-notas-de-respaldo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'redes_core::api::escena::drawing_notes\(p, n, &rules\)'
        Reemplazo = 'redes_core::api::escena::fallback_drawing_notes(p, n)'
        Prueba = "ca04_the_card_of_a_pinned_valve_says_how_it_sits_and_the_fallback_stays"
        Paquete = "redes-app"
        Que = "el inspector muestra las notas de respaldo para un elemento fijado (VR-01, CA-04)"
    },
    @{
        Nombre = "elemento-sin-malla"
        Archivo = "crates/redes-core/src/library_placement.rs"
        Patron = 'Some\(\(reference, pinned\)\) if pinned\.drawn_model\(\)\.is_some\(\) => \{'
        Reemplazo = 'Some((reference, _pinned)) => {'
        Prueba = "library_placement::tests::only_a_pinned_element_with_a_model_is_drawn_and_its_piece_is_shared"
        Que = "dibujar un elemento sin malla en vez de su respaldo (F25-05)"
    },
    @{
        Nombre = "elemento-version-mayor"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'if matches!\(reference\.version, VersionRequest::Major\(_\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_pin::tests::a_parameter_out_of_range_a_major_version_or_no_layers_keep_the_fallback"
        Que = "fijar una version @MAYOR del plan (F25-05)"
    },
    @{
        Nombre = "elemento-sin-validar"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'refuse_unchecked\(sources, used\)\?;'
        Reemplazo = 'let _ = refuse_unchecked(sources, used);'
        Prueba = "library_pin::tests::an_element_that_does_not_pass_its_check_is_not_pinned"
        Que = "fijar un elemento que no pasa biblioteca validar (F25-05)"
    },
    @{
        Nombre = "elemento-copia-al-guardar"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Some\(from\) if from\.as_path\(\) != folder => \{'
        Reemplazo = 'Some(from) if false => {'
        Prueba = "library_pin::tests::the_save_writes_the_copies_and_the_project_opens_and_saves_elsewhere_without_layers"
        Que = "guardar en otra carpeta sin llevar las copias de los elementos (F25-05)"
    },
    @{
        Nombre = "elemento-parametro-igual"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = '\(!same\)\.then\('
        Reemplazo = '(same).then('
        Prueba = "library_pin::tests::validar_tells_a_missing_element_a_free_connection_and_a_clashing_parameter"
        Que = "no ver un parametro del elemento que contradice al nodo (F25-05)"
    },
    @{
        Nombre = "fijar-familia-del-nodo"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = '&& own != family'
        Reemplazo = '&& false'
        Prueba = "library_pin::tests::ca07_"
        Que = "fijar un elemento en un nodo de otra familia (F25-06)"
    },
    @{
        Nombre = "fijar-familia-con-capas"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'of_the_family\(root\.manifest\.redes_family\.as_deref\(\), uses\)\?;'
        Reemplazo = 'of_the_family(None, uses)?;'
        Prueba = "library_pin::tests::ca07_"
        Que = "no comprobar la familia del elemento que dan las capas (F25-06)"
    },
    @{
        Nombre = "fijar-familia-sin-capas"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'of_the_family\(kept\.redes_family\.as_deref\(\), uses\)\?;'
        Reemplazo = 'of_the_family(None, uses)?;'
        Prueba = "library_pin::tests::ca07_an_element_of_another_family_names_both_families"
        Que = "no comprobar sin capas la familia del elemento ya fijado (F25-06)"
    },
    @{
        Nombre = "fijar-parametros-de-cada-nodo"
        Archivo = "crates/redes-core/src/library_assembly.rs"
        Patron = 'for \(i, parameters\) in uses\.iter\(\)\.enumerate\(\) \{'
        Reemplazo = 'for (i, parameters) in uses.iter().take(1).enumerate() {'
        Prueba = "library_pin::tests::three_nodes_with_their_own_parameters"
        Que = "comprobar solo los parametros del primer nodo (F25-06)"
    },
    @{
        Nombre = "fijar-sin-capas-lo-no-fijado"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'return match \(reference\.layer, p\.elementos\.get\(&full\)\) \{'
        Reemplazo = 'return match (reference.layer, p.elementos.values().next()) {'
        Prueba = "library_pin::tests::without_layers_only_a_reference_the_project_pinned"
        Que = "aceptar sin capas una referencia que el proyecto no fijo (F25-06)"
    },
    @{
        Nombre = "fijar-nodo-del-parametro"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = '\.and_then\(\|i\| uses\.get\(i\)\)'
        Reemplazo = '.and_then(|_| uses.first())'
        Prueba = "library_pin::tests::three_nodes_with_their_own_parameters"
        Que = "nombrar otro nodo que el del parametro fuera de rango (F25-06)"
    },
    @{
        Nombre = "fijar-sin-raiz-de-capa"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'text\.replace\(&root, layer\.layer\.name\(\)\)'
        Reemplazo = 'text'
        Prueba = "library_pin::tests::ca07_each_refusal"
        Que = "dejar la raiz de la capa en el mensaje de un rechazo (F25-06)"
    },
    @{
        Nombre = "alterado-solo-la-raiz"
        Archivo = "crates/redes-core/src/library_pin/altered.rs"
        Patron = 'for element in &tree\.tree \{'
        Reemplazo = 'for element in tree.tree.iter().take(1) {'
        Prueba = "library_pin::tests::altered::ca10_an_element_below_the_root"
        Que = "comparar solo el elemento raiz del arbol fijado (F25-06, CA-10)"
    },
    @{
        Nombre = "alterado-sin-la-referencia"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'let fingerprint = self\.by_key\.get\(&\(id\.to_string\(\), version\)\)\?;'
        Reemplazo = 'let fingerprint = self.by_key.get(&(id.to_string(), version)).or(self.by_key.values().next())?;'
        Prueba = "library_pin::tests::altered::fia_a_reference_the_layer_no_longer_indexes"
        Que = "avisar cuando la capa ya no tiene la referencia fijada (F25-06)"
    },
    @{
        Nombre = "alterado-sin-capas"
        Archivo = "crates/redes-core/src/library_pin/altered.rs"
        Patron = 'let Some\(root\) = roots\.root\(layer\) else \{'
        Reemplazo = 'let Some(root) = roots.root(layer).or(Some(std::path::Path::new(layer.name()))) else {'
        Prueba = "library_pin::tests::altered::without_layers_or_without_pinned_trees"
        Que = "comprobar sin capas, en una carpeta que nadie encendio (F25-06)"
    },
    @{
        Nombre = "alterado-siempre"
        Archivo = "crates/redes-core/src/library_pin/altered.rs"
        Patron = 'if in_layer != pinned \{'
        Reemplazo = 'if true {'
        Prueba = "library_pin::tests::altered::the_same_fingerprints"
        Que = "avisar aunque el indice anote la misma huella (F25-06, CA-03)"
    },
    @{
        Nombre = "alterado-con-la-capa-apagada"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\} => \*sin_oficial,'
        Reemplazo = '} => false,'
        Prueba = "fia_an_unreadable_index"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "comprobar la capa oficial que la orden apaga con --sin-oficial (F25-06)"
    },
    @{
        Nombre = "alterado-fuera-del-sobre"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'env\.diagnostics\.extend\(altered\.iter\(\)\.cloned\(\)\);'
        Reemplazo = '{}'
        Prueba = "ca10_an_altered_and_reindexed"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "dejar W_ELEMENTO_ALTERADO fuera de los diagnosticos del sobre (F25-06, CA-10)"
    },
    @{
        Nombre = "alterado-indice-desactualizado"
        Archivo = "crates/redes-core/src/library_layers/index.rs"
        Patron = 'sources\.existe\(&manifest\)\.then_some\(fingerprint\.as_str\(\)\)'
        Reemplazo = 'Some(fingerprint.as_str())'
        Prueba = "library_pin::tests::altered::fia_an_index_that_names_a_folder_no_longer"
        Que = "creer la huella que el indice anota para una carpeta que ya no esta y dar un aviso falso (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-sin-rechazo-por-huella"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = '&& !asked\.eq_ignore_ascii_case\(&pinned\.fingerprint\)'
        Reemplazo = '&& false'
        Prueba = "library_pin::tests::assign_element::ca05_"
        Que = "aplicar un lote cuya huella no es la de la version publicada (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-commit-sin-cambios"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'if changed\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_pin::tests::assign_element::ca11_"
        Que = "escribir en el journal y subir la revision aunque ningun nodo cambie (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-arboles-huerfanos"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'p\.elementos\.remove\(&gone\);'
        Reemplazo = 'drop(gone);'
        Prueba = "library_pin::tests::assign_element::ca12_"
        Que = "dejar en el proyecto el arbol que ya no usa ningun nodo (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-journal-con-lo-pedido"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'elemento: reference,'
        Reemplazo = 'elemento: elemento.clone(),'
        Prueba = "library_pin::tests::assign_element::the_journal_keeps_the_full_reference"
        Que = "escribir en el journal la referencia pedida en vez de la completa (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-journal-sin-huella"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'huella: Some\(fingerprint\),'
        Reemplazo = 'huella: None,'
        Prueba = "library_pin::tests::assign_element::ca01_"
        Que = "no escribir la huella en el journal (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-cambia-los-que-ya-estan"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'e\.pinned\.as_deref\(\)\) != Some\(pinned\.reference\.as_str\(\)\)'
        Reemplazo = 'e.pinned.as_deref()) != None'
        Prueba = "library_pin::tests::assign_element::ca11_"
        Que = "contar como cambiado un nodo que ya tenia la referencia (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-familia-sin-nodos"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'if codes\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_pin::tests::assign_element::ca07_ca08_"
        Que = "aceptar una familia sin nodos (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-codigos-repetidos"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'if !canonical\.contains\(&n\.code\) \{'
        Reemplazo = 'if true {'
        Prueba = "library_pin::tests::assign_element::the_journal_keeps_the_full_reference"
        Que = "journalear dos veces un codigo pedido dos veces (F25-06)"
    },
    @{
        Nombre = "asignar-elemento-capas-apagadas"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'Some\(roots\) if !roots\.enabled\(\)\.is_empty\(\) =>'
        Reemplazo = 'Some(roots) =>'
        Prueba = "library_pin::tests::assign_element::without_layers_"
        Que = "tratar las capas todas apagadas como una biblioteca vacia (F25-06)"
    },
    @{
        Nombre = "deshacer-arboles-antes"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'Side::Before => &self\.before,'
        Reemplazo = 'Side::Before => return,'
        Prueba = "library_pin::tests::assign_element::undo_and_save::ca02_"
        Que = "deshacer un paso no devuelve los arboles fijados que quito ni quita los que puso (F25-06, CA-02)"
    },
    @{
        Nombre = "deshacer-arboles-todos"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = '\.filter\(\|r\| old\.get\(\*r\) != new\.get\(\*r\)\)'
        Reemplazo = '.filter(|_| true)'
        Prueba = "library_pin::tests::assign_element::undo_and_save::dat_"
        Que = "guardar en el paso de deshacer los arboles que no cambiaron (F25-06, DAT)"
    },
    @{
        Nombre = "deshacer-arboles-sin-memoria"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = '\+ self\.trees\.as_ref\(\)\.map_or\(0, TreeChange::estimated_bytes\)'
        Reemplazo = ''
        Prueba = "library_pin::tests::assign_element::undo_and_save::dat_"
        Que = "no contar los arboles en la memoria estimada del paso (F25-06, DAT)"
    },
    @{
        Nombre = "deshacer-paso-sin-cambios"
        Archivo = "crates/redes-core/src/session.rs"
        Patron = 'Ok\(efecto\) if self\.proyecto\.revision == before\.revision => Ok\(efecto\),'
        Reemplazo = ''
        Prueba = "library_pin::tests::assign_element::undo_and_save::ca11_"
        Que = "dejar un paso de deshacer vacio tras un comando que no cambio nada (F25-06, CA-11)"
    },
    @{
        Nombre = "copias-borra-lo-del-rescate"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'if cited_beside\.contains\(&name\) \{'
        Reemplazo = 'if false {'
        Prueba = "library_pin::tests::assign_element::undo_and_save::ca12_a_copy_"
        Que = "borrar la copia que cita el rescate u otro proyecto de la carpeta (F25-06, CA-12, D148)"
    },
    @{
        Nombre = "copias-con-rescate-ilegible"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'let Some\(cited_beside\) = cited_beside\(storage, path\) else \{\r?\n            return Vec::new\(\);\r?\n        \};'
        Reemplazo = 'let cited_beside = cited_beside(storage, path).unwrap_or_default();'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_an_unreadable_neighbour"
        Que = "borrar copias aunque el rescate u otro proyecto de la carpeta no se pueda leer (F25-06, CA-12, D148)"
    },
    @{
        Nombre = "copias-antes-del-redes"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = '    storage\r?\n        \.write\(path, json\.as_bytes\(\)\)\r?\n        \.map_err\(\|e\| RedesError::io\(&e\)\)\?;\r?\n    remove_stale_sidecars\(storage, p, path, stored\);\r?\n    Ok\(Saved \{\r?\n        copies_not_removed: stopped_citing\.remove\(storage, path\),\r?\n    \}\)'
        Reemplazo = '    let copies_not_removed = stopped_citing.remove(storage, path);
    storage.write(path, json.as_bytes()).map_err(|e| RedesError::io(&e))?;
    remove_stale_sidecars(storage, p, path, stored);
    Ok(Saved { copies_not_removed })'
        Prueba = "library_pin::tests::assign_element::undo_and_save::fia_a_save_that_cannot_write"
        Que = "borrar las copias antes de escribir el .redes (F25-06, FIA)"
    },
    @{
        Nombre = "copias-sin-nombrar-la-que-queda"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'if let Err\(e\) = storage\.remove_folder\(&folder\) \{'
        Reemplazo = 'if let Err(e) = storage.remove_folder(&folder).or(Ok::<(), std::io::Error>(())) {'
        Prueba = "library_pin::tests::assign_element::undo_and_save::fia_b2_"
        Que = "callar la copia que no se pudo borrar tras escribir el .redes (F25-06, B2, error-tragado)"
    },
    @{
        Nombre = "copias-sin-cerrojo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'let _copies = unused_copies::hold_copies\(storage, p, path\)\?;'
        Reemplazo = 'let _copies = ();'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_copies_are_written_and_taken_out_only_while"
        Que = "escribir y borrar copias sin retener la carpeta de copias: otro guardado de la carpeta se cruza (F25-06, B1)"
    },
    @{
        Nombre = "rescate-sin-cerrojo"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'let _copies = crate::project_io::hold_copies\(storage, p, project_path\)\?;'
        Reemplazo = 'let _copies = ();'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_a_save_or_a_rescue_that_cannot_hold"
        Que = "escribir las copias del rescate sin retener la carpeta de copias (F25-06, B1, D148)"
    },
    @{
        Nombre = "copias-cerrojo-solo-con-elementos"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'if p\.elementos\.is_empty\(\) && !has_copies \{'
        Reemplazo = 'if p.elementos.is_empty() {'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_copies_are_written_and_taken_out_only_while"
        Que = "borrar sin cerrojo las copias de un proyecto que ya no fija nada (F25-06, B1)"
    },
    @{
        Nombre = "copias-faltantes-sin-rechazo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if let Some\(file\) = missing \{'
        Reemplazo = 'if let Some(file) = missing.filter(|_| false) {'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_undoing_after_another_project"
        Que = "guardar un .redes que cita una copia que ya no esta y no tiene sus bytes (F25-06, B1)"
    },
    @{
        Nombre = "copias-faltantes-sin-pendientes"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = '!copies\.pending\.contains_key\(&file\.path\)\r?\n\s*&& '
        Reemplazo = ''
        Prueba = "library_pin::tests::assign_element::undo_and_save::ca12_a_save_takes_out"
        Que = "rechazar el guardado de un elemento recien fijado cuyas copias aun estan en memoria (F25-06, B1)"
    },
    @{
        Nombre = "copias-solo-lo-que-dejo-de-citar"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = '\.filter\(\|f\| copy_name\(f\)\.is_some_and\(\|name\| cited_before\.contains\(&name\)\)\)'
        Reemplazo = '.filter(|_| true)'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_a_save_takes_out_only_the_copies_it_stopped_citing"
        Que = "borrar una copia que este proyecto nunca cito, quiza en el historial de otra ventana (F25-06, B1)"
    },
    @{
        Nombre = "copias-vecino-en-mayusculas"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'let lower = name\.to_ascii_lowercase\(\);'
        Reemplazo = 'let lower = name.to_string();'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_a_neighbour_or_rescue_named_in_capitals"
        Que = "no contar b.REDES ni su rescate como vecinos y borrar sus copias (F25-06, B1, r1-adv-3)"
    },
    @{
        Nombre = "copias-carpeta-en-mayusculas"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = 'Some\(folder\.file_name\(\)\?\.to_str\(\)\?\.to_ascii_lowercase\(\)\)'
        Reemplazo = 'Some(folder.file_name()?.to_str()?.to_string())'
        Prueba = "library_pin::tests::assign_element::undo_and_save::b1_a_copy_folder_in_capitals"
        Que = "tomar por otra la carpeta de copia escrita en mayusculas (F25-06, B1)"
    },
    @{
        Nombre = "cli-copias-sin-borrar-fuera-del-sobre"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Ok\(saved\) => env = with_copies_not_removed\(env, &saved\),'
        Reemplazo = 'Ok(_saved) => {}'
        Prueba = "b2_a_copy_held_open"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "no decir en el sobre que copia quedo sin borrar (F25-06, B2)"
    },
    @{
        Nombre = "app-aviso-sin-la-copia"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let left = saved\.notice\(\)\.map\(\|n\| format!\("; \{n\}"\)\)\.unwrap_or_default\(\);'
        Reemplazo = 'let left = { let _ = saved; String::new() };'
        Prueba = "b2_a_save_that_left_a_copy_is_a_save"
        Paquete = "redes-app"
        Que = "la barra de estado no dice que copia quedo sin borrar (F25-06, B2)"
    },
    @{
        Nombre = "fijar-huella-en-mayusculas"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = '&& !asked\.eq_ignore_ascii_case\(&pinned\.fingerprint\)'
        Reemplazo = '&& *asked != pinned.fingerprint'
        Prueba = "library_pin::tests::assign_element::obs1_a_fingerprint_in_capitals"
        Que = "rechazar la huella correcta escrita en mayusculas (F25-06, observacion 1)"
    },
    @{
        Nombre = "fijar-huella-comparada-con"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = 'let compared = if pinned\.tree\.is_some\(\) \{'
        Reemplazo = 'let compared = if true {'
        Prueba = "library_pin::tests::assign_element::obs1_a_fingerprint_in_capitals"
        Que = "decir «la capa trae» cuando se compara con la copia del proyecto (F25-06, observacion 1)"
    },
    @{
        Nombre = "fijar-pista-de-familia"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'hint: Some\(OTHER_FAMILY_HINT\),'
        Reemplazo = 'hint: None,'
        Prueba = "library_pin::tests::assign_element::obs1_another_family"
        Que = "dar la pista de --codigo/--familia a un nodo de otra familia (F25-06, observacion 1)"
    },
    @{
        Nombre = "fijar-pista-de-tramo"
        Archivo = "crates/redes-core/src/session/element.rs"
        Patron = '\)\r?\n\s*\.with_hint\(LINK_HINT\),'
        Reemplazo = '),'
        Prueba = "library_pin::tests::assign_element::obs1_another_family"
        Que = "dar la pista de --codigo/--familia a un tramo (F25-06, observacion 1)"
    },
    @{
        Nombre = "app-rechazo-bajo-otro-nodo"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = '\r?\n\s*&& picker\.refused_on\.as_deref\(\) == Some\(n\.code\.as_str\(\)\)'
        Reemplazo = ''
        Prueba = "obs2_a_refusal_is_shown_only_under_the_node"
        Paquete = "redes-app"
        Que = "dejar el rechazo del selector bajo otro nodo (F25-06, observacion 2)"
    },
    @{
        Nombre = "app-fuente-vacia"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'if source\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "obs2_an_element_without_source"
        Paquete = "redes-app"
        Que = "mostrar «fuente:» vacia en vez de «—» (F25-06, observacion 2)"
    },
    @{
        Nombre = "copias-sin-historial"
        Archivo = "crates/redes-core/src/project_io/unused_copies.rs"
        Patron = '\.chain\(kept\.fingerprints\(\)\)'
        Reemplazo = '.chain(std::iter::empty::<&str>())'
        Prueba = "library_pin::tests::assign_element::undo_and_save::dat01_"
        Que = "guardar borra la copia que cita el historial de deshacer: Ctrl Z deja el .redes sin ella (F25-06, DAT-01)"
    },
    @{
        Nombre = "copias-historial-sin-rehacer"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = 'UndoCopies::of\(self\.undo\.iter\(\)\.chain\(&self\.redo\)\.flat_map\(Step::trees\)\)'
        Reemplazo = 'UndoCopies::of(self.undo.iter().flat_map(Step::trees))'
        Prueba = "library_pin::tests::assign_element::undo_and_save::dat01_"
        Que = "el historial no cita las copias de los pasos por rehacer: Ctrl Y deja el .redes sin ellas (F25-06, DAT-01)"
    },
    @{
        Nombre = "copias-historial-solo-despues"
        Archivo = "crates/redes-core/src/undo.rs"
        Patron = '\.flat_map\(\|t\| t\.before\.iter\(\)\.chain\(&t\.after\)\)'
        Reemplazo = '.flat_map(|t| t.after.iter())'
        Prueba = "library_pin::tests::assign_element::undo_and_save::dat01_"
        Que = "el historial no cita los arboles que un paso quito: Ctrl Z los devuelve sin copia (F25-06, DAT-01)"
    },
    @{
        Nombre = "app-guardar-sin-historial"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let kept = self\.sesion\.copias_del_historial\(\);'
        Reemplazo = 'let kept = api::UndoCopies::default();'
        Prueba = "dat_01_saving_between_choosing_and_undoing"
        Paquete = "redes-app"
        Que = "la app guarda sin las copias que cita su historial de deshacer (F25-06, DAT-01, CA-02)"
    },
    @{
        Nombre = "app-escritor-sin-historial"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'let result = writer\(&project, &target, base, &kept\);'
        Reemplazo = 'let result = writer(&project, &target, base, &UndoCopies::default());'
        Prueba = "ca_02_with_a_save_between_choosing_and_undoing"
        Paquete = "redes-app"
        Que = "el guardado en segundo plano pierde las copias del historial que le pidio la ventana (F25-06, DAT-01, CA-02)"
    },
    @{
        Nombre = "almacen-memoria-carpetas"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = '                parts\.next\(\)\?;\r?\n'
        Reemplazo = ''
        Prueba = "storage::tests::memory_storage_lists_and_removes_folders"
        Que = "contar como carpeta un archivo suelto en la memoria (F25-06)"
    },
    @{
        Nombre = "union-tornilleria-dos-veces"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'bill\.joints = project_joints\(p\);'
        Reemplazo = 'bill.joints = project_joints(p).into_iter().flat_map(|j| [j.clone(), j]).collect();'
        Destino = "despiece_uniones"
        Prueba = "each_flanged_joint_counts_its_bolts_once_with_their_source"
        Que = "contar la tornillería de cada unión dos veces, como la suma por pieza (F24-25b, D113)"
    },
    @{
        Nombre = "union-sin-discrepancia"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'if let Some\(why\) = b\.and_then\(\|b\| mismatch\(a, b\)\) \{'
        Reemplazo = 'if let Some(why) = None::<String> {'
        Destino = "despiece_uniones"
        Prueba = "faces_pn_10_and_pn_16_are_a_discrepancy_not_a_count"
        Que = "contar los pernos de una unión PN 10 contra PN 16 en vez de marcar la discrepancia (F24-25b, D117)"
    },
    @{
        Nombre = "union-sin-norma-usuario"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'c\.catalogo\.is_flange_table\(\) && network\.is_none_or'
        Reemplazo = 'false && network.is_none_or'
        Destino = "despiece_uniones"
        Prueba = "each_flanged_joint_counts_its_bolts_once_with_their_source"
        Que = "no buscar la brida en la norma de bridas del usuario (F24-25b, D116)"
    },
    @{
        Nombre = "union-sin-plan"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'if let Some\(plan\) = plan \{'
        Reemplazo = 'if let Some(plan) = None::<&PlanBolts> {'
        Destino = "despiece_uniones"
        Prueba = "the_plans_bolt_count_comes_after_the_catalogue"
        Que = "olvidar el numero_pernos del plan cuando ningún catálogo tiene la brida (F24-25b, D139)"
    },
    @{
        Nombre = "union-arandelas-sin-multiplicar"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'n \* v\.value,'
        Reemplazo = '*n,'
        Destino = "despiece_uniones"
        Prueba = "each_flanged_joint_counts_its_bolts_once_with_their_source"
        Que = "contar una arandela por perno aunque la norma diga dos (F24-25b)"
    },
    @{
        Nombre = "union-ventosa-sin-brida"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'FlangedPorts::Inside => vec!\[None\],'
        Reemplazo = 'FlangedPorts::Inside => Vec::new(),'
        Destino = "despiece_uniones"
        Prueba = "an_air_valve_counts_the_flange_on_its_saddle_once"
        Que = "olvidar la brida entre el collarín y la ventosa (F24-25b)"
    },
    @{
        Nombre = "union-anillo-sin-junta"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'if !entry\.row\.joints\.contains\(&Joint::Elastomeric\) \{'
        Reemplazo = 'if true {'
        Destino = "despiece_uniones"
        Prueba = "each_socket_counts_its_ring_from_the_pipe_row"
        Que = "no contar el anillo de la boca de un accesorio (F24-25b)"
    },
    @{
        Nombre = "union-falta-por-union"
        Archivo = "crates/redes-core/src/validar/joints.rs"
        Patron = 'by_piece\.entry\(j\.node\.as_str\(\)\)'
        Reemplazo = 'by_piece.entry(j.id.as_str())'
        Destino = "despiece_uniones"
        Prueba = "without_a_flange_source_the_lines_are_a_dash_and_validar_names_the_gap"
        Que = "dar un hallazgo pieza_sin_especificacion por unión en vez de uno por pieza (F24-25b, D112)"
    },
    @{
        Nombre = "union-falta-sin-taladrado"
        Archivo = "crates/redes-core/src/joint_breakdown.rs"
        Patron = 'format!\(\"\{DRILLING_ATTR\} \(plan\)\"\)'
        Reemplazo = 'format!("{NOMINAL_DIAMETER_ATTR} (plan)")'
        Destino = "despiece_uniones"
        Prueba = "a_joint_without_drilling_asks_the_plan_for_it"
        Que = "nombrar otro dato que el taladrado cuando la unión no lo declara (F24-25b)"
    }
    @{
        Nombre = "guardar-no-finito-fuera-de-lo-vivo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'fn serialize_f64\(self, v: f64\) -> Done \{\s*finite\(v\)'
        Reemplazo = 'fn serialize_f64(self, v: f64) -> Done { let _ = v; Ok(())'
        Destino = "propiedades_proyecto"
        Prueba = "a_non_finite_number_in_a_deleted_object_or_a_remark_is_not_saved"
        Que = "dejar que un NaN de un objeto borrado o de una observación llegue al .redes como null (auditoria DAT-03)"
    }
    @{
        Nombre = "dxf-atributo-infinito-como-numero"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'v\.parse::<f64>\(\)\.ok\(\)\.filter\(\|n\| n\.is_finite\(\)\)'
        Reemplazo = 'v.parse::<f64>().ok()'
        Destino = "ingesta"
        Prueba = "a_non_finite_number_in_an_own_dxf_does_not_enter_the_project"
        Que = "leer factor=inf de un DXF propio como número no finito (auditoria DAT-03)"
    }
    @{
        Nombre = "abrir-tramo-sin-extremo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = '\.find\(\|id\| !live\.contains\(id\)\)'
        Reemplazo = '.find(|_| false)'
        Destino = "propiedades_proyecto"
        Prueba = "a_live_link_without_its_end_node_does_not_open"
        Que = "abrir un .redes con un tramo vivo cuyo nodo extremo falta o está borrado (auditoria DAT-08)"
    }
    @{
        Nombre = "terreno-cuerpo-cortado-se-conserva"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'if storage\.len\(path\)\.ok\(\) != Some\(HEADER_BYTES \+ body_len\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_save_rewrites_a_terrain_file_with_a_cut_body"
        Que = "dar por bueno un archivo de terreno con la cabecera bien y el cuerpo cortado (auditoria DAT-06)"
    }
    @{
        Nombre = "ortofoto-cuerpo-cortado-se-conserva"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'if storage\.len\(path\)\.ok\(\) != Some\(bytes\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_photo_file_with_a_cut_body_is_written_again"
        Que = "dar por bueno un archivo de ortofoto con la cabecera bien y el cuerpo cortado (auditoria DAT-06)"
    }
    @{
        Nombre = "ortofoto-deshecha-sin-recopiar"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'let Some\(opened\) = opened else \{'
        Reemplazo = 'let Some(opened) = None::<&OrthoStore> else { let _ = opened;'
        Destino = "propiedades_proyecto"
        Prueba = "undoing_a_saved_photo_import_saves_the_old_photo_again"
        Que = "guardar tras deshacer una ortofoto ya guardada citando el archivo que ese guardado borró (auditoria DAT-02)"
    }
    @{
        Nombre = "ortofoto-largo-sin-comparar"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = '&& len != self\.data\.bytes'
        Reemplazo = '&& len != len'
        Destino = "propiedades_proyecto"
        Prueba = "a_photo_of_another_size_than_cited_opens_without_it_and_still_saves"
        Que = "abrir una ortofoto de otro largo que el citado, y que el guardado la copie sobre sí misma y quede bloqueado (auditoria DAT-09)"
    }
    @{
        Nombre = "plano-diametro-mm-como-metros"
        Archivo = "crates/redes-core/src/export/plan_view.rs"
        Patron = 'Unit::Mm => Some\(value / 1000\.0\),'
        Reemplazo = 'Unit::Mm => Some(value),'
        Prueba = "a_plant_unit_diameter_is_read_in_its_family_unit"
        Que = "leer en el plano DXF el diametro en mm de una planta como si fueran metros (auditoria ING-01)"
    }
    @{
        Nombre = "cantidades-volumen-sin-mirar-unidad"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'let readable = self\.units\.contains\(&d\.unidad\.trim\(\)\)'
        Reemplazo = 'let readable = true'
        Prueba = "a_volume_not_in_cubic_metres_is_neither_added_nor_weighed"
        Que = "sumar y pesar un volumen declarado en litros como si fueran m3 (auditoria ING-02)"
    }
    @{
        Nombre = "cantidades-volumen-rotulado-modelo"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'let source = n\.datos\[measure\.key\]\.fuente\.trim\(\)\.to_string\(\);'
        Reemplazo = 'let source = "modelo".to_string();'
        Prueba = "a_volume_not_in_cubic_metres_is_neither_added_nor_weighed"
        Que = "rotular modelo una fila de volumen que viene de otra fuente (auditoria ING-02)"
    }
    @{
        Nombre = "cantidades-suma-parcial-como-total"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'clave: if counted < of_family \{'
        Reemplazo = 'clave: if counted < 0 {'
        Prueba = "a_partial_volume_row_says_how_many_objects_it_adds"
        Que = "dar una suma de volumen de parte de la familia como si fuera su total (auditoria ING-05)"
    }
    @{
        Nombre = "discrepancia-sin-mirar-unidad"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'let Some\(Ok\(declarado\)\) = MEASURES\[0\]\.read\(n\) else \{'
        Reemplazo = 'let Some(declarado) = n.datos.get(VOLUME_KEY).map(|d| d.valor) else {'
        Prueba = "a_volume_not_in_cubic_metres_is_not_compared_with_the_model"
        Que = "comparar con los m3 de la pieza un volumen declarado en litros como si fueran m3 (auditoria ING-08)"
    }
    @{
        Nombre = "medidas-ilegibles-por-su-grupo"
        Archivo = "crates/redes-core/src/deliverables.rs"
        Patron = 'cantidades::medidas_ilegibles\(p\)(?=\s+\} else)'
        Reemplazo = 'cantidades::medidas_ilegibles(p).into_iter().filter(|m| group == ALL_QUANTITIES || m.1 == group).collect()'
        Prueba = "the_volume_and_area_groups_list_every_unreadable_measure"
        Paquete = "redes-cli"
        Destino = "contrato"
        Que = "perder con --grupo volumen las areas ilegibles (y al reves) aunque las filas salgan juntas (auditoria ING-10)"
    }
    @{
        Nombre = "cli-cantidades-sin-medidas-ilegibles"
        Archivo = "crates/redes-cli/src/cantidades.rs"
        Patron = '"medidas_ilegibles": unreadable,'
        Reemplazo = '"medidas_ilegibles": unreadable.iter().take(0).collect::<Vec<_>>(),'
        Prueba = "quantities_publish_unreadable_measures_and_partial_rows"
        Paquete = "redes-cli"
        Destino = "contrato"
        Que = "que la CLI deje de publicar las medidas ilegibles con su motivo (auditoria PRU-11)"
    }
    @{
        Nombre = "cli-cantidades-fila-sin-clave"
        Archivo = "crates/redes-cli/src/cantidades.rs"
        Patron = '"clave": f\.clave,'
        Reemplazo = '"clave": f.clave.split(" · ").next().unwrap_or_default(),'
        Prueba = "quantities_publish_unreadable_measures_and_partial_rows"
        Paquete = "redes-cli"
        Destino = "contrato"
        Que = "que la CLI publique una fila parcial de volumen sin decir cuantos objetos suma (auditoria PRU-11)"
    }
    @{
        Nombre = "abrir-ortofoto-hash-ilegible"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'if parse_hex\(&self\.data\.blake3\)\.is_none\(\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_photo_hash_that_is_not_hex_opens_without_the_photo"
        Que = "abrir un .redes cuyo hash de ortofoto no es hexadecimal y armar con él el nombre del archivo (auditoria SEG-01)"
    }
    @{
        Nombre = "abrir-biblioteca-fuera"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'confined\("biblioteca", library\)\?;'
        Reemplazo = 'let _ = library;'
        Destino = "propiedades_proyecto"
        Prueba = "a_project_path_that_leaves_its_folder_does_not_open"
        Que = "abrir un .redes cuya biblioteca es absoluta, UNC o sube con .. (auditoria SEG-02)"
    }
    @{
        Nombre = "abrir-modelo-fijado-fuera"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'confined\(&format!\("elementos\[\{reference\}\]\.modelo"\), model\)\?;'
        Reemplazo = 'let _ = (reference, model);'
        Destino = "propiedades_proyecto"
        Prueba = "a_project_path_that_leaves_its_folder_does_not_open"
        Que = "abrir un .redes cuyo elementos[].modelo sale de su carpeta (auditoria SEG-02)"
    }
    @{
        Nombre = "biblioteca-pieza-fuera"
        Archivo = "crates/redes-core/src/biblioteca.rs"
        Patron = 'crate::storage::confined\(&format!\("piezas\[\{\}\]\.archivo", piece\.id\), &piece\.archivo\)\?;'
        Reemplazo = 'let _ = piece;'
        Destino = "propiedades_proyecto"
        Prueba = "a_library_piece_path_that_leaves_its_folder_is_refused"
        Que = "leer un biblioteca.json cuya pieza nombra un archivo fuera de su carpeta (auditoria SEG-02)"
    }
    @{
        Nombre = "canal-biblioteca-fuera"
        Archivo = "crates/redes-core/src/session/presentation.rs"
        Patron = 'crate::storage::confined\("biblioteca", &biblioteca\)\?;'
        Reemplazo = 'let _ = &biblioteca;'
        Destino = "propiedades_proyecto"
        Prueba = "baking_into_a_library_outside_the_folder_is_refused"
        Que = "hornear en una biblioteca fuera de la carpeta del proyecto y registrarla (auditoria SEG-02)"
    }
    @{
        Nombre = "las-recuento-desborda"
        Archivo = "crates/redes-core/src/las.rs"
        Patron = 'if needed\.is_none_or\(\|needed\| needed > file_len\) \{'
        Reemplazo = 'if needed.is_some_and(|needed| needed > file_len) {'
        Destino = "entradas_hostiles"
        Prueba = "a_las_point_count_that_overflows_is_a_format_error"
        Que = "dar por buena una cabecera LAS cuyo recuento por largo de registro pasa de 64 bits (auditoria SEG-03)"
    }
    @{
        Nombre = "receta-modulo-fuera"
        Archivo = "crates/redes-core/src/bake.rs"
        Patron = 'if let Some\(module\) = recipe\.modules\.iter\(\)\.find\(\|m\| !is_module_file_name\(m\)\) \{'
        Reemplazo = 'if let Some(module) = recipe.modules.iter().find(|_| false) {'
        Destino = "entradas_hostiles"
        Prueba = "a_recipe_module_outside_its_folder_is_refused"
        Que = "leer un módulo de receta con ruta, fuera de su carpeta o que no es .py (auditoria SEG-05)"
    }
    @{
        Nombre = "ficha-no-md-o-fuera"
        Archivo = "crates/redes-core/src/family_sheet.rs"
        Patron = '\.find\(\|f\| crate::storage::stays_inside\(f\)\.is_err\(\) \|\| !f\.ends_with\("\.md"\)\)'
        Reemplazo = '.find(|_| false)'
        Destino = "entradas_hostiles"
        Prueba = "a_sheets_index_naming_a_file_that_is_not_a_markdown_inside_is_refused"
        Que = "leer un índice de fichas que nombra un .bat o un archivo fuera de su carpeta (auditoria SEG-06)"
    }
    @{
        Nombre = "abrir-copia-fijada-fuera-de-su-carpeta"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if !file\.path\.starts_with\(&folder\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_path_outside_its_copy_folder_does_not_open"
        Que = "abrir un .redes cuya copia fijada está en la carpeta de otro elemento (auditoria SEG-04)"
    }
    @{
        Nombre = "abrir-copia-fijada-sube"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'confined\(&field, &file\.path\)\?;'
        Reemplazo = 'let _ = &field;'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_path_outside_its_copy_folder_does_not_open"
        Que = "abrir un .redes cuya copia fijada sube con .. desde la carpeta de su copia (auditoria SEG-04)"
    }
    @{
        Nombre = "abrir-copia-fijada-danada"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Ok\(copy\) if is_pinned_copy\(&copy, file\) => return None,'
        Reemplazo = 'Ok(copy) if is_pinned_copy(&copy, file) || true => return None,'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_with_other_bytes_opens_drawn_with_its_fallback"
        Que = "abrir un .redes cuya copia fijada tiene su tamaño y otros bytes sin avisarlo (auditoria DAT-05)"
    }
    @{
        Nombre = "dibujar-copia-fijada-danada"
        Archivo = "crates/redes-core/src/pinned_element.rs"
        Patron = '\.filter\(\|_\| self\.copies\.damaged\.is_none\(\)\)'
        Reemplazo = '.filter(|_| true)'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_with_other_bytes_opens_drawn_with_its_fallback"
        Que = "dibujar como elemento fijado una copia que abrió dañada (auditoria DAT-10)"
    }
    @{
        Nombre = "guardar-copia-fijada-cambiada"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if !is_pinned_copy\(&bytes, file\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_with_other_bytes_opens_drawn_with_its_fallback"
        Que = "guardar en otra carpeta una copia fijada cambiada después de abrir (auditoria SEG-04, DAT-05)"
    }
    @{
        Nombre = "guardar-copia-danada-al-abrir"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if pinned\.copies\.damaged\.is_some\(\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_project_opened_with_a_damaged_copy_saves_without_spreading_it"
        Que = "no poder guardar en otra carpeta un proyecto que abrió con una copia dañada (auditoria DAT-11)"
    }
    @{
        Nombre = "hornear-carpeta-absoluta-dentro"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = '&absolute_folder\(api::folder_of\(project_path\)\),'
        Reemplazo = 'api::folder_of(project_path),'
        Prueba = "an_absolute_library_folder_inside_the_project_is_recorded_relative"
        Paquete = "redes-cli"
        Destino = "hornear"
        Que = "rechazar hornear -p relativo con --carpeta absoluta dentro del proyecto (auditoria UX-11)"
    }
    @{
        Nombre = "hornear-pista-biblioteca-fuera"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = 'api::ErrorCode::ProjectPathOutside => LIBRARY_OUTSIDE_HINT,'
        Reemplazo = ''
        Prueba = "a_library_outside_the_project_says_it_must_be_inside"
        Paquete = "redes-cli"
        Destino = "hornear"
        Que = "dar la pista de la receta cuando la biblioteca de hornear sale de la carpeta del proyecto (auditoria UX-11)"
    }
    @{
        Nombre = "guardar-hash-ortofoto-ilegible"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'let Some\(hash\) = parse_hex\(&cited\.blake3\) else \{'
        Reemplazo = 'let Some(hash) = Some(parse_hex(&cited.blake3).expect("hash")) else {'
        Destino = "propiedades_proyecto"
        Prueba = "a_photo_hash_that_is_not_hex_still_saves_and_loses_nothing"
        Que = "no poder guardar un .redes que abrió con el hash de la ortofoto ilegible (auditoria DAT-12)"
    }
    @{
        Nombre = "borrar-ortofotos-con-hash-ilegible"
        Archivo = "crates/redes-core/src/ortho_file.rs"
        Patron = 'if keep\.is_some_and\(\|hash\| parse_hex\(hash\)\.is_none\(\)\) \{'
        Reemplazo = 'if false {'
        Destino = "propiedades_proyecto"
        Prueba = "a_photo_hash_that_is_not_hex_still_saves_and_loses_nothing"
        Que = "borrar la ortofoto de junto al .redes al guardar con su hash ilegible (auditoria DAT-12)"
    }
    @{
        Nombre = "terreno-con-unidad"
        Archivo = "crates/redes-core/src/terrain_file.rs"
        Patron = 'let named_like_ours = crate::storage::stays_inside\(&stored\.file\)\.is_ok\(\)'
        Reemplazo = 'let named_like_ours = true'
        Destino = "propiedades_proyecto"
        Prueba = "a_terrain_file_name_with_a_drive_does_not_open"
        Que = "leer el terreno de C:x.redes-terreno, fuera de la carpeta del .redes (auditoria SEG-08)"
    }
    @{
        Nombre = "abrir-copia-que-falta"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Err\(_\) => "falta"\.to_string\(\),'
        Reemplazo = 'Err(_) => return None,'
        Destino = "propiedades_proyecto"
        Prueba = "a_project_opened_with_a_damaged_copy_saves_without_spreading_it"
        Que = "abrir sin aviso un proyecto cuya copia fijada falta y dibujarla como fijada (auditoria DAT-14)"
    }
    @{
        Nombre = "guardar-copia-que-falta"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Err\(_\) if pinned\.copies\.damaged\.is_some\(\) => continue,'
        Reemplazo = 'Err(_) if false => continue,'
        Destino = "propiedades_proyecto"
        Prueba = "a_project_opened_with_a_damaged_copy_saves_without_spreading_it"
        Que = "no poder guardar en otra carpeta un proyecto que abrió con una copia fijada que falta (auditoria DAT-14)"
    }
    @{
        Nombre = "pista-reimportar-copia-danada"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'const RESTORE_COPY_HINT: &str = "[^"]*";'
        Reemplazo = 'const RESTORE_COPY_HINT: &str = "vuelva a importar el plan";'
        Destino = "propiedades_proyecto"
        Prueba = "a_pinned_copy_with_other_bytes_opens_drawn_with_its_fallback"
        Que = "pedir reimportar el plan, que conserva el elemento fijado y no repara la copia (auditoria UX-13)"
    }
    @{
        Nombre = "cli-info-sin-copias-danadas"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '"copias_danadas": redes_core::api::biblioteca::damaged_copies\(p\),'
        Reemplazo = '"copias_danadas": Vec::<&str>::new(),'
        Prueba = "project_info_names_a_changed_or_missing_pinned_copy"
        Paquete = "redes-cli"
        Destino = "biblioteca_jerarquica"
        Que = "callar en proyecto info (copias_danadas) la copia fijada cambiada o que falta (auditoria PRU-12)"
    }
    @{
        Nombre = "guardar-revision-sin-comparar"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Some\(on_disk\) if on_disk != opened => Err\(redes_err!\('
        Reemplazo = 'Some(on_disk) if false && on_disk != opened => Err(redes_err!('
        Prueba = "ca10_a_save_over_a_newer_revision_is_refused_and_writes_nothing"
        Que = "guardar sobre un .redes que otro proceso guardo despues de abrirlo (C4, CA-10)"
    }
    @{
        Nombre = "guardar-ausente-rechaza"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'Err\(e\) if e\.kind\(\) == std::io::ErrorKind::NotFound => return Ok\(None\),'
        Reemplazo = 'Err(e) if false && e.kind() == std::io::ErrorKind::NotFound => return Ok(None),'
        Prueba = "a_missing_redes_is_written"
        Que = "no escribir un .redes que ya no existe en disco (C4, CA-06)"
    }
    @{
        Nombre = "guardar-comprueba-despues"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = '(?s)    if let Some\(opened\) = opened \{\s*refuse_if_changed\(storage, &held\.path, opened\)\?;\s*\}\s*save_keeping\(storage, p, &held\.path, &UndoCopies::default\(\)\)\r?\n'
        Reemplazo = "    let saved = save_keeping(storage, p, &held.path, &UndoCopies::default())?;`n    if let Some(opened) = opened {`n        refuse_if_changed(storage, &held.path, opened)?;`n    }`n    Ok(saved)`n"
        Prueba = "ca10_a_save_over_a_newer_revision_is_refused_and_writes_nothing"
        Que = "escribir el terreno y el .redes antes de comprobar la revision en disco (C4, CA-10)"
    }
    @{
        Nombre = "cabecera-lee-todo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if self\.0\.schema\.is_some\(\) && self\.0\.revision\.is_some\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_revision_is_read_from_the_head_without_the_body"
        Que = "seguir leyendo el .redes despues de revision para saber la revision en disco (C4, REN)"
    }
    @{
        Nombre = "memoria-sin-cerrojo-de-proyecto"
        Archivo = "crates/redes-core/src/storage.rs"
        Patron = 'if !held\.insert\(project\.to_path_buf\(\)\) \{'
        Reemplazo = 'if false && !held.insert(project.to_path_buf()) {'
        Prueba = "memory_holds_a_project_once_at_a_time"
        Que = "dejar retener dos veces el mismo proyecto en memoria (C4)"
    }
    @{
        Nombre = "cerrojo-proyecto-sin-bloqueo"
        Archivo = "crates/redes-core/src/atomic_file.rs"
        Patron = 'match file\.try_lock\(\) \{'
        Reemplazo = 'match Ok::<(), std::fs::TryLockError>(()) {'
        Prueba = "two_processes_never_hold_the_project_lock_together"
        Que = "tomar el cerrojo del .redes sin el bloqueo del sistema: dos procesos lo tienen a la vez (C4, D147)"
    }
    @{
        Nombre = "cli-sin-retener"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'api::retener_proyecto\(&api::DiskStorage, &path\)'
        Reemplazo = 'api::retener_proyecto(&api::MemoryStorage::new(), &path)'
        Prueba = "ca07_a_command_waits_for_the_holder_and_then_runs"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "abrir el .redes sin retenerlo: otra orden se mete entre abrir y guardar (C4, CA-01, CA-07)"
    }
    @{
        Nombre = "cli-dry-run-retiene"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'let held = if dry \{'
        Reemplazo = 'let held = if false {'
        Prueba = "ca09_a_dry_run_does_not_wait_for_the_holder"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "retener el .redes tambien con --dry-run, que espera al que escribe (C4, CA-09)"
    }
    @{
        Nombre = "cli-guarda-con-otra-base"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'revision: revision_on_disk,'
        Reemplazo = 'revision: p.revision,'
        Prueba = "ca01_two_batches_at_once_keep_both_remarks"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "comparar la revision en disco con la del proyecto en memoria y no con la abierta (C4, CA-01)"
    }
    @{
        Nombre = "cli-lectura-exige-cerrojo"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Err\(e\) => Hold::Refused\(e\),'
        Reemplazo = 'Err(e) => return Err(io_error("proyecto.abrir", &e)),'
        Prueba = "a_command_that_only_reads_runs_in_a_read_only_folder"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "exigir el cerrojo a una orden que solo lee: en una carpeta de solo lectura ya no abre (C4-R1, FIA-02)"
    }
    @{
        Nombre = "cli-sin-cerrojo-callado"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'env\.warnings\.push\(without_lock_warning\(why\)\);'
        Reemplazo = 'let _ = without_lock_warning(why);'
        Prueba = "a_command_that_only_reads_runs_in_a_read_only_folder"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "leer sin el cerrojo sin avisar W_SIN_CERROJO (C4-R1, FIA-02)"
    }
    @{
        Nombre = "cli-sin-cerrojo-guarda-callado"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'if saves \{'
        Reemplazo = 'if false {'
        Prueba = "a_command_that_only_reads_runs_in_a_read_only_folder"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "una orden que guardaria sin cerrojo responde ok:true y no guarda nada (C4-R1, FIA-02)"
    }
    @{
        Nombre = "cli-cerrojo-tomado-no-espera"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Err\(e\) if e\.code\(\) == ErrorCode::IoLocked => \{'
        Reemplazo = 'Err(e) if false && e.code() == ErrorCode::IoLocked => {'
        Prueba = "ca07_one_same_holder_past_ten_seconds_ends_with_e_io_bloqueado"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "tratar un cerrojo retenido por otro como uno que no se puede tomar: la lectura sigue sin el (C4-R1, CA-07)"
    }
    @{
        Nombre = "cli-cerrojo-de-proyecto-inexistente"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\} else if !path\.is_file\(\) \{'
        Reemplazo = '} else if false {'
        Prueba = "a_project_that_does_not_exist_leaves_nothing_on_disk"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "tomar el cerrojo de un .redes que no existe: crea carpetas y un .cerrojo vacio (C4-R1, FIA-01)"
    }
    @{
        Nombre = "cli-sin-cerrojo-escribe-archivos"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '&& writes_files_while_running\(&cli\.cmd\)'
        Reemplazo = '&& false'
        Prueba = "a_command_that_writes_files_does_not_run_without_the_lock"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "una orden que escribe archivos (vista, exportar, hornear, --csv) corre sin el cerrojo del .redes (C4-R3, DAT-05)"
    }
    @{
        Nombre = "cli-sin-cerrojo-hornea-y-poda"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Cmd::Biblioteca \{ cmd \} => !matches!\(cmd, BibliotecaCmd::Fijar \{ \.\. \}\),'
        Reemplazo = 'Cmd::Biblioteca { .. } => false,'
        Prueba = "a_command_that_writes_files_does_not_run_without_the_lock"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "biblioteca hornear sin el cerrojo del .redes: escribe el manifiesto y poda sin retenerlo (C4-R3, DAT-05, D147)"
    }
    @{
        Nombre = "cli-sin-cerrojo-csv"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Cmd::Cantidades\(args\) => args\.writes_csv\(\),'
        Reemplazo = 'Cmd::Cantidades(_) => false,'
        Prueba = "a_command_that_writes_files_does_not_run_without_the_lock"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "cantidades --csv escribe su CSV sin el cerrojo del .redes (C4-R3, DAT-05)"
    }
    @{
        Nombre = "cli-sin-cerrojo-cantidades-sin-csv"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'Cmd::Cantidades\(args\) => args\.writes_csv\(\),'
        Reemplazo = 'Cmd::Cantidades(_) => true,'
        Prueba = "a_command_that_only_reads_runs_in_a_read_only_folder"
        Paquete = "redes-cli"
        Destino = "un_escritor"
        Que = "rechazar sin cerrojo cantidades sin --csv, que no escribe nada (C4-R3, DAT-05)"
    }
    @{
        Nombre = "app-base-no-sube"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'if result\.is_ok\(\) \{'
        Reemplazo = 'if false && result.is_ok() {'
        Prueba = "ca05_a_good_save_moves_the_base_and_a_refused_one_does_not"
        Paquete = "redes-app"
        Que = "no subir la revision base tras un guardado bueno: el siguiente se rechaza (C4, CA-05)"
    }
    @{
        Nombre = "app-base-fija"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'let result = writer\(&project, &target, base, &kept\);'
        Reemplazo = 'let result = writer(&project, &target, 0, &kept);'
        Prueba = "ca05_a_good_save_moves_the_base_and_a_refused_one_does_not"
        Paquete = "redes-app"
        Que = "pasar al escritor otra revision base que la de la ventana (C4, CA-05)"
    }
    @{
        Nombre = "app-aviso-cambio-en-disco"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'Err\(e\) if e\.code\(\) == api::ErrorCode::ProjectChangedOnDisk => \{'
        Reemplazo = 'Err(e) if false && e.code() == api::ErrorCode::ProjectChangedOnDisk => {'
        Prueba = "ca03_a_save_over_a_redes_another_process_saved_is_refused"
        Paquete = "redes-app"
        Que = "callar en la barra las dos revisiones y que no se guardo nada (C4, CA-03)"
    }
    @{
        Nombre = "poda-antes-de-guardar"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = '(&api::FuentesDisco,\r?\n    \)\r?\n    \.map_err\(io\)\?;)\r?\n    Ok\(\(\)\)'
        Reemplazo = '${1} let _ = prune(&Prune { library: library.to_path_buf(), recipe: loaded.clone() }, p, CMD); Ok(())'
        Prueba = "ca12_a_failed_save_after_a_bake_keeps_the_pieces_the_redes_cites"
        Paquete = "redes-cli"
        Destino = "manifiesto_bajo_cerrojo"
        Que = "podar el manifiesto al registrar, antes de guardar el .redes (C4, CA-12)"
    }
    @{
        Nombre = "poda-sin-guardar-bien"
        Archivo = "crates/redes-cli/src/hornear.rs"
        Patron = 'Some\(prune\) if env\.ok => crate::Answer::ReportThenPrune\(env, Box::new\(prune\)\),'
        Reemplazo = 'Some(_) if env.ok => crate::Answer::Report(env),'
        Prueba = "ca12_a_failed_save_after_a_bake_keeps_the_pieces_the_redes_cites"
        Paquete = "redes-cli"
        Destino = "manifiesto_bajo_cerrojo"
        Que = "no podar nunca tras un guardado bueno: las piezas viejas se quedan (C4, CA-12)"
    }
    @{
        Nombre = "poda-quita-lo-citado"
        Archivo = "crates/redes-core/src/library_manifest.rs"
        Patron = '\|\| in_use\.contains\(e\.id\.as_str\(\)\)'
        Reemplazo = '|| (false && in_use.contains(e.id.as_str()))'
        Prueba = "the_prune_keeps_what_the_saved_project_cites_and_other_recipes"
        Que = "podar tambien la pieza que el .redes guardado cita (C4, CA-12)"
    }
    @{
        Nombre = "importar-pisa-el-manifiesto"
        Archivo = "crates/redes-core/src/library_manifest.rs"
        Patron = 'Biblioteca::update_under_lock_in\(storage, &manifest, \|m\| m\.insertar\(added\)\)\?;'
        Reemplazo = 'Biblioteca::update_under_lock_in(storage, &manifest, |m| { m.piezas.clear(); m.insertar(added) })?;'
        Prueba = "two_imports_keep_both_pieces_and_write_each_glb"
        Que = "importar reemplazando el manifiesto en vez de anadir la pieza (C4, CA-11)"
    }
    @{
        Nombre = "dato-sin-unidad-entra"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'match \(d\.unidad\.trim\(\)\.is_empty\(\), d\.fuente'
        Reemplazo = 'match (false, d.fuente'
        Prueba = "ca_02_a_link_dato_without_unit"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "dejar entrar un dato del plan sin unidad (C3, CA-02, D146)"
    }
    @{
        Nombre = "dato-sin-fuente-entra"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'is_empty\(\), d\.fuente\.trim\(\)\.is_empty\(\)\)'
        Reemplazo = 'is_empty(), false)'
        Prueba = "ca_01_a_node_dato_without_source"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "dejar entrar un dato del plan sin fuente (C3, CA-01, D146)"
    }
    @{
        Nombre = "dato-unidad-en-blanco-entra"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = 'match \(d\.unidad\.trim\(\)\.is_empty\(\)'
        Reemplazo = 'match (d.unidad.is_empty()'
        Prueba = "ca_02_a_link_dato_without_unit"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "aceptar una unidad hecha solo de espacios (C3, CA-02, D146)"
    }
    @{
        Nombre = "dato-solo-la-primera-falta"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '"dato sin unidad o sin fuente \(D146\): \{\}",\r?\n\s*faults\.join\("; "\)'
        Reemplazo = '"dato sin unidad o sin fuente (D146): {}", faults[0]'
        Prueba = "ca_03_every_incomplete_dato_is_listed"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "nombrar solo la primera falta del plan en vez de todas (C3, CA-03, D146)"
    }
    @{
        Nombre = "dato-falta-ambas-como-una"
        Archivo = "crates/redes-core/src/ingest.rs"
        Patron = '\(true, true\) => "«unidad» y «fuente»",'
        Reemplazo = '(true, true) => "«unidad»",'
        Prueba = "ca_03_every_incomplete_dato_is_listed"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "decir solo «unidad» cuando faltan la unidad y la fuente (C3, CA-03, D146)"
    }
    @{
        Nombre = "geojson-numero-sin-unidad"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'Some\(u\) => serde_json::json!\(\{ "valor": number, "unidad": u\.symbol\(\) \}\),'
        Reemplazo = 'Some(_) => number,'
        Prueba = "ca_07_a_numeric_attribute"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "exportar al GeoJSON el atributo numerico sin la unidad de su familia (C3, CA-07, D146)"
    }
    @{
        Nombre = "geojson-numero-como-texto"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'None => number,'
        Reemplazo = 'None => serde_json::json!(valor_a_texto(v)),'
        Prueba = "ca_08_a_number_without_unit"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "exportar como texto el atributo numerico sin unidad declarada (C3, CA-08, D146)"
    }
    @{
        Nombre = "geojson-entero-como-decimal"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = 'Value::Int\(i\) => serde_json::json!\(i\),'
        Reemplazo = 'Value::Int(i) => serde_json::json!(*i as f64),'
        Prueba = "ca_08_a_number_without_unit"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "exportar un atributo entero como decimal (C3, CA-08, D146)"
    }
    @{
        Nombre = "geojson-unidad-de-otro-atributo"
        Archivo = "crates/redes-core/src/export.rs"
        Patron = '\.and_then\(\|f\| f\.attr\(attr_key\)\)'
        Reemplazo = '.and_then(|f| f.attrs.first())'
        Prueba = "ca_07_a_numeric_attribute"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "tomar la unidad de otro atributo de la familia (C3, CA-07, D146)"
    }
    @{
        Nombre = "etapa-fraccion-callada"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'None => return StageRead::Unreadable\(format!\("\{n\}"\)\),'
        Reemplazo = 'None => return StageRead::NoStage,'
        Prueba = "ca_09_a_dry_run_warns_each_unreadable_stage"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "callar la etapa decimal con fraccion: el objeto queda sin etapa sin aviso (C3, CA-09, D146)"
    }
    @{
        Nombre = "etapa-booleana-callada"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'Value::Bool\(b\) => return StageRead::Unreadable\(b\.to_string\(\)\),'
        Reemplazo = 'Value::Bool(_) => return StageRead::NoStage,'
        Prueba = "ca_09_a_dry_run_warns_each_unreadable_stage"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "callar la etapa booleana (C3, CA-09, D146)"
    }
    @{
        Nombre = "etapa-en-blanco-ilegible"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'if name\.is_empty\(\) \{\r?\n\s*StageRead::NoStage'
        Reemplazo = 'if name.is_empty() { StageRead::Unreadable(name)'
        Prueba = "ca_09_a_dry_run_warns_each_unreadable_stage"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "avisar como ilegible la etapa en blanco, que es sin etapa (C3, CA-09, D146)"
    }
    @{
        Nombre = "etapa-ilegible-sin-aviso-en-seco"
        Archivo = "crates/redes-cli/src/exportar_ifc.rs"
        Patron = '\}\)\)\r?\n\s*\.with_diagnostics\(unreadable_stage_warnings\(&model\)\)\);'
        Reemplazo = '})));'
        Prueba = "ca_09_a_dry_run_warns_each_unreadable_stage"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "no avisar la etapa ilegible con --dry-run (C3, CA-09, D146)"
    }
    @{
        Nombre = "etapa-ilegible-redondeada"
        Archivo = "crates/redes-core/src/ifc_scene.rs"
        Patron = 'Value::Num\(n\) => match whole_number\(\*n\) \{'
        Reemplazo = 'Value::Num(n) => match whole_number(n.round()) {'
        Prueba = "ca_09_a_dry_run_warns_each_unreadable_stage"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "redondear la etapa con fraccion en vez de avisarla (C3, CA-09, D146)"
    }
    @{
        Nombre = "esquema-sin-aviso-etapa"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\.chain\(redes_core::api::ifc::WARNING_CODES\)'
        Reemplazo = ''
        Prueba = "ca_11_the_schema_describes"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "no publicar W_IFC_ETAPA_ILEGIBLE en redes esquema (C3, CA-11, D146)"
    }
    @{
        Nombre = "skill-sin-regla-del-dato"
        Archivo = "skills/redes-ingesta/references/plan.md"
        Patron = 'dato sin unidad o sin fuente \(D146\)'
        Reemplazo = 'dato incompleto'
        Prueba = "ca_12_no_example_of_the_ingest_skill"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "borrar de la referencia del plan el mensaje del dato incompleto (C3, CA-12, D146)"
    }
    @{
        Nombre = "skill-ejemplo-sin-fuente"
        Archivo = "skills/redes-ingesta/references/plan.md"
        Patron = '"unidad": "m", "fuente": "SWMM \(cedros\.inp\)" \} \} \},'
        Reemplazo = '"unidad": "m", "fuente": " " } } },'
        Prueba = "ca_12_no_example_of_the_ingest_skill"
        Paquete = "redes-cli"
        Destino = "contrato_dato"
        Que = "un ejemplo de la skill con un dato sin fuente (C3, CA-12, D146)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'keep\.extend\(terrains\);'
        Reemplazo = 'drop(terrains);'
        Prueba = "a_save_keeps_the_terrain_a_live_rescue_cites"
        Que = "guardar el .redes borra el terreno que cita un rescate vivo (C5, CA-08, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'keep\.extend\(terrains\);'
        Reemplazo = 'drop(terrains);'
        Prueba = "ca08_a_cli_save_keeps_the_terrain_a_rescue_cites"
        Paquete = "redes-cli"
        Destino = "rescate"
        Que = "una orden de la CLI borra el terreno que cita un rescate vivo (C5, CA-08, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'RescueCites::Unreadable => return,'
        Reemplazo = 'RescueCites::Unreadable => None,'
        Prueba = "a_save_beside_an_unreadable_rescue_removes_nothing"
        Que = "guardar junto a un rescate ilegible poda los archivos que podría citar (C5, CA-08, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if rescued_photo\.is_none\(\) \|\| rescued_photo\.as_deref\(\) == photo \{'
        Reemplazo = 'if true {'
        Prueba = "a_save_keeps_the_orthophoto_a_live_rescue_cites"
        Que = "guardar el .redes borra la ortofoto que cita un rescate vivo (C5, CA-08, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'name\.push\("\.rescate"\);'
        Reemplazo = 'name.push(".redes");'
        Prueba = "the_rescue_is_named_after_the_whole_redes_file_name"
        Que = "el rescate termina en .redes y se abriría como proyecto (C5, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'if schema == RESCUE_SCHEMA \{'
        Reemplazo = 'if true {'
        Prueba = "a_damaged_rescue_is_refused_with_its_code"
        Que = "un rescate de otro esquema se lee como redes.rescate/1 (C5, SEG, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = '&& let Err\(wrong\) = validar_esquema\(&text_of\(project\.schema\)\)'
        Reemplazo = '&& let Err(wrong) = Ok::<(), RedesError>(())'
        Prueba = "a_damaged_rescue_is_refused_with_its_code"
        Que = "un rescate con un proyecto de otra versión da E_FMT_PARSE y no E_PROJ_SCHEMA (C5, SEG, D148)"
    }
    @{
        Nombre = "rescate-nucleo"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'crate::project_io::complete_opened\(storage, rescue\.proyecto, project_path\)\?'
        Reemplazo = 'rescue.proyecto'
        Prueba = "a_damaged_rescue_is_refused_with_its_code"
        Que = "el proyecto del rescate no se valida como un .redes al leerlo (C5, SEG, D148)"
    }
    @{
        Nombre = "guardado-panico"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = 'Err\(writer_panicked\(payload\.as_ref\(\)\)\)'
        Reemplazo = 'std::panic::resume_unwind(payload)'
        Prueba = "ca13"
        Paquete = "redes-app"
        Que = "un pánico del escritor tumba la ventana en vez de ser E_INTERNO (C5, CA-13, FIA-06)"
    }
    @{
        Nombre = "guardado-panico"
        Archivo = "crates/redes-app/src/saving.rs"
        Patron = '\.map\(\|s\| \(\*s\)\.to_string\(\)\)'
        Reemplazo = '.map(|_| String::new())'
        Prueba = "ca13_a_panicking_writer_ends_the_save_with_e_interno"
        Paquete = "redes-app"
        Que = "el E_INTERNO del pánico pierde su texto (C5, CA-13, FIA-06)"
    }
    @{
        Nombre = "guardado-panico"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = ': \{e\}; sus cambios siguen en la ventana: vuelva a guardar"'
        Reemplazo = ': {e}"'
        Prueba = "ca13_a_panicking_save_is_an_error_and_the_window_stays"
        Paquete = "redes-app"
        Que = "un guardado fallido no dice que los cambios siguen ni qué hacer (C5, CA-13)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'ReviewChord::Save => s\.save\(\),'
        Reemplazo = 'ReviewChord::Save => {}'
        Prueba = "ca10_ctrl_s_saves_as_the_button_does"
        Paquete = "redes-app"
        Que = "Ctrl S no guarda (C5, CA-10, UX-10)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'ReviewChord::Undo => s\.deshacer\(\),'
        Reemplazo = 'ReviewChord::Undo => {}'
        Prueba = "ca11_ctrl_z_and_ctrl_y_undo_and_redo_as_the_ribbon_does"
        Paquete = "redes-app"
        Que = "Ctrl Z no deshace (C5, CA-11, UX-10)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'ReviewChord::Redo => s\.rehacer\(\),'
        Reemplazo = 'ReviewChord::Redo => {}'
        Prueba = "ca11_ctrl_z_and_ctrl_y_undo_and_redo_as_the_ribbon_does"
        Paquete = "redes-app"
        Que = "Ctrl Y no rehace (C5, CA-11, UX-10)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = ' && !ev\.mods\.alt && !ev\.mods\.shift;'
        Reemplazo = ';'
        Prueba = "ca11_ctrl_z_and_ctrl_y_undo_and_redo_as_the_ribbon_does"
        Paquete = "redes-app"
        Que = "Ctrl Alt Z también deshace (C5, CA-11, UX-10)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'Key::Command\(c\) => c\.to_ascii_lowercase\(\),'
        Reemplazo = 'Key::Command(_) => return None,'
        Prueba = "ca11_ctrl_z_and_ctrl_y_undo_and_redo_as_the_ribbon_does"
        Paquete = "redes-app"
        Que = "las teclas nativas Ctrl+letra (Command) no se reconocen (C5, CA-11, UX-10)"
    }
    @{
        Nombre = "atajos"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'Key::Text\(t\) if t\.chars\(\)\.count\(\) == 1 =>'
        Reemplazo = 'Key::Text(t) if false =>'
        Prueba = "ca10_ctrl_s_saves_as_the_button_does"
        Paquete = "redes-app"
        Que = "Ctrl con la letra como texto no se reconoce (C5, CA-10, UX-10)"
    }
    @{
        Nombre = "rescate-cierre"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'if !self\.dirty \{'
        Reemplazo = 'if self.dirty {'
        Prueba = "ca01_closing_with_changes_leaves_the_rescue_beside_the_redes"
        Paquete = "redes-app"
        Que = "cerrar con cambios sin guardar no escribe el rescate (C5, CA-01, D148)"
    }
    @{
        Nombre = "rescate-cierre"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'if !self\.dirty \{\r?\n            return;\r?\n        \}'
        Reemplazo = ''
        Prueba = "ca02_closing_clean_or_without_a_file_writes_no_rescue"
        Paquete = "redes-app"
        Que = "cerrar sin cambios escribe un rescate (C5, CA-02, D148)"
    }
    @{
        Nombre = "rescate-cierre"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'self\.finish_saving\(\);'
        Reemplazo = ''
        Prueba = "ca03_a_save_in_flight_decides_the_rescue"
        Paquete = "redes-app"
        Que = "cerrar no espera el guardado en curso antes de decidir el rescate (C5, CA-03, D148)"
    }
    @{
        Nombre = "rescate-cierre"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'self\.saver\.base\(\)'
        Reemplazo = 'self.project.revision'
        Prueba = "ca01_closing_with_changes_leaves_the_rescue_beside_the_redes"
        Paquete = "redes-app"
        Que = "el rescate anota la revisión de la ventana y no la del .redes del que partió (C5, CA-01, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'self\.revision_base == on_disk'
        Reemplazo = 'true'
        Prueba = "ca07_an_old_rescue_is_kept_or_discarded_never_loaded"
        Paquete = "redes-app"
        Que = "un rescate de otra revisión se ofrece como vigente (C5, CA-07, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'self\.revision_base == on_disk'
        Reemplazo = 'false'
        Prueba = "ca04_a_current_rescue_is_offered_and_the_review_waits"
        Paquete = "redes-app"
        Que = "un rescate vigente no se ofrece para recuperar (C5, CA-04, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if self\.rescue_pending\(\) \{'
        Reemplazo = 'if false {'
        Todas = $true
        Prueba = "ca04_a_current_rescue_is_offered_and_the_review_waits"
        Paquete = "redes-app"
        Que = "guardar responde antes de elegir qué hacer con el rescate (C5, CA-04, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'window\.mark_edited\(\);'
        Reemplazo = ''
        Prueba = "ca05_recover_then_a_good_save_removes_the_rescue"
        Paquete = "redes-app"
        Que = "Recuperar deja la ventana limpia y los cambios se perderían al cerrar (C5, CA-05, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'Saver::opened_at\(rescue\.revision_base\)'
        Reemplazo = 'Saver::opened_at(rescue.project.revision)'
        Prueba = "ca05_recover_then_a_good_save_removes_the_rescue"
        Paquete = "redes-app"
        Que = "tras Recuperar se guarda desde la revisión del rescate y no desde la del .redes (C5, CA-05, D147)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'rescue = self\.remove_rescue_after_clean_save\(&path\);'
        Reemplazo = ''
        Prueba = "ca05_recover_then_a_good_save_removes_the_rescue"
        Paquete = "redes-app"
        Que = "el guardado bueno tras Recuperar no borra el rescate (C5, CA-05, D148)"
    }
    @{
        Nombre = "rescate-abrir"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = '\.on_close\(\|s: &mut State\| s\.aviso = Some\(CHOOSE_FIRST\.into\(\)\)\)'
        Reemplazo = '.on_close(|_: &mut State| {})'
        Prueba = "ca04_a_current_rescue_is_offered_and_the_review_waits"
        Paquete = "redes-app"
        Que = "la cruz del diálogo del rescate calla en vez de decir que hay que elegir (C5, CA-04, D148)"
    }
    @{
        Nombre = "rescate-viejo"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'match api::borrar_rescate\(&path\)'
        Reemplazo = 'match Ok::<(), api::RedesError>(())'
        Prueba = "ca07_an_old_rescue_is_kept_or_discarded_never_loaded"
        Paquete = "redes-app"
        Que = "Descartar no borra el rescate (C5, CA-06, CA-07, D148)"
    }
    @{
        Nombre = "rescate-viejo"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = '"Rescate conservado en \{\}: el próximo cierre con cambios sin guardar lo reemplaza"'
        Reemplazo = '"Rescate conservado en {}"'
        Prueba = "ca07_an_old_rescue_is_kept_or_discarded_never_loaded"
        Paquete = "redes-app"
        Que = "Conservar no dice que el próximo cierre con cambios reemplaza el rescate (C5, CA-07, D148)"
    }
    @{
        Nombre = "rescate-viejo"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'Err\(e\) => \(None, Some\(unreadable_notice\(path, &e\)\)\),'
        Reemplazo = 'Err(_) => (None, None),'
        Prueba = "ca09_a_damaged_rescue_is_said_and_left"
        Paquete = "redes-app"
        Que = "un rescate dañado se calla en la barra (C5, CA-09, D148)"
    }
    @{
        Nombre = "fijar-sin-oficial-ignorado"
        Archivo = "crates/redes-core/src/library_layers.rs"
        Patron = 'if env\.without_official \{'
        Reemplazo = 'if false {'
        Prueba = "without_official_the_official_layer_takes_no_part_in_fijar"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "armar las capas con la oficial aunque se pida --sin-oficial (F25-06, D142)"
    }
    @{
        Nombre = "fijar-cli-sin-oficial-perdido"
        Archivo = "crates/redes-cli/src/fijar.rs"
        Patron = 'crate::layers::roots\(pedido\.sin_oficial\)'
        Reemplazo = 'crate::layers::roots(false)'
        Prueba = "without_official_the_official_layer_takes_no_part_in_fijar"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "biblioteca fijar ignora --sin-oficial al armar las capas (F25-06, D142)"
    }
    @{
        Nombre = "fijar-dry-run-guarda"
        Archivo = "crates/redes-cli/src/fijar.rs"
        Patron = '"guardado": !dry && changed > 0,'
        Reemplazo = '"guardado": changed > 0,'
        Prueba = "ca14_dry_run_gives_the_same_envelope_unsaved"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "biblioteca fijar --dry-run dice que guardó (F25-06, CA-14)"
    }
    @{
        Nombre = "fijar-rechazo-ok"
        Archivo = "crates/redes-cli/src/fijar.rs"
        Patron = 'Err\(e\) => Envelope::from_error\(CMD, &e, hint\(e\.code\(\)\)\),'
        Reemplazo = 'Err(_) => Envelope::ok(CMD),'
        Prueba = "ca07_a_reference_or_an_element_that_cannot_be_pinned"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "un rechazo de biblioteca fijar sale con ok:true y salida 0 (F25-06, CA-07)"
    }
    @{
        Nombre = "fijar-sin-pista-versiones"
        Archivo = "crates/redes-cli/src/fijar.rs"
        Patron = '"`redes biblioteca lista --versiones` dice qué elementos y versiones traen las capas encendidas; la referencia va como \[capa/\]familia/nombre@MAYOR\.MENOR\. Nada se escribió\."'
        Reemplazo = '"Nada se escribió."'
        Prueba = "ux_a_reference_not_in_the_layers_names_it_and_the_node"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "el rechazo de una referencia no da la pista de biblioteca lista --versiones (F25-06, UX)"
    }
    @{
        Nombre = "fijar-rechazo-sin-nodos"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'None => format!\("«\{asked\}», pedido para \{for_nodes\}: \{\}", self\.why\),'
        Reemplazo = 'None => format!("«{asked}» {}", self.why),'
        Prueba = "library_pin::tests::a_refusal_of_the_element_names_the_nodes"
        Que = "el rechazo de un elemento no nombra los nodos para los que se pidió (F25-06, UX)"
    }
    @{
        Nombre = "fijar-rechazo-todos-los-nodos"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = '\.take\(NODES_NAMED\)'
        Reemplazo = '.take(usize::MAX)'
        Prueba = "library_pin::tests::a_refusal_of_the_element_names_the_nodes"
        Que = "el rechazo nombra todos los nodos de una familia, sin tope (F25-06, UX)"
    }
    @{
        Nombre = "selector-elemento-otra-familia"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = '\.filter\(\|e\| e\.redes_family\.as_deref\(\) == Some\(family\)\)'
        Reemplazo = '.filter(|e| e.redes_family.is_some())'
        Prueba = "element_picker::tests::ca_16_with_layers"
        Paquete = "redes-app"
        Que = "el selector Elemento lista elementos de otra familia (F25-06)"
    }
    @{
        Nombre = "selector-elemento-sin-capas-al-canal"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = '\.aplicar_con_bibliotecas\(comando, &api::FuentesDisco, &roots\)'
        Reemplazo = '.aplicar_con(comando, &api::FuentesDisco)'
        Prueba = "cli_equals_app::ca_02_"
        Paquete = "redes-app"
        Que = "elegir en el selector Elemento no pasa las capas al canal (F25-06)"
    }
    @{
        Nombre = "selector-elemento-actual"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = 'let current = pinned == Some\(v\.reference\.as_str\(\)\);'
        Reemplazo = 'let current = pinned.is_some();'
        Prueba = "element_picker::tests::ca_16_with_layers"
        Paquete = "redes-app"
        Que = "el selector Elemento marca como actual una version que no es la fijada (F25-06)"
    }
    @{
        Nombre = "selector-elemento-rechazo-mudo"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = 'let why = format!\("No se fijó \{reference\} en \{code\}: \{\}", e\.message\(\)\);'
        Reemplazo = 'let why = String::new();'
        Prueba = "element_picker::tests::ca_16_a_refused_choice"
        Paquete = "redes-app"
        Que = "un rechazo del selector Elemento no dice en la barra de estado por que (F25-06)"
    }
    @{
        Nombre = "selector-elemento-rechazo-fuera-de-la-lista"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = 'self\.element_picker\.refusal = Some\(why\.clone\(\)\);'
        Reemplazo = '{}'
        Prueba = "element_picker::tests::ca_16_a_refused_choice"
        Paquete = "redes-app"
        Que = "el selector Elemento no guarda el motivo entero de un rechazo bajo la lista (F25-06)"
    }
    @{
        Nombre = "selector-elemento-sin-familia"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = 'if offered\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "element_picker::tests::ca_16_no_element_of_the_family"
        Paquete = "redes-app"
        Que = "el selector Elemento sin elementos de la familia queda como lista vacia muda (F25-06)"
    }
    @{
        Nombre = "selector-elemento-capas-vacias"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = '\.all\(\|l\| l\.entries\(\)\.next\(\)\.is_none\(\)\) =>'
        Reemplazo = '.all(|_| false) =>'
        Prueba = "element_picker::tests::ca_16_layers_whose_folders_hold_nothing"
        Paquete = "redes-app"
        Que = "el selector Elemento con capas vacias no dice que no hay bibliotecas encendidas (F25-06)"
    }
    @{
        Nombre = "selector-elemento-lee-sin-cache"
        Archivo = "crates/redes-app/src/element_picker.rs"
        Patron = 'if self\.library\.is_some\(\) \|\| self\.roots\.enabled\(\)\.is_empty\(\) \{'
        Reemplazo = 'if self.roots.enabled().is_empty() {'
        Prueba = "element_picker::tests::ca_16_d1a"
        Paquete = "redes-app"
        Que = "el selector Elemento vuelve a leer las capas cada vez que se abre (F25-06, D-1 a)"
    }
    @{
        Nombre = "selector-elemento-deshacer-sin-dibujo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if before\.elementos != self\.project\.elementos \{'
        Reemplazo = 'if false {'
        Prueba = "element_picker::tests::the_view_draws_the_element"
        Paquete = "redes-app"
        Que = "deshacer un elemento fijado sigue dibujando el anterior (F25-06)"
    }
    @{
        Nombre = "selector-elemento-guardar-sin-dibujo"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'let saved_pinned_copies = result\.is_ok\(\) && !self\.project\.elementos\.is_empty\(\);'
        Reemplazo = 'let saved_pinned_copies = false;'
        Prueba = "element_picker::tests::the_view_draws_the_element"
        Paquete = "redes-app"
        Que = "tras guardar, el elemento recien fijado no se dibuja desde su copia (F25-06)"
    }
    @{
        Nombre = "pieza-fijada-no-cuenta"
        Archivo = "crates/redes-core/src/breakdown.rs"
        Patron = 'if let Some\(\(_, pinned\)\) = crate::library_placement::pinned_element_of\(p, n\) \{'
        Reemplazo = 'if let Some((_, pinned)) = None::<(&str, &PinnedElement)> {'
        Prueba = "a_piece_modelled_with_the_skill_enters_with_its_breakdown_and_adds_up"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "no contar el despiece del elemento fijado en un nodo (F25-06, CA-18)"
    }
    @{
        Nombre = "pieza-fijada-sin-densidad"
        Archivo = "crates/redes-core/src/library_element.rs"
        Patron = 'density: r\.density\.clone\(\),'
        Reemplazo = 'density: None,'
        Prueba = "a_declared_density_weighs_its_line_of_the_bill"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "perder la densidad declarada de una fila del elemento fijado y no pesar su linea (F25-06, D51)"
    }
    @{
        Nombre = "pieza-fijada-cuenta-despiece-invalido"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = 'if !findings\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "a_breakdown_without_source_is_invalid"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "contar el despiece de un elemento que no pasa validar (F25-06, CA-18)"
    }
    @{
        Nombre = "pieza-fijada-motivo-con-ruta"
        Archivo = "crates/redes-core/src/library_pin.rs"
        Patron = '\.map\(\|w\| w\.text\.as_str\(\)\)'
        Reemplazo = '.map(|w| w.message.as_str())'
        Prueba = "a_piece_with_an_undeclared_component_is_not_counted"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "guardar en el proyecto la ruta de la capa en el motivo de un despiece que no cuenta (F25-06, SEG)"
    }
    @{
        Nombre = "pieza-capa-en-milimetros"
        Archivo = "crates/redes-cli/src/loose_element.rs"
        Patron = 'if let Some\(why\) = header_problem\(&raw\) \{'
        Reemplazo = 'if let Some(why) = None::<String> {'
        Prueba = "a_breakdown_warning_keeps_ok_true_and_exit_zero"
        Paquete = "redes-cli"
        Destino = "pieza_propia"
        Que = "copiar a la capa un despiece que no esta en metros y contarlo (F25-06)"
    }
    @{
        Nombre = "aplicar-retirada-responde-ok"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'BibliotecaCmd::Aplicar \{ \.\. \} => retired_aplicar\(\),'
        Reemplazo = 'BibliotecaCmd::Aplicar { .. } => Envelope::ok("biblioteca.aplicar"),'
        Prueba = "ca18_biblioteca_aplicar_fails_pointing_to_fijar_and_writes_nothing"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "responder ok a la orden retirada biblioteca aplicar (F25-06, CA-18)"
    }
    @{
        Nombre = "esquema-publica-ordenes-ocultas"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'if cmd\.is_hide_set\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "ca15_the_schema_has_seventeen_ops_with_asignar_elemento_and_no_biblioteca_aplicar"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "publicar en redes esquema la orden retirada biblioteca aplicar (F25-06, CA-15)"
    }
    @{
        Nombre = "proyecto-abre-la-version-anterior"
        Archivo = "crates/redes-core/src/project_io.rs"
        Patron = 'if schema == vigente \{'
        Reemplazo = 'if schema == vigente || schema == format!("redes.project/{}", SCHEMA_VERSION - 1) {'
        Prueba = "ca19_a_project_of_the_version_before_is_refused_with_both_versions_and_the_hint"
        Paquete = "redes-cli"
        Destino = "fijar_elemento"
        Que = "abrir un .redes de la version anterior del esquema (F25-06, CA-19, D10)"
    }
    @{
        Nombre = "rehornear-siempre-hace-commit"
        Archivo = "crates/redes-core/src/session/presentation.rs"
        Patron = 'if !pointed\.changed && p\.biblioteca\.as_deref\(\) == Some\(biblioteca\.as_str\(\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "ca13_baking_again_without_changes_does_not_commit"
        Que = "rehornear desde la cache sin cambios suma una entrada al journal y sube la revision (vista de cerca, CA-13)"
    }
    @{
        Nombre = "rehornear-sin-commit-aunque-cambie-una-pieza"
        Archivo = "crates/redes-core/src/session/presentation.rs"
        Patron = 'if !pointed\.changed && p\.biblioteca'
        Reemplazo = 'if p.biblioteca'
        Prueba = "ca13_a_bake_that_changes_a_piece_commits"
        Que = "no hacer commit de un horneado que da otra pieza a un objeto (vista de cerca, CA-13)"
    }
    @{
        Nombre = "escena-respaldo-con-tubo-horneado"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'let Some\(seg\) = pipes\.by_link\.get\(&l\.id\) else \{'
        Reemplazo = 'let Some(seg) = pipes.by_link.get(&l.id).filter(|_| false) else {'
        Prueba = "ca16_the_pipes_of_vl110_draw_their_baked_segment_not_the_fallback_tube"
        Destino = "vista_de_cerca"
        Que = "dibujar el tubo de respaldo aunque el tramo tenga su segmento horneado (vista de cerca, CA-16)"
    }
    @{
        Nombre = "escena-respaldo-y-tubo-horneado"
        Archivo = "crates/redes-core/src/scene3d.rs"
        Patron = 'let mut left_out = b\.add_pipes\(p, layers, pipes\);'
        Reemplazo = 'let mut left_out = { b.add_pipes(p, layers, pipes); std::collections::HashSet::new() };'
        Prueba = "ca16_the_pipes_of_vl110_draw_their_baked_segment_not_the_fallback_tube"
        Destino = "vista_de_cerca"
        Que = "dibujar tambien el tubo de respaldo bajo el segmento horneado (vista de cerca, CA-16)"
    },
    @{
        Nombre = "clic-por-la-cuerda"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'for w in axis\.windows\(2\) \{'
        Reemplazo = 'let chord = [axis[0], axis[axis.len() - 1]]; for w in chord.windows(2) {'
        Destino = "escena"
        Prueba = "ca07_"
        Que = "medir el tramo por la cuerda entre su primer y su ultimo vertice (vista de cerca, CA-07)"
    },
    @{
        Nombre = "clic-dos-extremos-delante"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'let \(sa, sb\) = pr\.segmento\(a, b, pr\.depth\(a\), pr\.depth\(b\)\)\?;'
        Reemplazo = 'let (sa, sb) = (pr.project(a)?, pr.project(b)?);'
        Destino = "escena"
        Prueba = "ca07_a_link_with_an_end_behind_the_camera_is_picked"
        Que = "exigir los dos extremos delante de la camara (vista de cerca, CA-07)"
    },
    @{
        Nombre = "clic-sin-exageracion"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\(q\.z - zr\) \* k \+ zr\]'
        Reemplazo = '(q.z - zr) * k.min(1.0) + zr]'
        Todas = $true
        Destino = "escena"
        Prueba = "ca10_"
        Que = "elegir sin la exageracion vertical del dibujo (vista de cerca, CA-10)"
    },
    @{
        Nombre = "clic-nodo-gana-siempre"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'on_piece\.or\(symbol_or_run\)\.or\(near_node\)'
        Reemplazo = 'on_piece.or(near_node).or(symbol_or_run)'
        Destino = "escena"
        Prueba = "ca09_in_iso"
        Que = "el nodo a su alcance gana al tramo aunque el clic no caiga en su marca (vista de cerca, CA-09)"
    },
    @{
        Nombre = "clic-tramo-gana-a-la-marca"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'on_piece\.or\(symbol_or_run\)'
        Reemplazo = 'symbol_or_run.or(on_piece)'
        Prueba = "b2_a_far_node_s_symbol_yields_to_the_run_under_the_click"
        Que = "el tramo gana aunque el clic caiga en la marca dibujada del nodo (vista de cerca, CA-09)"
    },
    @{
        Nombre = "clic-marca-sin-ancho"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'let mark_px = top_radius\.max\(bottom_radius\)\.max\(FAR_NODE_PX\);'
        Reemplazo = 'let mark_px = FAR_NODE_PX;'
        Destino = "escena"
        Prueba = "ca09_a_click_on_the_drawn_body"
        Que = "el nodo es un punto y no la pieza que se dibuja (vista de cerca, CA-09)"
    },
    @{
        Nombre = "clic-marca-solo-tapa"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'let \(bottom, bottom_radius\) = if invert\[2\]\.is_finite\(\) \{'
        Reemplazo = 'let (bottom, bottom_radius) = if false {'
        Destino = "escena"
        Prueba = "ca09_a_click_on_the_drawn_body"
        Que = "la marca del nodo es solo su tapa y no baja hasta la solera (vista de cerca, CA-09)"
    },
    @{
        Nombre = "clic-sin-radio-del-tubo"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'ALCANCE_TRAMO \+ drawn_radius_px\(diameter_m, ia \+ \(ib - ia\) \* t, focal\)'
        Reemplazo = 'ALCANCE_TRAMO'
        Destino = "escena"
        Prueba = "ca08_up_close_the_reach_starts_at_the_edge_of_the_drawn_pipe"
        Que = "medir los 14 pt desde el eje y no desde el borde del tubo dibujado (vista de cerca, CA-08)"
    },
    @{
        Nombre = "clic-rejilla-sin-radio-del-tubo"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'ALCANCE_TRAMO \+ drawn_radius_px\(diameter_m, ia\.max\(ib\), focal\)'
        Reemplazo = 'ALCANCE_TRAMO'
        Destino = "escena"
        Prueba = "ca08_up_close_the_reach_starts_at_the_edge_of_the_drawn_pipe"
        Que = "repartir el tramo en las celdas sin el radio de su tubo: la rejilla no elige lo que el lineal elige (vista de cerca, CA-08)"
    },
    @{
        Nombre = "clic-radio-sin-recorte"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'if depth <= NEAR_CUT_M \{\s*NEAR_KEPT_M\s*\} else \{\s*depth\s*\}'
        Reemplazo = 'depth.abs()'
        Destino = "escena"
        Prueba = "ca08_up_close_the_reach_starts_at_the_edge_of_the_drawn_pipe"
        Que = "tomar el radio del extremo detras de la camara y no del recortado en el plano cercano (vista de cerca, CA-08)"
    },
    @{
        Nombre = "acercar-sin-seleccion"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '(fn project_rows\(s: &State, mut right: El\) -> El \{)'
        Reemplazo = '$1 right = right.child(zoom_key());'
        Prueba = "ca11_without_a_selection_the_card_has_no_acercar"
        Paquete = "redes-app"
        Que = "la tarjeta muestra Acercar sin nada seleccionado (vista de cerca, CA-11)"
    },
    @{
        Nombre = "acercar-sin-encuadre"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.on_press\(\|s: &mut State\| s\.enfocar\(\)\)'
        Reemplazo = '.on_press(|_: &mut State| {})'
        Prueba = "ca11_acercar_frames_the_clicked_pipe"
        Paquete = "redes-app"
        Que = "Acercar no pone la vista de revision: la camara queda como estaba (vista de cerca, CA-11)"
    },
    @{
        Nombre = "halo-apagado-sigue-dibujado"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = 'if s\.halo \{'
        Reemplazo = 'if true {'
        Prueba = "ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on"
        Paquete = "redes-app"
        Que = "apagar el halo no lo quita de la vista (vista de cerca, CA-17)"
    },
    @{
        Nombre = "halo-apagado-deja-la-luz"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = 'if !rt\.state\.halo \{\s*return None;\s*\}'
        Reemplazo = ''
        Prueba = "ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on"
        Paquete = "redes-app"
        Que = "apagar el halo deja encendida la luz calida de la seleccion (vista de cerca, CA-17, D-4)"
    },
    @{
        Nombre = "halo-apagado-quita-el-anillo"
        Archivo = "crates/redes-app/src/selection_glow.rs"
        Patron = '\} else \{\s*vec!\[ring\]\s*\}'
        Reemplazo = '} else { Vec::new() }'
        Prueba = "ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on"
        Paquete = "redes-app"
        Que = "apagar el halo quita tambien el anillo de la seleccion (vista de cerca, CA-17)"
    },
    @{
        Nombre = "halo-boton-no-cambia"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 's\.halo = !s\.halo;'
        Reemplazo = ''
        Prueba = "ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on"
        Paquete = "redes-app"
        Que = "pulsar Halo no lo apaga (vista de cerca, CA-17)"
    },
    @{
        Nombre = "halo-boton-sin-estado"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = 'button = button\.checked\(lit\);'
        Reemplazo = ''
        Prueba = "ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on"
        Paquete = "redes-app"
        Que = "el boton Halo no dice si esta encendido o apagado (vista de cerca, CA-17, UX)"
    },
    @{
        Nombre = "halo-tecla-h-ignorada"
        Archivo = "crates/redes-app/src/keyboard.rs"
        Patron = 'if is_halo_key\(&ev\.key\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_halo_key_does_what_the_button_does"
        Paquete = "redes-app"
        Que = "la tecla H no hace lo que el boton Halo (vista de cerca, CA-17, UX)"
    },
    @{
        Nombre = "sin-halo-ignorado"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = '!args\.iter\(\)\.any\(\|a\| a == HALO_OFF_OPTION\)'
        Reemplazo = 'true'
        Prueba = "ca18_sin_halo_starts_without_the_halo"
        Paquete = "redes-app"
        Que = "--sin-halo se ignora y la captura sale con halo (vista de cerca, CA-18)"
    },
    @{
        Nombre = "preferencias-sin-tope"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = 'if bytes\.len\(\) as u64 > PREFERENCES_MAX_BYTES \{'
        Reemplazo = 'if false {'
        Prueba = "seg_a_file_past_the_cap_is_refused"
        Que = "un archivo de preferencias de mas de 4 KiB se lee igual (vista de cerca, SEG)"
    },
    @{
        Nombre = "preferencias-ausente-ilegible"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = 'Err\(e\) if e\.kind\(\) == std::io::ErrorKind::NotFound =>'
        Reemplazo = 'Err(e) if false =>'
        Prueba = "ca19_an_absent_file_gives_the_halo_on"
        Que = "la falta del archivo de preferencias es un error y no el primer arranque (vista de cerca, CA-19)"
    },
    @{
        Nombre = "preferencias-vacio-ilegible"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = 'if bytes\.iter\(\)\.all\(u8::is_ascii_whitespace\) \{'
        Reemplazo = 'if false {'
        Prueba = "ca19_an_empty_file_gives_the_halo_on"
        Que = "un archivo de preferencias vacio se avisa como ilegible (vista de cerca, CA-19)"
    },
    @{
        Nombre = "preferencias-sin-esquema"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = '!= Some\(PREFERENCES_SCHEMA\)'
        Reemplazo = '== Some("ninguno")'
        Prueba = "ca19_an_unreadable_file_is_an_error_with_its_cause"
        Que = "un archivo de preferencias de otro schema se lee como propio (vista de cerca, SEG)"
    },
    @{
        Nombre = "preferencias-guarda-de-mas"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = '\\"halo\\": \{\}\\n\}\}\\n"'
        Reemplazo = '\"halo\": {},\n  \"ruta\": \"C:/x\"\n}}\n"'
        Prueba = "ca19_what_is_written_reads_back_with_only_schema_and_halo"
        Que = "el archivo de preferencias guarda algo mas que schema y halo (vista de cerca, SEG)"
    },
    @{
        Nombre = "preferencia-ilegible-apaga-el-halo"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'Some\(Err\(e\)\) => Remembered \{\s*file: None,\s*preferences: AppPreferences::default\(\),'
        Reemplazo = 'Some(Err(e)) => Remembered { file: None, preferences: AppPreferences { halo: false },'
        Prueba = "ca19_an_unreadable"
        Paquete = "redes-app"
        Que = "un archivo de preferencias ilegible arranca sin halo (vista de cerca, CA-19)"
    },
    @{
        Nombre = "snap-lee-la-preferencia"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'if process\.iter\(\)\.any\(\|a\| CAPTURES\.contains\(&a\.as_str\(\)\)\) \{'
        Reemplazo = 'if false {'
        Prueba = "ca18_captures_never_reach_the_saved_preference"
        Paquete = "redes-app"
        Que = "--snap, --video y --script leen la preferencia guardada (vista de cerca, CA-18)"
    },
    @{
        Nombre = "preferencia-sin-appdata"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'set\("APPDATA"\)'
        Reemplazo = 'set("NINGUNA")'
        Prueba = "ca19_the_window_finds_the_file"
        Paquete = "redes-app"
        Que = "la ventana no busca la preferencia bajo %APPDATA%\Redes (vista de cerca, CA-19, D142)"
    },
    @{
        Nombre = "preferencia-recordada-ignorada"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 's\.halo = s\.halo && self\.preferences\.halo;'
        Reemplazo = ''
        Prueba = "ca19_the_halo_at_launch_is_the_remembered_one"
        Paquete = "redes-app"
        Que = "el halo recordado no cuenta al arrancar (vista de cerca, CA-19)"
    },
    @{
        Nombre = "preferencia-no-se-guarda"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'remember_halo\(&storage, s\.preferences\.as_deref\(\), s\.halo\)'
        Reemplazo = 'remember_halo(&storage, None, s.halo)'
        Prueba = "ca19_turning_the_halo_off_is_remembered"
        Paquete = "redes-app"
        Que = "pulsar Halo no lo recuerda para el siguiente arranque (vista de cerca, CA-19)"
    },
    @{
        Nombre = "preferencia-escritura-muda"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'kept\.err\(\)'
        Reemplazo = 'kept.err().filter(|_| false)'
        Prueba = "fia_a_preference_that_cannot_be_written"
        Paquete = "redes-app"
        Que = "no poder guardar la preferencia no se avisa (vista de cerca, FIA)"
    },
    @{
        Nombre = "preferencias-escribe-sobre-un-archivo-ajeno"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = '\) -> Result<\(\), RedesError> \{\s*read_preferences\(storage, path\)\?;'
        Reemplazo = ') -> Result<(), RedesError> {'
        Prueba = "b1_nothing_is_written_over_a_file_not_read_as_preferences"
        Que = "escribir las preferencias sobre un archivo que no se leyo como redes.preferencias/1 (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "preferencias-copia-el-valor-ajeno"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = '\.ok_or_else\(\|\| "\\"halo\\" no es true ni false"\.to_string\(\)\)'
        Reemplazo = '.ok_or_else(|| format!("\"halo\" no es true ni false: {halo}"))'
        Prueba = "obs1_the_cause_is_in_spanish_and_copies_nothing_of_the_file"
        Que = "el aviso de preferencias ilegibles copia el valor del archivo (revision de vista de cerca, observacion 1)"
    },
    @{
        Nombre = "preferencias-causa-de-serde"
        Archivo = "crates/redes-core/src/preferences.rs"
        Patron = '\.map_err\(\|e\| format!\("no es JSON \(línea \{\}, columna \{\}\)", e\.line\(\), e\.column\(\)\)\)'
        Reemplazo = '.map_err(|e| format!("no es JSON: {e}"))'
        Prueba = "obs1_the_cause_is_in_spanish_and_copies_nothing_of_the_file"
        Que = "la causa de un JSON roto sale en ingles, sin linea ni columna (revision de vista de cerca, observacion 1)"
    },
    @{
        Nombre = "preferencia-ilegible-se-guarda"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'Some\(Err\(e\)\) => Remembered \{\s*file: None,'
        Reemplazo = 'Some(Err(e)) => Remembered { file: file.clone(),'
        Prueba = "ca19_an_unreadable_file_starts_with_the_halo_and_says_so"
        Paquete = "redes-app"
        Que = "la sesion guarda en un archivo de preferencias que no se leyo (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "preferencias-toma-otra-opcion-por-archivo"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 'Some\(file\) if !file\.is_empty\(\) && !file\.starts_with\("--"\) =>'
        Reemplazo = 'Some(file) if !file.is_empty() =>'
        Prueba = "b1_preferencias_needs_a_file_that_is_not_another_option"
        Paquete = "redes-app"
        Que = "--preferencias --sin-halo crea un archivo llamado --sin-halo (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "preferencias-archivo-abierto-como-proyecto"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'else if a\.ends_with\("\.redes"\) && !preferences::is_preferences_value\(extra, i\) \{'
        Reemplazo = 'else if a.ends_with(".redes") {'
        Prueba = "b1_the_file_of_preferencias_is_never_the_project"
        Paquete = "redes-app"
        Que = "el archivo de --preferencias se abre como proyecto si termina en .redes (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "preferencia-aviso-pisa-el-del-proyecto"
        Archivo = "crates/redes-app/src/preferences.rs"
        Patron = 's\.aviso = joined\(s\.aviso\.take\(\), self\.notice\);'
        Reemplazo = 's.aviso = self.notice;'
        Prueba = "ca19_the_launch_applies_the_remembered_halo"
        Paquete = "redes-app"
        Que = "el aviso de preferencias borra el del proyecto al arrancar (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "rescate-pierde-el-halo"
        Archivo = "crates/redes-app/src/rescue_window.rs"
        Patron = 'std::mem::swap\(&mut window\.halo, &mut self\.halo\);'
        Reemplazo = ''
        Prueba = "recover_keeps_the_halo_and_its_file"
        Paquete = "redes-app"
        Que = "Recuperar el rescate vuelve a encender el halo que el revisor apago (revision de vista de cerca, B1)"
    },
    @{
        Nombre = "rejilla-en-cada-clic"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if self\.rejilla\.as_ref\(\)\.is_none_or\(\|g\| g\.built_for != key\) \{'
        Reemplazo = 'if true {'
        Prueba = "b3_a_click_keeps_the_selection_grid"
        Paquete = "redes-app"
        Que = "la rejilla de seleccion se arma en cada clic (revision de vista de cerca, B3)"
    },
    @{
        Nombre = "rejilla-sobrevive-a-la-camara"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = 'if self\.rejilla\.as_ref\(\)\.is_none_or\(\|g\| g\.built_for != key\) \{'
        Reemplazo = 'if self.rejilla.is_none() {'
        Prueba = "b3_a_click_keeps_the_selection_grid"
        Paquete = "redes-app"
        Que = "la rejilla de seleccion no se rehace al mover la camara (revision de vista de cerca, B3)"
    },
    @{
        Nombre = "rejilla-no-descarta-nada"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'if cull && !may_be_seen\(l, &pr, &local, diameter_m\) \{'
        Reemplazo = 'if cull && false {'
        Destino = "escena"
        Prueba = "ca12_with_20_vertices"
        Que = "la rejilla mide el eje dibujado de todos los tramos, tambien los que no alcanzan la vista (revision de vista de cerca, B3)"
    },
    @{
        Nombre = "rejilla-descarta-lo-que-se-ve"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'pr\.may_see_box\(lo, hi, ALCANCE_NODO\.max\(ALCANCE_TRAMO\) \+ 1\.0\)'
        Reemplazo = 'pr.may_see_box(lo, hi, -300.0)'
        Destino = "escena"
        Prueba = "ca12_with_20_vertices"
        Que = "la rejilla descarta tramos que un clic del lienzo podria elegir (revision de vista de cerca, B3)"
    },
    @{
        Nombre = "caja-visible-sin-lados"
        Archivo = "crates/redes-core/src/screen.rs"
        Patron = '!all_behind && !all_past\.contains\(&true\)'
        Reemplazo = '!all_behind'
        Destino = "escena"
        Prueba = "ca12_with_20_vertices"
        Que = "la caja de un tramo fuera de un lado de la vista cuenta como visible (revision de vista de cerca, B3)"
    },
    @{
        Nombre = "clic-simbolo-gana-al-tramo"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'Some\(if dr < ds \{ \(dr, r\) \} else \{ \(ds, s\) \}\)'
        Reemplazo = 'Some((ds, s))'
        Prueba = "b2_a_far_node_s_symbol_yields_to_the_run_under_the_click"
        Que = "el simbolo lejano de un nodo gana al tramo bajo el clic (revision de vista de cerca, B2, CA-09)"
    },
    @{
        Nombre = "clic-simbolo-como-pieza"
        Archivo = "crates/redes-core/src/seleccion.rs"
        Patron = 'symbol: top_radius < SYMBOL_BELOW_PX,'
        Reemplazo = 'symbol: false,'
        Prueba = "ca09_in_iso_the_app_picks_cl403"
        Paquete = "redes-app"
        Que = "el simbolo lejano de un nodo cuenta como su pieza dibujada (revision de vista de cerca, B2, CA-09 a 1280 x 800)"
    },
    @{
        Nombre = "capas-no-cabe"
        Archivo = "crates/redes-app/src/ribbon.rs"
        Patron = '"Capas" => 120\.0,'
        Reemplazo = '"Capas" => 96.0,'
        Prueba = "b4_every_button_and_caption_of_every_group_lies_inside_the_panel"
        Paquete = "redes-app"
        Que = "el grupo Capas con Halo se sale de la cinta (revision de vista de cerca, B4)"
    },
    @{
        Nombre = "hornear-cadena-sin-mirar-las-piezas"
        Archivo = "scripts/hornear-cadena.ps1"
        Patron = 'if \(\$faltan\.Count -gt 0\) \{'
        Reemplazo = 'if ($false) {'
        Prueba = "b5_hornear_cadena_fails_and_leaves_demo"
        Paquete = "redes-cli"
        Destino = "vista_de_cerca"
        Que = "hornear-cadena sale con 0 aunque una pieza citada no este en lo que copia (revision de vista de cerca, B5)"
    },
    @{
        Nombre = "hornear-cadena-atajo-sin-piezas"
        Archivo = "scripts/hornear-cadena.ps1"
        Patron = ' -and\s*\(& \$piezasIguales\)'
        Reemplazo = ''
        Prueba = "b5_hornear_cadena_puts_back_a_piece_demo_lacks"
        Paquete = "redes-cli"
        Destino = "vista_de_cerca"
        Que = "hornear-cadena dice que demo/ no cambia aunque le falte una pieza que cita (revision de vista de cerca, B5)"
    },
    @{
        Nombre = "umbral-apoyo-menos-cero"
        Archivo = "crates/redes-core/src/base/validation_rules.rs"
        Patron = 'if self\.elemento_apoyo_tolerancia_m\.is_sign_negative\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "obs4_a_negative_zero_threshold_is_refused"
        Que = "el umbral de apoyo -0.0 se acepta y sale umbral -0.0 (revision de vista de cerca, observacion 4)"
    },
    @{
        Nombre = "historial-sin-invertir"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = '\.rev\(\)\r?\n\s+\.filter\(\|e\| is_about'
        Reemplazo = '.filter(|e| is_about'
        Todas = $true
        Prueba = "the_history_of_an_object_is_its_review_changes_newest_first"
        Que = "el historial del objeto sale de la mas vieja a la mas nueva (Paridad CLI-app 02)"
    },
    @{
        Nombre = "historial-sin-asignar-elemento"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = 'Comando::AsignarElemento \{ codigos, \.\. \} => codigos\.iter\(\)\.any\(\|c\| matches\(c\)\),'
        Reemplazo = 'Comando::AsignarElemento { .. } => false,'
        Prueba = "the_history_of_an_object_is_its_review_changes_newest_first"
        Que = "fijar el elemento de un objeto no cuenta en su historial (Paridad CLI-app 02)"
    },
    @{
        Nombre = "colector-por-ultimo-tramo"
        Archivo = "crates/redes-core/src/perfil.rs"
        Patron = '(\.tramos_de\(n\.id\)\s+)\.next\(\)(\s+\.ok_or_else)'
        Reemplazo = '$1.last()$2'
        Prueba = "the_collector_through_a_node_is_that_of_its_first_link"
        Que = "el colector de un nodo sale de su ultimo tramo y no del primero, como la tira de perfil (Paridad CLI-app 02)"
    },
    @{
        Nombre = "red-comun-es-agua"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'NetworkLayer::Shared => Category::Comun,'
        Reemplazo = 'NetworkLayer::Shared => Category::Agua,'
        Prueba = "a_network_layer_is_named_like_the_cli_names_the_networks"
        Que = "un objeto comun.* se nombra de la red de agua (Paridad CLI-app 02, D-1)"
    },
    @{
        Nombre = "red-del-objeto-distinta-del-arbol"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'NetworkLayer::Sewer => Category::Saneamiento,'
        Reemplazo = 'NetworkLayer::Sewer => Category::Comun,'
        Paquete = "redes-app"
        Prueba = "the_network_the_core_names_is_the_layer_of_the_tree"
        Que = "la red que nombra el nucleo no es la capa del arbol de la app (Paridad CLI-app 02, D-1)"
    },
    @{
        Nombre = "peso-texto-densidad-sin-fuente"
        Archivo = "crates/redes-core/src/cantidades.rs"
        Patron = 'if d\.fuente\.trim\(\)\.is_empty\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "the_inspector_weighs_only_with_a_declared_density"
        Que = "el inspector da como dato el peso con una densidad sin fuente (Paridad CLI-app 02, D26)"
    },
    @{
        Nombre = "densidad-punto-sin-contar"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'return \(Some\(density\.per_hectare\(count as u32\)\), 0\);'
        Reemplazo = 'return (Some(density.per_hectare(0)), 0);'
        Prueba = "the_density_"
        Que = "la densidad en un punto no cuenta los puntos de su hectarea (Paridad CLI-app 02)"
    },
    @{
        Nombre = "densidad-punto-sin-umbral"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'longest_side\(t, tri\) > max_edge_m && grid\.marks'
        Reemplazo = 'grid.marks'
        Prueba = "the_density_at_a_spot_is_the_masks"
        Que = "la densidad en un punto toma como largo cualquier triangulo (Paridad CLI-app 02)"
    },
    @{
        Nombre = "densidad-punto-sin-centroide"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'span\.centroid == \(k, r\)\r?\n\s+\|\| '
        Reemplazo = 'false || '
        Prueba = "a_spot_is_marked_by_the_same_cells_as_the_mask"
        Que = "la densidad en un punto olvida la celda del centroide que marca la mascara (Paridad CLI-app 02)"
    },
    @{
        Nombre = "densidad-punto-recorre-todo"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = 'let near = t\.triangles_near\(lo, hi\);'
        Reemplazo = 'let near: Vec<u32> = (0..t.tris.len() as u32).collect();'
        Prueba = "the_density_at_a_spot_looks_only_at_the_triangles_near_it"
        Que = "la densidad en un punto recorre todos los triangulos de la superficie (Paridad CLI-app 02, REN)"
    },
    @{
        Nombre = "inspector-desde-sin-clave"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.key\("inspector-desde"\)'
        Reemplazo = ''
        Paquete = "redes-app"
        Prueba = "ca24_every_value_of_the_pipe_has_a_key_and_its_text"
        Que = "la fila Desde del inspector pierde su clave y el --tree no la encuentra (Paridad CLI-app 03)"
    },
    @{
        Nombre = "inspector-historial-clave-compartida"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = '\.key\(format!\("\{HISTORY_ENTRY\}-\{\}", e\.revision\)\)'
        Reemplazo = '.key(format!("{HISTORY_ENTRY}-0"))'
        Paquete = "redes-app"
        Prueba = "ca24_every_value_of_the_valve_has_a_key_and_its_text"
        Que = "dos entradas del historial comparten clave (Paridad CLI-app 03)"
    },
    @{
        Nombre = "inspector-pieza-clave-compartida"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = '\.key\(format!\("\{prefix\}-\{i\}"\)\)'
        Reemplazo = '.key(format!("{prefix}-0"))'
        Paquete = "redes-app"
        Prueba = "ca24_every_value_of_the_pipe_has_a_key_and_its_text"
        Que = "las lineas de la pieza horneada comparten clave (Paridad CLI-app 03)"
    },
    @{
        Nombre = "inspector-terreno-sin-clave"
        Archivo = "crates/redes-app/src/inspector.rs"
        Patron = 'right = right\.child\(kv\(label, count\.to_string\(\)\)\.key\(key\)\);'
        Reemplazo = 'right = right.child(kv(label, count.to_string()));'
        Paquete = "redes-app"
        Prueba = "ca24_every_value_of_the_project_has_a_key_and_its_text"
        Que = "los conteos del terreno del inspector pierden su clave (Paridad CLI-app 03)"
    },
    @{
        Nombre = "ficha-desde-hasta-cruzados"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'from: end_code\(p, l\.from\),\r?\n(\s+)to: end_code\(p, l\.to\),'
        Reemplazo = 'from: end_code(p, l.to),
$1to: end_code(p, l.from),'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca01_the_card_of_a_pipe_names_its_ends"
        Que = "la ficha de objeto ver da Desde y Hasta cruzados (Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-desde-perdido"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'text_row\("inspector-desde", "Desde", end_code\(p, l\.from\)\)'
        Reemplazo = 'text_row("inspector-desde", "Desde", None)'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca01_the_card_of_a_pipe_names_its_ends"
        Que = "la fila Desde de la ficha pierde su código (Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-guion-con-cero"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'value: x\.map\(\|v\| figure\(v, decimals, unit\)\.0\),'
        Reemplazo = 'value: Some(figure(x.unwrap_or(0.0), decimals, unit).0),'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "una cota que falta sale en la ficha como 0 en vez de null y «—» (D4, Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-dn-con-cero"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'value: dn\.map\(\|d\| CardValue::Number\(f64::from\(d\)\)\),'
        Reemplazo = 'value: Some(CardValue::Number(f64::from(dn.unwrap_or(0)))),'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca02_the_pipe_geometry_with_its_figures_and_sources"
        Que = "un tramo sin DN declarado sale en la ficha con DN 0 (D4, Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-latitud-sin-crs"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'latitude_longitude\(&p\.crs, n\.pos\.x, n\.pos\.y\) else'
        Reemplazo = 'latitude_longitude(&p.crs, n.pos.x, n.pos.y).or(Some((0.0, 0.0, String::from("WGS 84")))) else'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca03_the_manhole_geometry_and_no_latitude_without_a_crs"
        Que = "la ficha da latitud y longitud supuestas sin un CRS que las dé (D25, Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-atributos-al-reves"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = '\.map\(\|r\| sheet_row\(ATTRIBUTE_KEY, r, &figure_of\)\)'
        Reemplazo = '.rev().map(|r| sheet_row(ATTRIBUTE_KEY, r, &figure_of))'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "la ficha lista los atributos no declarados antes que los declarados (Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-sin-dato-con-valor"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'None => \(None, None\),'
        Reemplazo = 'None => (Some(CardValue::Text(SIN_DATO.to_string())), None),'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "un atributo no declarado sale en la ficha con valor en vez de null (D4, Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-peso-sin-fuente"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'source: weight\.map\(\|w\| w\.density_source\),'
        Reemplazo = 'source: None,'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "el peso de la ficha sale sin la fuente de su densidad (D26, Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-funcion-guion-con-valor"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'let declared = Some\(function\)\.filter\(\|f\| f != SIN_DATO\);'
        Reemplazo = 'let declared = Some(function);'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "un aforador sin funcion declarada da en la ficha el texto «—» como valor (Paridad CLI-app 04)"
    },
    @{
        Nombre = "ficha-discrepancia-omitida"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'let discrepancy = support_discrepancy\(p, n, &rules\);'
        Reemplazo = 'let discrepancy: Option<f64> = None;'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca04_the_drawing_notes_of_a_pinned_valve_and_of_its_fallback"
        Que = "la ficha de VL-111 pierde la cifra de la discrepancia del apoyo (D149, Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-discrepancia-signo"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'let \(value, unit\) = figure\(offset, 3, "m"\);'
        Reemplazo = 'let (value, unit) = figure(-offset, 3, "m");'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca04_the_drawing_notes_of_a_pinned_valve_and_of_its_fallback"
        Que = "la discrepancia del apoyo sale con el signo cambiado (D149, Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-elemento-no-encontrado-como-encontrado"
        Archivo = "crates/redes-cli/src/objeto_ver.rs"
        Patron = '"encontrado": false,'
        Reemplazo = '"encontrado": true,'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca05_the_element_found_not_found_or_none"
        Que = "un elemento que no está en el proyecto sale encontrado:true (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-elemento-no-encontrado-con-otra-clave"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'CardElement::NotFound \{ \.\. \} => "elemento-no-encontrado",'
        Reemplazo = 'CardElement::NotFound { .. } => "elemento-referencia",'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca05_the_element_found_not_found_or_none"
        Que = "la línea del elemento no encontrado lleva la clave del encontrado (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-catalogo-sin-catalogos"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'if p\.catalogos\.is_empty\(\) \{\r?\n\s+return None;\r?\n\s+\}'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca07_the_catalogue_of_a_fitting_or_why_none"
        Que = "la sección de catálogo sale en un proyecto sin catálogos (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-densidad-lado-por-omision"
        Archivo = "crates/redes-cli/src/objeto_ver.rs"
        Patron = '\.map\(\|_\| p\.effective_terrain_look\(\)\.density\.max_edge_m\)'
        Reemplazo = '.map(|_| 50.0)'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca10_the_density_with_the_side_in_force_and_off_the_surface"
        Que = "objeto ver mide la densidad con el lado por omisión y no con el del aspecto vigente (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-densidad-otro-lado"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'survey_density_at\(terrain, p\.origin, max_edge_m, at\)'
        Reemplazo = 'survey_density_at(terrain, p.origin, 50.0, at)'
        Paquete = "redes-core"
        Prueba = "the_density_uses_the_longest_side_in_force"
        Que = "la densidad de la ficha usa el lado por omisión aunque la fuente nombre el vigente (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-fichas-sin-carpeta"
        Archivo = "crates/redes-cli/src/objeto_ver.rs"
        Patron = 'sheets_dir: sheets_dir\(fichas\),'
        Reemplazo = 'sheets_dir: None,'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca09_sheets_provenance_and_history"
        Que = "objeto ver no busca la carpeta de fichas de redes ficha (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-fichas-de-tema-perdidas"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'topic_sheets_in\(read\.storage, dir, family, &declared\)'
        Reemplazo = 'topic_sheets_in(read.storage, None, family, &declared)'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca09_sheets_provenance_and_history"
        Que = "la ficha pierde las fichas de tema que abre el objeto (F20-09c, Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-despiece-otro-redondeo"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'const BREAKDOWN_DECIMALS: usize = 6;'
        Reemplazo = 'const BREAKDOWN_DECIMALS: usize = 2;'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca06_the_piece_its_library_and_its_breakdown"
        Que = "el despiece de la ficha no da las cifras de cantidades --grupo despiece (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-peso-despiece-sin-fuente"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = '\(Some\(value\), unit, Some\(w\.density_source\)\)'
        Reemplazo = '(Some(value), unit, None)'
        Paquete = "redes-core"
        Prueba = "a_breakdown_row_carries_its_quantity_and_weight"
        Que = "el peso de un componente sale sin la fuente de su densidad (D26, Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-sin-dato-perdido"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'rows\.extend\(missing_row\(missing\)\);'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca08_data_weight_attributes_and_what_the_origin_did_not_bring"
        Que = "la ficha calla lo que el origen no trajo (Paridad CLI-app 05)"
    },
    @{
        Nombre = "ficha-historial-otro-objeto"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'sections\.push\(history_section\(p, &n\.code\)\);'
        Reemplazo = 'sections.push(history_section(p, "VL-111"));'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca09_sheets_provenance_and_history"
        Que = "el historial de la ficha de un nodo es el de otro objeto (Paridad CLI-app 05)"
    },
    @{
        Nombre = "objeto-ver-otro-command"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'ObjetoCmd::Ver \{ \.\. \} => "objeto\.ver",'
        Reemplazo = 'ObjetoCmd::Ver { .. } => "objeto.lista",'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca01_the_card_of_a_pipe_names_its_ends"
        Que = "objeto ver responde con el command de objeto lista (contrato, Paridad CLI-app 04)"
    },
    @{
        Nombre = "historial-orden-viejo-primero"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'None => \(None, p\.journal\.iter\(\)\.rev\(\)\.collect\(\)\),'
        Reemplazo = 'None => (None, p.journal.iter().collect()),'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "proyecto historial lista la entrada más vieja primero (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-nunca-truncado"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"truncado": total > listed\.len\(\),'
        Reemplazo = '"truncado": false,'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "truncado es siempre false (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-limite-cero"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '\.filter\(\|&n\| n > 0\)'
        Reemplazo = '.filter(|&n| n >= 0)'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "--limite 0 se acepta (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-escribe"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\| ProyectoCmd::Historial \{ \.\. \}\r?\n'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca27_the_history_reads_without_the_lock_and_writes_nothing"
        Que = "proyecto historial cuenta como orden que escribe y no corre sin cerrojo (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-otro-command"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'pub const COMMAND: &str = "proyecto\.historial";'
        Reemplazo = 'pub const COMMAND: &str = "proyecto.info";'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "proyecto historial responde con el command de proyecto info (contrato, Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-usuario-inventado"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"usuario": e\.usuario,'
        Reemplazo = '"usuario": e.usuario.as_deref().unwrap_or("redes"),'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "el historial pone un usuario que el journal no anotó (D2, Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-total-de-la-pagina"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"total": total,'
        Reemplazo = '"total": listed.len(),'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "total cuenta solo las entradas listadas (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-codigo-ignorado"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'let \(code, entries\) = typed_code_history\(p, typed\);'
        Reemplazo = 'let (code, entries): (String, Vec<&JournalEntry>) = (typed.to_string(), p.journal.iter().rev().collect());'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca13_by_object_the_entries_of_the_inspector"
        Que = "--codigo no filtra el journal por objeto (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-sin-tope-de-cien"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'pub const DEFAULT_LIMIT: i64 = 100;'
        Reemplazo = 'pub const DEFAULT_LIMIT: i64 = 1000;'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_without_a_limit_lists_the_newest_hundred"
        Que = "sin --limite salen más de 100 entradas (puerta 2, Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-comando-recortado"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"comando": e\.command,'
        Reemplazo = '"comando": e.command.op(),'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "ca12_the_journal_newest_first_with_the_whole_command"
        Que = "la entrada no trae el comando completo del journal (Paridad CLI-app 06)"
    },
    @{
        Nombre = "historial-codigo-con-mayusculas"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = '\|c\| c\.eq_ignore_ascii_case\(typed\)'
        Reemplazo = '|c| c == typed'
        Prueba = "a_typed_code_is_found_without_regard_to_case"
        Que = "el historial de un codigo que ya no esta en el proyecto distingue mayusculas (D11, Paridad CLI-app 11)"
    },
    @{
        Nombre = "historial-vivo-sin-su-codigo"
        Archivo = "crates/redes-core/src/inspector_values.rs"
        Patron = 'Some\(code\) => \(code\.to_string\(\), object_history\(p, code, usize::MAX\)\),'
        Reemplazo = 'Some(code) => (code.to_string(), p.journal.iter().rev().filter(|e| is_about(&e.command, |c| c.eq_ignore_ascii_case(code))).collect()),'
        Prueba = "a_typed_code_is_found_without_regard_to_case"
        Que = "un objeto vivo lista tambien los cambios de otro codigo que solo difiere en mayusculas (el inspector no, D11, Paridad CLI-app 11)"
    },
    @{
        Nombre = "historial-cli-codigo-tal-cual"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '\(Some\(code\), entries\)'
        Reemplazo = '(Some(typed.to_string()), entries)'
        Paquete = "redes-cli"
        Destino = "lectura_hostil"
        Prueba = "ca28_hostile_codes_are_not_found_and_case_does_not_matter"
        Que = "proyecto historial --codigo vl-111 no dice el codigo del objeto (D11, Paridad CLI-app 11)"
    },
    @{
        Nombre = "ficha-texto-recortado"
        Archivo = "crates/redes-cli/src/objeto_ver.rs"
        Patron = 'Some\(CardValue::Text\(t\)\) => json!\(t\),'
        Reemplazo = 'Some(CardValue::Text(t)) => json!(t.chars().take(4096).collect::<String>()),'
        Paquete = "redes-cli"
        Destino = "lectura_hostil"
        Prueba = "ca28_foreign_texts_come_out_escaped_and_whole_and_no_cited_file_is_opened"
        Que = "la ficha corta una nota larga a un largo fijo (CA-28, Paridad CLI-app 11)"
    },
    @{
        Nombre = "ficha-control-eliminado"
        Archivo = "crates/redes-cli/src/objeto_ver.rs"
        Patron = '"texto": r\.text,'
        Reemplazo = '"texto": r.text.replace("\u{1b}", ""),'
        Paquete = "redes-cli"
        Destino = "lectura_hostil"
        Prueba = "ca28_foreign_texts_come_out_escaped_and_whole_and_no_cited_file_is_opened"
        Que = "la ficha quita el escape de terminal en vez de escaparlo (CA-28, Paridad CLI-app 11)"
    },
    @{
        Nombre = "historial-nota-recortada"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"comando": e\.command,'
        Reemplazo = '"comando": serde_json::from_str::<Json>(&serde_json::to_string(&e.command).unwrap().chars().take(4096).collect::<String>()).unwrap_or(Json::Null),'
        Paquete = "redes-cli"
        Destino = "lectura_hostil"
        Prueba = "ca28_foreign_texts_come_out_escaped_and_whole_and_no_cited_file_is_opened"
        Que = "el historial corta el comando de una nota larga a un largo fijo (CA-28, Paridad CLI-app 11)"
    },
    @{
        Nombre = "historial-control-eliminado"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '"usuario": e\.usuario,'
        Reemplazo = '"usuario": e.usuario.as_deref().map(|u| u.replace("\u{7}", "")),'
        Paquete = "redes-cli"
        Destino = "lectura_hostil"
        Prueba = "ca28_foreign_texts_come_out_escaped_and_whole_and_no_cited_file_is_opened"
        Que = "el historial quita un caracter de control del usuario en vez de escaparlo (CA-28, Paridad CLI-app 11)"
    },
    @{
        Nombre = "aspecto-dos-ajustes"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'set\(&mut l\.contours\.shown, a\.curvas\);'
        Reemplazo = 'set(&mut l.contours.shown, a.curvas); set(&mut l.contours.labels, a.curvas.map(|_| SiNo::No));'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca16_curvas_si_applies_one_look_differing_only_in_the_contours"
        Que = "terreno aspecto --curvas si cambia dos ajustes en vez de uno (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-guarda-sin-cambio"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'let changed = asked != in_force;'
        Reemplazo = 'let changed = true;'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca17_the_same_values_a_dry_run_and_a_refusal_write_nothing"
        Que = "terreno aspecto aplica y guarda aunque nada cambie (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-opacidad-recortada"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'number\(&mut l\.ramp_opacity, a\.rampa_opacidad\);'
        Reemplazo = 'number(&mut l.ramp_opacity, a.rampa_opacidad.map(|v| v.clamp(0.0, 1.0)));'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca17_the_same_values_a_dry_run_and_a_refusal_write_nothing"
        Que = "terreno aspecto recorta la opacidad fuera de rango en vez de rechazarla (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-auto-como-cero"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'v\.map_or\(json!\("auto"\), \|v\| json!\(v\)\)'
        Reemplazo = 'json!(v.unwrap_or(0.0))'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca15_without_options_the_whole_look_and_the_density_legend_come_out"
        Que = "terreno aspecto emite como 0 la cota de la rampa que sigue al terreno (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-leyenda-otro-umbral"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'long_triangle_count\(t, max_edge\)'
        Reemplazo = 'long_triangle_count(t, 50.0)'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca15_without_options_the_whole_look_and_the_density_legend_come_out"
        Que = "terreno aspecto cuenta los triangulos largos con otro umbral que el vigente (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-escritora"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\r?\n\s+\| Cmd::Terreno \{ \.\. \} => false,'
        Reemplazo = ' => false,
        Cmd::Terreno { .. } => true,'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca27_the_look_reads_without_the_lock_and_a_change_there_writes_nothing"
        Que = "terreno aspecto se trata como orden que escribe archivos y no lee sin cerrojo (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-otro-command"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'pub const ASPECT_COMMAND: &str = "terreno\.aspecto";'
        Reemplazo = 'pub const ASPECT_COMMAND: &str = "terreno.ver";'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca15_without_options_the_whole_look_and_the_density_legend_come_out"
        Que = "el sobre de terreno aspecto nombra otro command (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-dry-run-guardado"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = '"guardado": changed && !dry,'
        Reemplazo = '"guardado": changed,'
        Paquete = "redes-cli"
        Destino = "terreno_aspecto"
        Prueba = "ca17_the_same_values_a_dry_run_and_a_refusal_write_nothing"
        Que = "terreno aspecto --dry-run dice guardado aunque no guarda (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-rango-sin-opacidad"
        Archivo = "crates/redes-core/src/base/terrain_look.rs"
        Patron = 'Some\(\(RAMP_OPACITY_RANGE, self\.ramp_opacity\)\),'
        Reemplazo = 'None,'
        Prueba = "ca_17_out_of_range_is_refused_naming_the_field_and_its_range"
        Que = "la validacion estricta del aspecto no mira la opacidad de la rampa (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-rampa-invertida"
        Archivo = "crates/redes-core/src/base/terrain_look.rs"
        Patron = '&& min > max'
        Reemplazo = '&& min > max + 1e9'
        Prueba = "ca_17_a_ramp_whose_lowest_end_is_above_its_highest_is_refused"
        Que = "la validacion estricta admite una rampa con la cota minima sobre la maxima (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-saneo-otro-rango"
        Archivo = "crates/redes-core/src/base/terrain_look.rs"
        Patron = '\.clamp\(altitude\.min, altitude\.max\)'
        Reemplazo = '.clamp(altitude.min, 80.0)'
        Prueba = "the_saneo_brings_a_read_look_into_the_ranges_an_order_is_held_to"
        Que = "el saneo de la altura de la luz usa otro rango que la validacion estricta (Paridad CLI-app 07)"
    },
    @{
        Nombre = "aspecto-triangulos-todos"
        Archivo = "crates/redes-core/src/terrain_quality.rs"
        Patron = '\.filter\(\|tri\| is_long\(t, tri, max_edge_m\)\)'
        Reemplazo = '.filter(|_| true)'
        Prueba = "ca_15_the_long_triangles_are_the_legend_s"
        Que = "terreno aspecto cuenta todos los triangulos, no los que marca la leyenda de Densidad (Paridad CLI-app 07)"
    },
    @{
        Nombre = "lista-prefijo-distingue-mayusculas"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = '\.is_none_or\(\|q\| code\.to_lowercase\(\)\.starts_with\(q\)\)'
        Reemplazo = '.is_none_or(|q| code.starts_with(q))'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca18_each_item_names_its_network_and_the_list_filters_by_it_and_by_the_code"
        Que = "objeto lista --codigo-prefijo distingue mayusculas, no como la busqueda de la app (Paridad CLI-app 08)"
    },
    @{
        Nombre = "lista-total-sin-filtrar"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = 'json!\(\{ "total": items\.len\(\), "items": items \}\)'
        Reemplazo = 'json!({ "total": p.count(), "items": items })'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca18_each_item_names_its_network_and_the_list_filters_by_it_and_by_the_code"
        Que = "objeto lista cuenta en total todos los objetos y no los filtrados (Paridad CLI-app 08)"
    },
    @{
        Nombre = "lista-red-reemplaza-nota"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = '"cota_solera": n\.cota_solera\(\)\.map\(\|z\| round\(z, 3\)\), "nota": n\.nota_vigente\(\),'
        Reemplazo = '"cota_solera": n.cota_solera().map(|z| round(z, 3)),'
        Paquete = "redes-cli"
        Destino = "contrato"
        Prueba = "ca26_objeto_lista_y_proyecto_info_keep_their_fields"
        Que = "objeto lista pierde un campo de antes al ganar red (Paridad CLI-app 08)"
    },
    @{
        Nombre = "lista-red-otra-posicion"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = '"red": NetworkLayer::of\(&l\.family\)\.key\(\),'
        Reemplazo = '"zz_red": NetworkLayer::of(&l.family).key(),'
        Paquete = "redes-cli"
        Destino = "contrato"
        Prueba = "ca26_objeto_lista_y_proyecto_info_keep_their_fields"
        Que = "objeto lista pone la red del tramo en otra posicion y con otro nombre (Paridad CLI-app 08)"
    },
    @{
        Nombre = "lista-red-sin-filtro"
        Archivo = "crates/redes-cli/src/objeto_lista.rs"
        Patron = '&& self\.network\.is_none_or\(\|n\| n == NetworkLayer::of\(family\)\)'
        Reemplazo = '&& self.network.is_none_or(|_| true)'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca18_each_item_names_its_network_and_the_list_filters_by_it_and_by_the_code"
        Que = "objeto lista --red no filtra (Paridad CLI-app 08)"
    },
    @{
        Nombre = "info-nodos-malla-cero"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '"nodos_malla": api::inspector::terrain_counts\(t\)\.grid_nodes,'
        Reemplazo = '"nodos_malla": api::inspector::terrain_counts(t).grid_nodes.or(Some(0)),'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca19_the_info_counts_the_layers_and_the_grid_nodes"
        Que = "proyecto info da 0 nodos de malla en vez de null sin malla (Paridad CLI-app 08)"
    },
    @{
        Nombre = "info-capas-cruzadas"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\.map\(\|n\| \(n\.key\(\)\.to_string\(\), json!\(counts\[\*n as usize\]\)\)\)'
        Reemplazo = '.map(|n| (n.key().to_string(), json!(counts[0])))'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca19_the_info_counts_the_layers_and_the_grid_nodes"
        Que = "proyecto info pone en cada capa la cuenta de otra (Paridad CLI-app 08)"
    },
    @{
        Nombre = "capas-cuentan-borrados"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let links = p\.links\.iter\(\)\.filter\(\|l\| !l\.deleted\)\.map\(\|l\| &l\.family\);'
        Reemplazo = 'let links = p.links.iter().map(|l| &l.family);'
        Prueba = "the_layers_count_only_the_live_objects"
        Que = "las capas cuentan los tramos borrados (Paridad CLI-app 08)"
    },
    @{
        Nombre = "perfil-colector-con-tramos"
        Archivo = "crates/redes-cli/src/perfil.rs"
        Patron = '\(Some\(_\), \.\.\) if by_ends \|\| !a\.tramos\.is_empty\(\) =>'
        Reemplazo = '(Some(_), ..) if by_ends =>'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca20_the_profile_of_the_collector_through_a_link_or_a_manhole"
        Que = "perfil --colector admite --tramos a la vez (Paridad CLI-app 08)"
    },
    @{
        Nombre = "perfil-colector-con-desde"
        Archivo = "crates/redes-cli/src/perfil.rs"
        Patron = 'let by_ends = a\.desde\.is_some\(\) \|\| a\.hasta\.is_some\(\);'
        Reemplazo = 'let by_ends = false;'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca20_the_profile_of_the_collector_through_a_link_or_a_manhole"
        Que = "perfil --colector admite --desde/--hasta a la vez (Paridad CLI-app 08)"
    },
    @{
        Nombre = "perfil-colector-sin-pozo"
        Archivo = "crates/redes-cli/src/perfil.rs"
        Patron = '\(Some\(code\), \.\.\) => api::perfil::collector_through\(p, code\)'
        Reemplazo = '(Some(code), ..) => api::perfil::colector_de(p, code)'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "ca20_the_profile_of_the_collector_through_a_link_or_a_manhole"
        Que = "perfil --colector no resuelve un pozo por su primer tramo, como la tira de perfil (Paridad CLI-app 08)"
    },
    @{
        Nombre = "rescate-recuperable-sin-base"
        Archivo = "crates/redes-core/src/rescue.rs"
        Patron = 'self\.revision_base == on_disk'
        Reemplazo = 'on_disk == on_disk'
        Prueba = "ca21_a_rescue_is_recoverable_only_from_the_revision_on_disk"
        Que = "un rescate es recuperable aunque partiera de otra revisión (Paridad CLI-app 09, D148)"
    },
    @{
        Nombre = "rescate-cli-recuperable-sin-base"
        Archivo = "crates/redes-cli/src/rescate.rs"
        Patron = '"recuperable": rescue\.recoverable\(p\.revision\),'
        Reemplazo = '"recuperable": true,'
        Paquete = "redes-cli"
        Destino = "rescate"
        Prueba = "ca21_a_rescue_from_another_revision_is_not_recoverable"
        Que = "proyecto rescate dice recuperable sin mirar la revisión base (Paridad CLI-app 09)"
    },
    @{
        Nombre = "rescate-ilegible-como-ausente"
        Archivo = "crates/redes-cli/src/rescate.rs"
        Patron = '(Ok\(found\) => found,\s+)Err\(e\) => return failed\(&e\),'
        Reemplazo = '${1}Err(_) => None,'
        Paquete = "redes-cli"
        Destino = "rescate"
        Prueba = "ca21_an_unreadable_rescue_fails_with_its_code_and_stays"
        Que = "un rescate ilegible da ok:true con existe:false (Paridad CLI-app 09)"
    },
    @{
        Nombre = "rescate-diff-consigo-mismo"
        Archivo = "crates/redes-cli/src/rescate.rs"
        Patron = 'Side::new\(path, p\),'
        Reemplazo = 'Side::new(path, &rescue.project),'
        Paquete = "redes-cli"
        Destino = "rescate"
        Prueba = "ca21_a_rescue_from_the_revision_on_disk_is_recoverable_with_its_changes"
        Que = "proyecto rescate compara el rescate consigo mismo (Paridad CLI-app 09)"
    },
    @{
        Nombre = "rescate-escritora"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = '\| ProyectoCmd::Rescate\r?\n'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "rescate"
        Prueba = "ca27_the_rescue_reads_without_the_lock_and_writes_nothing"
        Que = "proyecto rescate se trata como orden que escribe y no corre sin cerrojo (Paridad CLI-app 09)"
    },
    @{
        Nombre = "paridad-salta-hijo"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'for c in node\[\"children\"\]\.as_array\(\)\.map_or\(&\[\]\[\.\.\], Vec::as_slice\) \{'
        Reemplazo = 'for c in node["children"].as_array().map_or(&[][..], Vec::as_slice).iter().skip(1) {'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "la guardia salta la primera rama de cada elemento del --tree (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-salta-una-clave"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'Some\(key\) => out\.push\(\(key\.to_string\(\), node\)\),'
        Reemplazo = 'Some("inspector-densidad") => {}
        Some(key) => out.push((key.to_string(), node)),'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "la guardia salta una clave del --tree, la densidad del inspector (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-presentacion-sin-motivo"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'if why\.trim\(\)\.is_empty\(\) \{'
        Reemplazo = 'if why.is_empty() {'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "una presentacion con motivo en blanco pasa (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-texto-sin-mayusculas"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'Ok\(text\) if text == shown => \{\}'
        Reemplazo = 'Ok(text) if text.to_lowercase() == shown.to_lowercase() => {}'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "la comparacion de textos ignora las mayusculas (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-texto-sin-espacios"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'Ok\(text\) if text == shown => \{\}'
        Reemplazo = 'Ok(text) if text.split_whitespace().eq(shown.split_whitespace()) => {}'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "la comparacion de textos ignora los espacios (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-op-solo-lote"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'None => out\.push\(format!\(\"\{\}: solo lote \(sin orden propia\)\", spec\.op\)\),'
        Reemplazo = 'None => {}'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "un op sin orden propia (solo lote) pasa (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-decision-inventada"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = '\r?\n\s*&& decisions\r?\n\s*\.lines\(\)\r?\n\s*\.any\(\|l\| l\.starts_with\(&format!\(\"\| \{cite\} \|\"\)\)\)'
        Reemplazo = ''
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "una decision que docs/22 no tiene pasa (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-pendiente-pasa"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'text\.to_lowercase\(\)\.contains\(\"pendiente\"\)'
        Reemplazo = 'false'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "una fila pendiente pasa (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-fila-sin-clave-pasa"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'if row_of\(key, codes\)\.is_none\(\) && !out\.iter\(\)\.any\(\|k\| k == key\) \{'
        Reemplazo = 'if false {'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "una clave sin fila pasa (Paridad CLI-app 10)"
    },
    @{
        Nombre = "paridad-prefijo-gana-a-exacta"
        Archivo = "crates/redes-app/src/paridad.rs"
        Patron = 'let exact_row = PARIDAD\r?\n\s*\.iter\(\)\r?\n\s*\.find\(\|r\| matches!\(r\.keys, Keys::Exact\(k\) if k == key\)\);'
        Reemplazo = 'let exact_row: Option<&Row> = None;'
        Prueba = "paridad::"
        Paquete = "redes-app"
        Que = "la fila exacta no gana al prefijo (Paridad CLI-app 10)"
    },
    @{
        Nombre = "azimut-vuelta-entera"
        Archivo = "crates/redes-core/src/base/terrain_look.rs"
        Patron = 'light_azimuth_deg: if azimuth < turn \{ azimuth \} else \{ 0\.0 \},'
        Reemplazo = 'light_azimuth_deg: azimuth,'
        Prueba = "an_azimuth_a_hair_under_zero"
        Que = "un azimut leido casi en 0 queda en 360, fuera de rango (Paridad CLI-app, revisar r1 B1)"
    },
    @{
        Nombre = "aspecto-sin-opciones-olvida-una"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = '\s*&& a\.curvas_maestra_cada\.is_none\(\)'
        Reemplazo = ''
        Paquete = "redes-cli"
        Prueba = "only_an_order_without_options_reads"
        Que = "--curvas-maestra-cada sola se toma por una lectura (Paridad CLI-app, revisar r1 B1)"
    },
    @{
        Nombre = "aspecto-cambio-valida-lo-leido"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'let mut l = in_force\.sanitised\(\);'
        Reemplazo = 'let mut l = in_force;'
        Paquete = "redes-cli"
        Prueba = "a_change_is_not_refused_for_what_was_read"
        Que = "un cambio se rechaza por lo leido fuera de rango (Paridad CLI-app, revisar r1 B1)"
    },
    @{
        Nombre = "aspecto-rechazo-sin-pista"
        Archivo = "crates/redes-cli/src/terreno.rs"
        Patron = 'Envelope::from_error\(ASPECT_COMMAND, e, APPLY_HINT\)'
        Reemplazo = 'Envelope::from_error(ASPECT_COMMAND, e, "")'
        Paquete = "redes-cli"
        Prueba = "a_change_the_channel_refuses_names_what_to_do"
        Que = "el rechazo del canal sale sin pista (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "perfil-colector-desconocido-como-tramo"
        Archivo = "crates/redes-core/src/perfil.rs"
        Patron = 'None if p\.link_by_code\(code\)\.is_some\(\) => code\.to_string\(\),'
        Reemplazo = 'None => code.to_string(), #[allow(unreachable_patterns)]'
        Paquete = "redes-cli"
        Destino = "lista_info_perfil"
        Prueba = "an_unknown_collector_code_is_not_called_a_link"
        Que = "un codigo que no es tramo ni nodo se llama tramo (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "historial-desconocido-sin-aviso"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'env\.warnings\.push\(unknown_code_warning\(code\)\);'
        Reemplazo = 'let _ = unknown_code_warning(code);'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "a_code_neither_live_nor_journalled"
        Que = "un codigo que no existe da la lista vacia sin aviso (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "historial-aviso-con-codigo-vivo"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'total == 0 && p\.node_by_code\(code\)\.is_none\(\) && p\.link_by_code\(code\)\.is_none\(\)'
        Reemplazo = 'total == 0'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "a_code_neither_live_nor_journalled"
        Que = "un objeto vivo sin entradas da el aviso de codigo desconocido (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "historial-aviso-con-entradas"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = 'total == 0 && p\.node_by_code'
        Reemplazo = 'p.node_by_code'
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "a_code_neither_live_nor_journalled"
        Que = "un codigo que solo guarda el journal da el aviso de codigo desconocido (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "historial-aviso-sin-pista"
        Archivo = "crates/redes-cli/src/historial.rs"
        Patron = '\s*\.hint\(UNKNOWN_CODE_HINT\)'
        Reemplazo = ''
        Paquete = "redes-cli"
        Destino = "historial"
        Prueba = "a_code_neither_live_nor_journalled"
        Que = "el aviso de codigo desconocido no nombra objeto lista (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "sin-cerrojo-pista-sin-objeto-ver"
        Archivo = "crates/redes-cli/src/main.rs"
        Patron = 'objeto lista, objeto ver, superficie listar'
        Reemplazo = 'objeto lista, superficie listar'
        Paquete = "redes-cli"
        Destino = "objeto_ver"
        Prueba = "ca27_the_card_reads_without_the_lock"
        Que = "la pista de W_SIN_CERROJO no nombra objeto ver (Paridad CLI-app, revisar r1 obs. 1)"
    },
    @{
        Nombre = "ficha-fichas-del-disco"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'SheetLine::of_in\(read\.storage, dir, family, subtype\)'
        Reemplazo = 'SheetLine::of(dir, family, subtype)'
        Prueba = "the_card_reads_its_sheets_from_the_storage"
        Que = "la ficha lee la ficha de familia del disco y no del puerto (Paridad CLI-app, revisar r1 obs. 2)"
    },
    @{
        Nombre = "ficha-temas-del-disco"
        Archivo = "crates/redes-core/src/object_card.rs"
        Patron = 'topic_sheets_in\(read\.storage, dir, family, &declared\)'
        Reemplazo = 'crate::family_sheet::topic_sheets(dir, family, &declared)'
        Prueba = "the_card_reads_its_sheets_from_the_storage"
        Que = "la ficha lee las fichas de tema del disco y no del puerto (Paridad CLI-app, revisar r1 obs. 2)"
    },
    @{
        Nombre = "valvula-en-quiebre-vuelve-a-no-evaluable"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'if let Some\(kink\) = crate::routing::straight_piece_kink\(p, &turn, &verdict\) \{'
        Reemplazo = 'if let Some(kink) = crate::routing::straight_piece_kink(p, &turn, &verdict).filter(|_| false) {'
        Prueba = "ca10_validar_gives_a_notice_on_vl108_and_vl109_not_an_unevaluable_turn"
        Destino = "respaldo_visual"
        Que = "la válvula en un quiebre sin codo vuelve a no evaluable (VR-06, CA-10, D150)"
    },
    @{
        Nombre = "valvula-en-quiebre-vuelve-a-no-evaluable-cli"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'if let Some\(kink\) = crate::routing::straight_piece_kink\(p, &turn, &verdict\) \{'
        Reemplazo = 'if let Some(kink) = crate::routing::straight_piece_kink(p, &turn, &verdict).filter(|_| false) {'
        Prueba = "ca10_validar_gives_the_valve_notice_on_the_unbaked_and_the_versioned_chain"
        Paquete = "redes-cli"
        Destino = "respaldo_visual"
        Que = "redes validar vuelve a dar no evaluable en VL-108 y VL-109 (VR-06, CA-10, D150)"
    },
    @{
        Nombre = "aviso-de-valvula-aunque-el-catalogo-juzgue"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'let Verdict::NotEvaluable\(missing\) = verdict else \{\s+return None;\s+\};'
        Reemplazo = 'let missing = format!("{verdict:?}");'
        Prueba = "ca11_a_turn_the_catalogue_judges_or_away_from_a_valve_keeps_todays_finding"
        Destino = "trazado"
        Que = "el aviso de la válvula se da también cuando el catálogo juzga el giro (VR-06, CA-11, D-1 a)"
    },
    @{
        Nombre = "tramo-de-costado-es-el-alineado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = '\.filter\(\|l\| !along_the_axis\(l\)\)'
        Reemplazo = '.filter(|l| along_the_axis(l))'
        Prueba = "ca10_the_chain_kinks_at_vl108_and_vl109_with_one_pipe_from_the_side"
        Destino = "respaldo_visual"
        Que = "el tramo de costado es el alineado con el cuerpo de la válvula (VR-06, CA-10)"
    },
    @{
        Nombre = "fuente-de-la-valvula-del-catalogo"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'finding\.threshold_source = threshold_source::STRAIGHT_PIECE_TURN\.to_string\(\);'
        Reemplazo = 'finding.threshold_source = threshold_source::CATALOGUE_LIMIT.to_string();'
        Prueba = "ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source"
        Destino = "trazado"
        Que = "la fuente del umbral del aviso de la válvula vuelve a la del catálogo (VR-06, CA-10, D-1 a)"
    },
    @{
        Nombre = "fuente-de-la-valvula-pisada"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = '\.filter\(\|h\| h\.threshold_source\.is_empty\(\)\)'
        Reemplazo = '.filter(|_| true)'
        Prueba = "ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source"
        Destino = "trazado"
        Que = "la fuente propia del aviso de la válvula se pisa con la de la regla (VR-06, CA-10, D28)"
    },
    @{
        Nombre = "nota-de-costado-ausente"
        Archivo = "crates/redes-core/src/validar/element.rs"
        Patron = 'notes\.extend\(straight_piece_kink_note\(p, n\)\);'
        Reemplazo = 'notes.extend(straight_piece_kink_note(p, n).filter(|_| false));'
        Prueba = "ca13_the_drawing_notes_of_vl108_name_the_pipe_from_the_side"
        Destino = "respaldo_visual"
        Que = "la nota de dibujo de la válvula en un quiebre no nombra el tramo de costado (VR-06, CA-13, D154)"
    },
    @{
        Nombre = "marca-en-el-tubo-alineado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'for &l in &kink\.side_links \{'
        Reemplazo = 'for &l in &kink.links {'
        Prueba = "ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it"
        Destino = "respaldo_visual"
        Que = "la marca ámbar cae también en el tubo alineado con la válvula (VR-06, CA-12)"
    },
    @{
        Nombre = "marca-en-el-otro-extremo"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'at_its_end: l\.to == kink\.valve\.id,'
        Reemplazo = 'at_its_end: l.to != kink.valve.id,'
        Prueba = "ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it"
        Destino = "respaldo_visual"
        Que = "la marca ámbar cae en el tramo del extremo lejano a la válvula (VR-06, CA-12)"
    },
    @{
        Nombre = "marca-fuera-de-la-gpu"
        Archivo = "crates/redes-core/src/gltf.rs"
        Patron = 'colour: if marked\.marks\(i\) \{'
        Reemplazo = 'colour: if false && marked.marks(i) {'
        Prueba = "ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it"
        Destino = "respaldo_visual"
        Que = "la escena GPU no tiñe el tramo marcado (VR-06, CA-12)"
    },
    @{
        Nombre = "marca-gana-a-la-seleccion"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let \[cr, cg, cb\] = selected_line_colour\(sel, base\);'
        Reemplazo = 'let [cr, cg, cb] = if amber { base } else { selected_line_colour(sel, base) };'
        Prueba = "ca12_the_painter_tints_the_side_pipe_the_selection_wins_and_a_layer_off_has_no_mark"
        Destino = "respaldo_visual"
        Que = "el ámbar de la marca gana al color de selección en el pintor (VR-06, CA-12, plan Dudas 1)"
    },
    @{
        Nombre = "marca-con-la-capa-apagada"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'layers\.shows_network_of\(&l\.family\)\s+&& layers\.filter\.admits_link\(l\)\s+&& !pipes'
        Reemplazo = 'layers.filter.admits_link(l) && !pipes'
        Prueba = "ca12_the_painter_tints_the_side_pipe_the_selection_wins_and_a_layer_off_has_no_mark"
        Destino = "respaldo_visual"
        Que = "se marca el tubo de costado con su capa apagada (VR-06, CA-12)"
    },
    @{
        Nombre = "marca-sin-clave-en-el-arbol"
        Archivo = "crates/redes-app/src/main.rs"
        Patron = '\.children\(side_pipe_mark::marks\(s\)\);'
        Reemplazo = '.children(side_pipe_mark::marks(s).into_iter().take(0));'
        Prueba = "ca14_the_side_pipe_mark_has_its_row_and_the_note_is_objeto_ver"
        Paquete = "redes-app"
        Que = "la ventana no nombra la marca ámbar en su árbol (VR-06, CA-14, D154)"
    },
    @{
        Nombre = "reja-recorte-de-pozo"
        Archivo = "crates/redes-core/src/pipe_layout.rs"
        Patron = 'Some\(Family::Screen\) => \{\s*screen_channel_mouth_m\(n, connected_pipes\(p, n\), pipe_direction_at\(link, n\.id\)\)\s*\.unwrap_or_else\(chamber_edge\)\s*\}'
        Reemplazo = 'Some(Family::Screen) => chamber_edge(),'
        Destino = "reja_en_su_canal"
        Prueba = "ca16_the_collectors_of_the_fallback_screen_end_at_its_channel"
        Que = "los colectores de la reja de respaldo vuelven a cortarse a 0,75 m, como en un pozo (VR-07, CA-16)"
    },
    @{
        Nombre = "reja-barras-paralelas-al-eje"
        Archivo = "crates/redes-core/src/parts_cadena.rs"
        Patron = 'barras\.extend\(barra\(pie, cabeza, 0\.02, 5, HIERRO\)\);'
        Reemplazo = 'barras.extend(barra([-1.0, y, 0.6], [1.0, y, 0.6], 0.02, 5, HIERRO));'
        Prueba = "ca15_the_fallback_screen_stands_across_its_channel_leaning_downstream"
        Que = "las barras de la reja de respaldo corren a lo largo del canal y no atravesadas al flujo (VR-07, CA-15)"
    },
    @{
        Nombre = "reja-inclinacion-al-reves"
        Archivo = "crates/redes-core/src/parts_cadena.rs"
        Patron = 'let along = \|z: f32\| -run \* 0\.5 \+ run \* z / alto;'
        Reemplazo = 'let along = |z: f32| run * 0.5 - run * z / alto;'
        Prueba = "ca15_the_fallback_screen_stands_across_its_channel_leaning_downstream"
        Que = "las barras de la reja de respaldo se inclinan aguas arriba, al reves que la receta (VR-07, CA-15)"
    },
    @{
        Nombre = "reja-canal-sin-girar"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'mesh: turned\(part\.mesh, pipes\.turn\),'
        Reemplazo = 'mesh: part.mesh,'
        Destino = "reja_en_su_canal"
        Prueba = "ca15_the_channel_of_the_fallback_screen_runs_along_its_outlet"
        Que = "el canal de la reja de respaldo no gira hacia sus colectores (VR-07, CA-15)"
    },
    @{
        Nombre = "reja-nota-sin-proporcion"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '"ancho de \{\}, proporción de dibujo: \{\}"'
        Reemplazo = '"ancho de {}: {}"'
        Destino = "reja_en_su_canal"
        Prueba = "ca17_"
        Que = "la nota del ancho de la reja de respaldo no dice que es proporcion de dibujo (VR-07, CA-17)"
    }
    @{
        Nombre = "quiebre-de-pendiente-de-costado"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'links\.into_iter\(\)\.filter\(\|l\| !along_the_axis\(l\)\)\.collect\(\)'
        Reemplazo = '{ let side: Vec<&''a Link> = links.into_iter().filter(|l| !along_the_axis(l)).collect(); if side.is_empty() { links.to_vec() } else { side } }'
        Prueba = "ca10_a_valve_where_only_the_slope_breaks_has_no_pipe_from_the_side"
        Destino = "trazado"
        Que = "un quiebre solo de pendiente en una válvula vuelve a decir que los dos tramos entran de costado (VR-06, ADV-T1-02)"
    },
    @{
        Nombre = "quiebre-de-pendiente-dice-de-costado"
        Archivo = "crates/redes-core/src/validar.rs"
        Patron = 'if kink\.is_slope_break\(\) \{'
        Reemplazo = 'if false {'
        Prueba = "ca10_a_valve_where_only_the_slope_breaks_has_no_pipe_from_the_side"
        Destino = "trazado"
        Que = "el aviso de una válvula en un quiebre solo de pendiente dice «entra de costado» (VR-06, ADV-T1-02)"
    },
    @{
        Nombre = "marca-en-tramo-de-largo-cero"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'last: self\.last\.then\(\|\| runs\.rev\(\)\.find\(has_length\)\)\.flatten\(\),'
        Reemplazo = 'last: self.last.then(|| runs.last()).flatten(),'
        Prueba = "ca12_with_a_vertex_repeated_at_the_valve_the_amber_goes_on_the_stretch_that_is_seen"
        Destino = "trazado"
        Que = "con un vértice repetido en la boca de la válvula el ámbar cae en el tramo de 0 m (VR-06, ADV-T1-04)"
    },
    @{
        Nombre = "adv-marca-en-tubo-horneado"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = '\s+&& !pipes\.by_link\.contains_key\(&l\.id\)'
        Reemplazo = ''
        Prueba = "ca12_a_side_pipe_laid_with_a_baked_segment_carries_no_amber"
        Destino = "respaldo_visual"
        Que = "un tubo de costado con pieza horneada lleva la marca ámbar (VR-06, CA-12, ADV-T1-07)"
    },
    @{
        Nombre = "adv-gris-gana-al-ambar"
        Archivo = "crates/redes-core/src/view.rs"
        Patron = 'let base = if amber \{\s+crate::routing::SIDE_PIPE_AMBER\s+\} else if grey \{\s+COLOR_SIN_DATO'
        Reemplazo = 'let base = if grey { COLOR_SIN_DATO } else if amber { crate::routing::SIDE_PIPE_AMBER'
        Prueba = "ca12_the_amber_wins_over_the_grey_of_a_side_pipe_without_heights"
        Destino = "respaldo_visual"
        Que = "en el pintor el gris de un tubo sin cotas gana al ámbar de la marca (VR-06, CA-12, ADV-T1-07)"
    },
    @{
        Nombre = "reja-nota-aguas-abajo-al-reves"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.is_some_and\(\|mouth\| along \* mouth > bars_downstream_edge_m\)'
        Reemplazo = '.is_some_and(|mouth| along * mouth < -bars_downstream_edge_m)'
        Prueba = "ca17_"
        Destino = "reja_en_su_canal"
        Que = "la reja nombra el colector que entra aguas arriba de las barras y calla el que entra aguas abajo (VR-07, ADV-T1-06)"
    }
    @{
        Nombre = "reja-nota-aguas-abajo-fuera-de-objeto-ver"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = '\.is_some_and\(\|mouth\| along \* mouth > bars_downstream_edge_m\)'
        Reemplazo = '.is_some_and(|mouth| along * mouth > f64::INFINITY)'
        Prueba = "ca17_objeto_ver_says_cl307_reaches_the_channel_downstream_of_the_bars"
        Paquete = "redes-cli"
        Destino = "reja_en_su_canal"
        Que = "redes objeto ver no dice que CL-307 entra aguas abajo de la reja (VR-07, ADV-T1-06, D154)"
    }
    @{
        Nombre = "valvula-con-tres-tramos-juzgada"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'let \[a, b\] = links\.as_slice\(\) else \{'
        Reemplazo = 'let [a, b, ..] = links.as_slice() else {'
        Prueba = "a_valve_with_one_or_three_pipes_is_not_judged"
        Destino = "trazado"
        Que = "una válvula con tres tramos se juzga por los dos primeros y da el aviso de D150 (VR-06, FIA, revisar r1 obs. 2)"
    }
    @{
        Nombre = "marca-en-tramo-de-largo-cero-al-salir"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'first: self\.first\.then\(\|\| runs\.clone\(\)\.find\(has_length\)\)\.flatten\(\),'
        Reemplazo = 'first: self.first.then(|| runs.clone().next()).flatten(),'
        Prueba = "ca12_with_a_vertex_repeated_at_the_start_of_a_side_pipe_the_amber_goes_on_the_stretch_that_is_seen"
        Destino = "trazado"
        Que = "con un vértice repetido al salir de la válvula el ámbar cae en el tramo de 0 m (VR-06, ADV-T1-04, revisar r1 obs. 2)"
    }
    @{
        Nombre = "giro-nan-en-la-valvula"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'if !turn\.angle_deg\.is_finite\(\) \{\s+return None;\s+\}'
        Reemplazo = ''
        Prueba = "a_valve_turn_measured_with_a_nan_height_stays_not_evaluable"
        Destino = "trazado"
        Que = "un giro de NaN grados en una válvula da el aviso de D150 en vez de no evaluable (VR-06, FIA-08 de r0, revisar r1 obs. 2)"
    }
    @{
        Nombre = "costado-con-vertice-repetido"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'let d = \[leg\.away\.x - leg\.vertex\.x, leg\.away\.y - leg\.vertex\.y, 0\.0\];'
        Reemplazo = 'let _ = leg; let d = crate::piece_inputs::pipe_direction_at(l, valve.id).map_or([f64::NAN; 3], |d| [d[0], d[1], 0.0]);'
        Prueba = "ca10_a_slope_break_with_a_vertex_repeated_at_the_valve_has_no_pipe_from_the_side"
        Destino = "trazado"
        Que = "el tramo alineado con un vértice repetido en la válvula sale de costado y en ámbar (VR-06, revisar r1 obs. 1)"
    }
    @{
        Nombre = "reja-largo-por-omision"
        Archivo = "crates/redes-core/src/piece_inputs.rs"
        Patron = 'pub fn screen_channel_with\(n: &Node, length_m: Option<f64>\) -> ScreenChannel \{'
        Reemplazo = 'pub fn screen_channel_with(n: &Node, length_m: Option<f64>) -> ScreenChannel { let length_m = length_m.or(Some(0.0));'
        Prueba = "a_recipe_without_the_channel_length_draws_no_channel_and_says_why"
        Destino = "reja_en_su_canal"
        Que = "sin el largo del canal en la receta la reja dibuja y anota un canal de 0 m (VR-07, revisar r1 B3)"
    }
    @{
        Nombre = "reja-canal-de-cero"
        Archivo = "crates/redes-core/src/parts_cadena.rs"
        Patron = 'let canal = screen\.length_m\.map\(\|largo\| \{'
        Reemplazo = 'let canal = Some(screen.length_m.unwrap_or(0.0)).map(|largo| {'
        Prueba = "a_screen_without_the_channel_length_draws_its_frame_and_bars_without_a_channel"
        Que = "sin el largo del canal la reja dibuja losa y muros de 0 m (VR-07, revisar r1 B3)"
    }
    @{
        Nombre = "ambar-distinto-del-aviso"
        Archivo = "crates/redes-core/src/routing.rs"
        Patron = 'pub const SIDE_PIPE_AMBER: \[f32; 3\] = \[0\.867, 0\.496, 0\.084\];'
        Reemplazo = 'pub const SIDE_PIPE_AMBER: [f32; 3] = [0.867, 0.596, 0.084];'
        Prueba = "the_amber_of_the_mark_is_the_warning_colour_of_the_app"
        Paquete = "redes-app"
        Que = "el ámbar de la marca se aparta del color de aviso de la app (VR-06, revisar r1 obs. 5)"
    }
)
if ($Solo -ne "" -and -not ($mutaciones | Where-Object { $_.Nombre -eq $Solo })) {
    Write-Host "No hay ninguna mutación llamada '$Solo'." -ForegroundColor Red
    exit 2
}

$sobrevivieron = @()
$noRestaurados = @()
$aplicables = 0

# Las pruebas corren con cargo-nextest (cada binario en paralelo y falla al primer rojo); sin él, con
# cargo test. Las doc-tests no cuentan: ningún filtro de una mutación nombra una.
$usarNextest = [bool](Get-Command cargo-nextest -ErrorAction SilentlyContinue)
if (-not $usarNextest -and -not $Comprobar) {
    Write-Host "aviso: cargo-nextest no está instalado (cargo install cargo-nextest --locked); las mutaciones corren con cargo test, más lento" -ForegroundColor Yellow
}

for ($indice = 0; $indice -lt $mutaciones.Count; $indice++) {
    $m = $mutaciones[$indice]
    if ($Solo -ne "" -and $m.Nombre -ne $Solo) { continue }
    if ($Solo -eq "" -and ($indice % $Partes) -ne ($Parte - 1)) { continue }

    if (-not $Comprobar) {
        Write-Host ""
        Write-Host "== Mutacion: $($m.Nombre) - $($m.Que)" -ForegroundColor Cyan
    }

    if (-not (Test-Path -LiteralPath $m.Archivo -PathType Leaf)) {
        Write-Host "   $($m.Nombre): no existe $($m.Archivo)." -ForegroundColor Yellow
        $sobrevivieron += "$($m.Nombre) (no aplicable: falta el archivo)"
        continue
    }

    try {
        $fuente = Read-SourceText $m.Archivo
    }
    catch {
        Write-Host "   $($m.Nombre): $($m.Archivo) no es UTF-8 válido." -ForegroundColor Yellow
        $sobrevivieron += "$($m.Nombre) (no aplicable: no es UTF-8)"
        continue
    }
    $original = $fuente.Text
    # Sensible a mayusculas y una sola aparicion. `[regex]::Replace(texto, patron, reemplazo, 1)` tomaba
    # el 1 por RegexOptions.IgnoreCase y cambiaba todas las apariciones (retro 17/12). Un patron que
    # aparece varias veces falla en vez de mutar la primera: cual es la primera cambia cuando alguien
    # edita el archivo, y la mutacion pasaria a otro sitio sin que nadie lo vea.
    $apariciones = [regex]::Matches($original, $m.Patron).Count
    if ($apariciones -gt 1 -and -not $m.Todas) {
        Write-Host "   $($m.Nombre): el patron aparece $apariciones veces en $($m.Archivo); hazlo unico o declara Todas = `$true si la mutacion es cambiarlas todas." -ForegroundColor Yellow
        $sobrevivieron += "$($m.Nombre) (no aplicable: el patron aparece $apariciones veces)"
        continue
    }
    $cuantas = if ($m.Todas) { -1 } else { 1 }
    $mutado = [regex]::new($m.Patron).Replace($original, $m.Reemplazo, $cuantas)
    if ($mutado -eq $original) {
        Write-Host "   $($m.Nombre): no se pudo aplicar (el patron ya no esta en $($m.Archivo))." -ForegroundColor Yellow
        $sobrevivieron += "$($m.Nombre) (no aplicable)"
        continue
    }
    $aplicables++
    if ($Comprobar) { continue }

    $hashAntes = Get-Sha256 $m.Archivo
    $respaldo = "$($m.Archivo).mutacion.bak"
    [IO.File]::Copy($m.Archivo, $respaldo, $true)

    try {
        Write-SourceText $m.Archivo $mutado $fuente.Bom
        # Con `Destino` se corre solo ese binario de pruebas (tests/<Destino>.rs): si no, los
        # binarios anteriores imprimen "test result: ok. 0 passed" y la mutacion pareceria viva.
        $destino = @()
        if ($m.Destino) { $destino = @("--test", $m.Destino) }
        # `Paquete`: crate cuyas pruebas corren (por defecto redes-core). La app solo tiene pruebas
        # unitarias en su binario, así que no necesita `Destino`.
        $paquete = "redes-core"
        if ($m.Paquete) { $paquete = $m.Paquete }
        # nextest: 0 todas pasan, 4 ningún filtro casa (--no-tests=fail), 100 alguna falla.
        if ($usarNextest) {
            $salida = (& cargo nextest run -p $paquete @destino --no-tests=fail $m.Prueba 2>&1 | Out-String)
            $codigo = $LASTEXITCODE
            $ningunaCasa = $codigo -eq 4
            $pasa = $codigo -eq 0
            $falla = $codigo -eq 100
        }
        else {
            $salida = (& cargo test -p $paquete @destino $m.Prueba 2>&1 | Out-String)
            $ningunaCasa = $salida -match "test result: ok" -and $salida -notmatch "running [1-9]"
            $pasa = $salida -match "test result: ok"
            $falla = $salida -match "test result: FAILED|error: test failed"
        }
        # Un mutante que no compila no lo tumbo ninguna prueba: antes contaba como detectado
        # (`inspector-peso-despiece-oculto` tras quitar `WeightLine` de la fachada, retro 17/12).
        if ($salida -match 'error\[E\d{4}\]|error: could not compile') {
            Write-Host "   NO COMPILA: el mutante no llega a las pruebas; reescribe el reemplazo para que compile" -ForegroundColor Red
            $primerError = ($salida -split "`n" | Where-Object { $_ -match '^error' } | Select-Object -First 1)
            if ($primerError) { Write-Host "   $($primerError.Trim())" -ForegroundColor Red }
            $sobrevivieron += "$($m.Nombre) (no compila)"
        }
        # Un filtro que no casa con ninguna prueba también da "test result: ok. 0 passed": pasó
        # con `registro-acceso-siempre-editable` cuando RD-M9 renombró su prueba (F15-03).
        elseif ($ningunaCasa) {
            Write-Host "   NINGUNA PRUEBA casa con el filtro '$($m.Prueba)': renombrada o borrada" -ForegroundColor Red
            $sobrevivieron += "$($m.Nombre) (no aplicable: ninguna prueba casa con '$($m.Prueba)')"
        }
        elseif ($pasa) {
            Write-Host "   SOBREVIVIO: la suite pasa con el codigo roto ($($m.Prueba))" -ForegroundColor Red
            $sobrevivieron += $m.Nombre
        }
        elseif ($falla) {
            Write-Host "   Detectada por $($m.Prueba)" -ForegroundColor Green
        }
        else {
            Write-Host "   SIN VEREDICTO: cargo termino sin resultado de pruebas" -ForegroundColor Red
            $sobrevivieron += "$($m.Nombre) (sin veredicto de cargo)"
        }
    }
    finally {
        # Siempre: si el árbol se queda mutado, el siguiente commit sería una bomba.
        [IO.File]::Copy($respaldo, $m.Archivo, $true)
        # La copia trae la fecha del respaldo, anterior a la del mutante compilado: sin tocarla,
        # cargo no recompila y la mutacion sigue dentro del binario de la siguiente prueba (F21-08).
        (Get-Item $m.Archivo).LastWriteTime = Get-Date
        if ((Get-Sha256 $m.Archivo) -eq $hashAntes) {
            Remove-Item $respaldo -Force -ErrorAction SilentlyContinue
        }
        else {
            # El respaldo se queda junto al archivo para recuperarlo a mano.
            Write-Host "   $($m.Archivo) NO quedo identico al original (respaldo en $respaldo)" -ForegroundColor Red
            $noRestaurados += $m.Archivo
        }
    }
}

Write-Host ""
if ($noRestaurados.Count -gt 0) {
    Write-Host "Archivos que no quedaron byte a byte como antes de mutarlos:" -ForegroundColor Red
    $noRestaurados | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
    exit 3
}
if ($Comprobar) {
    if ($sobrevivieron.Count -gt 0) {
        Write-Host "Mutaciones cuyo patron no aplica:" -ForegroundColor Red
        $sobrevivieron | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
        exit 1
    }
    Write-Host "Los $aplicables patrones aplican." -ForegroundColor Green
    exit 0
}
if ($sobrevivieron.Count -gt 0) {
    Write-Host "Mutaciones que la suite NO detecta:" -ForegroundColor Red
    $sobrevivieron | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
    exit 1
}
Write-Host "Todas las mutaciones fueron detectadas." -ForegroundColor Green
# El último `cargo test` de una mutación termina con 101 (fallo esperado). Sin este `exit 0`, el
# proceso hereda ese código y el job se marca en rojo aunque todo haya ido bien.
exit 0
