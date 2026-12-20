# Pruebas de feature: inventario de adopción

Qué feature principal de [docs/02](../02-features.md) ya tiene una prueba de punta a punta por su
interfaz pública, cuál solo la tiene a medias y cuál falta. Lo pide el plan de pruebas de
[determinismo.md](determinismo.md): cada feature deja una prueba que corre en `check` para siempre y
que, grabada, es el video de su demo (`scripts/demo.ps1 <feature>`, guiones en `demos/`).

Hecho el 2026-12-14 leyendo los tests de la rama `fabrica/configurar`. Los 105 nombres citados se
cruzaron ese día con `scripts/demo.ps1 -ListarTests` (1656 tests del workspace): existen todos.

Qué cuenta como prueba de punta a punta:
- **CLI**: un test de `crates/redes-cli/tests/` que corre el binario `redes` real y mira el sobre, la
  salida y los archivos.
- **app**: un test de `crates/redes-app/src/` que monta la ventana en el `Runtime` de Rune sin
  ventana (`view` + `State`), pulsa sus controles por clave y mira el estado o el árbol. No corre el
  binario `redes-app` ni compara la imagen: eso es lo que dice «sin golden de imagen».
- Una prueba solo del núcleo (`crates/redes-core/tests/`) no cuenta: deja la feature `parcial`.

Estado: **activo** (hay prueba de punta a punta) · **parcial** (falta una parte, dicha en la fila) ·
**pendiente** (no hay; queda así en el mapa de determinismo hasta escribirla).
Archivos: `cli/` = `crates/redes-cli/tests/`, `app/` = `crates/redes-app/src/`, `core/` = `crates/redes-core/tests/`.

## Inventario

| Feature (id para `demo`) | docs/02 | Interfaz | Prueba existente (archivo::test) | Estado |
|---|---|---|---|---|
| `importar-plan` | §2.1 | CLI | `cli/contrato.rs::importar_plan_en_seco_da_el_informe_completo_sin_escribir`, `cli/crs.rs::a_psad56_plan_with_crs_and_transformation_on_the_command_line_is_reprojected` | activo |
| `dxf-ida-vuelta` | §2.1, §11 | CLI | `cli/dxf_round_trip.rs::the_pressure_network_comes_back_whole`, `cli/contrato.rs::un_dxf_ajeno_da_e_fmt_not_redes_sin_tocar_el_proyecto` | activo |
| `referencia-z` | §2.1 | CLI | `cli/dxf_round_trip.rs::the_height_reference_makes_the_round_trip` | activo |
| `reimportar` | §2.1 | CLI + app | `cli/reimportar.rs::reimportar_conserva_la_revision_y_reinicia_lo_que_cambio`, `app/cli_equals_app.rs::the_cli_and_the_app_reimport_alike` | activo |
| `ingesta-por-skill` (SWMM, EPANET, curvas) | §2.1, §13 | skill → CLI | `cli/curvas_entrada.rs::the_translation_keeps_every_contour_vertex_with_its_elevation`; SWMM y EPANET solo en `core/ingesta.rs::un_swmm_en_cms_entra_con_saltos_y_secciones` | parcial: falta SWMM y EPANET a plan por la CLI |
| `catalogo` | §2.2 | CLI | `cli/catalogo.rs::the_delivery_assigns_catalogues_by_zone_and_by_link`, `cli/catalogo.rs::following_the_skill_gives_catalogues_the_cli_accepts` | activo |
| `revision` (aprobar, observar, cerrar, reabrir) | §3 | CLI + app | `cli/contrato.rs::las_observaciones_tienen_historial`, `cli/canal.rs::an_applied_review_is_saved_with_its_command`, `app/inspector/tests.rs::the_card_s_actions_go_to_the_journal_and_its_history` | activo |
| `proyecto-aprobar` | §3, §12.2 | CLI + app | `cli/contrato.rs::aprobar_el_proyecto_con_observados_devuelve_e_state_observed`, `app/cli_equals_app.rs::the_cli_and_the_app_approve_the_project_and_reopen_alike` | activo |
| `buscar` (Ctrl K y filtro) | §3 | app | `app/search/tests.rs::choosing_a_result_selects_it_and_frames_it_for_review`, `app/search/tests.rs::the_observed_filter_leaves_only_those_in_view` | activo; demo `demos/buscar.app.json` |
| `vista-3d` (GPU, pintor, cámaras, foco) | §3 | app | `app/gpu_choice.rs::the_gpu_view_is_the_default`, `app/main.rs::el_boton_foco_acerca_la_camara`, `app/review_view/tests.rs::a_click_selects_without_moving_the_camera` | activo, sin golden de imagen |
| `corte-rayosx-explosion` | §3 | app | `app/section_view.rs::the_section_along_a_link_frames_its_end_up_close`, `app/main.rs::el_boton_explosion_separa_la_pieza`, `app/main.rs::painter_only_modes_draw_with_the_painter` | activo, sin golden de imagen |
| `arbol-y-capas` | §3 | app | `app/network_tree/tests.rs::the_selection_goes_from_the_tree_to_the_view_and_back`, `app/main.rs::the_shared_structures_are_a_layer_with_their_count` | activo |
| `perfil-fijo` | §3 | app | `app/profile_strip/tests.rs::the_profile_of_the_selection_is_always_under_the_view`, `app/profile_strip/tests.rs::a_click_on_the_profile_selects` | activo |
| `deshacer` | §3 | app | `app/observaciones.rs::undo_and_redo_buttons_restore_each_review_step`, `app/cli_equals_app.rs::assigning_a_model_and_undoing_gives_the_project_back_exactly` | activo |
| `rescate` (cerrar sin perder, atajos) | §3 | app + CLI | `app/versioned_scripts.rs::the_rescue_walkthrough_recovers_undoes_redoes_and_saves`, `app/rescue_window.rs::ca01_closing_with_changes_leaves_the_rescue_beside_the_redes`, `cli/rescate.rs::ca08_a_cli_save_keeps_the_terrain_a_rescue_cites` | activo; demo `demos/rescate.app.json` |
| `vista-de-cerca` (bocas al eje, clic por lo dibujado, Acercar, cadena horneada, halo) | §3, §4, §6, §14 | app + CLI | `app/versioned_scripts.rs::feature_vista_de_cerca_the_pinned_valve_sits_on_its_pipes_and_a_click_picks_what_is_drawn`, `cli/vista_de_cerca.rs` (CA-03, CA-05, CA-13 a CA-15), `core/escena.rs` (CA-07 a CA-10, CA-12) | activo; demo `demos/vista-de-cerca.app.json` (VR-01, VR-02, VR-03, VR-08) |
| `paridad-cli-app` (ficha del objeto, historial, aspecto del terreno, rescate visible, red y colector, guardia PARIDAD) | §4, §12.1, §12.2 | CLI + app | `cli/paridad_cli_app.rs::feature_paridad_cli_app_the_cli_reads_what_the_window_shows`, `cli/objeto_ver.rs`, `cli/historial.rs`, `cli/terreno_aspecto.rs`, `cli/lista_info_perfil.rs`, `cli/rescate.rs`, `cli/lectura_hostil.rs`, `app/paridad/tests.rs` (guardia PARIDAD, CA-22…CA-24), `app/inspector/card_parity_tests.rs` | activo; demo `demos/paridad-cli-app.tape` (ROADMAP 15) |
| `guardar` (segundo plano, atómico) | §3 | app | `app/saving.rs::the_default_writer_is_the_atomic_project_save`, `app/main.rs::a_failed_save_keeps_the_project_dirty` | activo |
| `solo-lectura` | §3 | app | `app/main.rs::el_inspector_no_edita_parametros_del_diseno`, `app/cli_equals_app.rs::the_window_changes_the_project_only_through_the_session` | activo |
| `abrir-proyecto` | §3 | app | `app/main.rs::abrir_un_archivo_inexistente_no_cae_al_demo`, `app/main.rs::sin_candidatos_carga_el_demo` | activo |
| `capturas` (`--snap`, `--seleccion`, `--script`) | §3 | app | `app/snapshot_scenes.rs::an_unknown_or_missing_code_is_a_clear_error`, `app/versioned_scripts.rs::every_versioned_walkthrough_finds_each_key_it_presses`, `app/versioned_scripts.rs::the_search_walkthrough_presses_its_keys` | parcial: ninguna prueba corre el binario `redes-app --snap` |
| `inspector` | §4 | app | `app/cli_equals_app.rs::the_inspector_lists_every_attribute_of_a_manhole_and_a_pipe_like_the_cli`, `app/main.rs::the_inspector_says_the_measured_lengths_are_grid_lengths`, `app/sheet_link.rs::the_inspector_names_the_sheet_of_a_manhole_and_its_status` | activo |
| `piezas-de-respaldo` («sin dato», dibujo dicho) | §5 | app | solo `core/piezas_de_respaldo.rs::a_manhole_is_its_declared_inner_diameter_inside_with_its_wall_outside` | **pendiente** |
| `respaldo-visual` (tubo de cerca en la GPU, accesorio con bocas y codo curvo, rótula, válvula en un quiebre en ámbar, reja en su canal) | §5, §6 | app + CLI | `app/versioned_scripts.rs::feature_respaldo_visual_the_unbaked_chain_is_drawn_for_review` (guion de la app y `redes validar --solo cambio_direccion` con el binario real), `core/respaldo_visual.rs` (CA-01…CA-23), `cli/respaldo_visual.rs` (CA-10, CA-13), `app/paridad/tests.rs::ca14_the_side_pipe_mark_has_its_row_and_the_note_is_objeto_ver` | activo, sin golden de imagen; demo `demos/respaldo-visual.app.json` y `demos/respaldo-visual-cli.tape` (VR-04…VR-07) |
| `validar` | §6 | CLI + app | `cli/validar.rs::validar_es_un_informe_con_resumen_y_hallazgos`, `cli/validar.rs::each_finding_names_the_source_of_its_threshold`, `app/validacion.rs::validar_y_navegar_a_un_hallazgo` | activo; demo `demos/validar.tape` |
| `cantidades` (y CSV) | §7 | CLI + app | `cli/contrato.rs::cantidades_publica_filas_y_totales`, `app/cli_equals_app.rs::the_cli_and_the_app_write_the_same_files` | activo; CSV con golden (`core/golden_exportaciones.rs::csv_de_cantidades_de_la_esperanza`) |
| `despiece-y-peso` | §7 | CLI | `cli/pieza_propia.rs::a_declared_density_weighs_its_line_of_the_bill`, `cli/hornear.rs::cached_pieces_need_no_blender_and_missing_data_keeps_the_fallback` | activo |
| `tornilleria-por-union` | §7 | CLI | solo `core/despiece_uniones.rs::each_flanged_joint_counts_its_bolts_once_with_their_source` | **pendiente** |
| `biblioteca-hornear` | §8 | CLI | `cli/hornear.rs::cached_pieces_need_no_blender_and_missing_data_keeps_the_fallback`, `cli/hornear.rs::blender_bakes_a_batch_once_and_the_cache_serves_it_again` (con Blender) | activo |
| `biblioteca-compartida` | §8 | CLI | `cli/biblioteca_compartida.rs::two_projects_draw_the_same_shared_elbow_without_blender`, `cli/biblioteca_limpiar.rs::cleaning_leaves_what_the_manifest_lists_and_the_projects_draw` | activo |
| `biblioteca-aplicar` | §8 | CLI + app | `cli/contrato.rs::biblioteca_aplicar_no_mueve_los_vertices_del_diseno`, `app/cli_equals_app.rs::the_cli_and_the_app_leave_the_same_project_for_the_same_piece` | activo |
| `pieza-propia` | §8 | CLI | `cli/pieza_propia.rs::a_piece_modelled_with_the_skill_enters_with_its_breakdown_and_adds_up` | activo |
| `fichas` | §8 | CLI + app | `cli/ficha.rs::a_manhole_gets_its_sheet_and_status`, `app/sheet_link.rs::the_inspector_says_sin_ficha_when_no_sheet_covers_the_object` | activo |
| `biblioteca-jerarquica` (elemento, capas, ensambles, elemento por nodo) | §8 | CLI | `cli/biblioteca_jerarquica.rs::importing_an_element_copies_it_into_the_layer_and_indexes_it`, `cli/biblioteca_jerarquica.rs::the_tree_multiplies_the_quantities_down_to_the_base_pieces`, `cli/biblioteca_jerarquica.rs::a_plan_with_the_official_valve_pins_it_and_the_project_opens_without_libraries`, `cli/biblioteca_oficial.rs::the_official_layer_is_valid_without_a_single_warning` | activo |
| `topografia` (y su calidad) | §9 | CLI | `cli/topografia.rs::the_translated_survey_validates_dry_and_then_imports`, `cli/calidad_topografia.rs::duplicates_and_a_spike_are_warned_with_coordinates_and_numbers` | activo |
| `nube-las` | §9 | CLI | `cli/nube_las.rs::a_classified_cloud_enters_with_its_ground_only` | activo |
| `superficies` | §9 | CLI + app | `cli/superficies.rs::surfaces_are_imported_listed_chosen_and_removed`, `app/cli_equals_app.rs::choosing_the_reference_surface_and_undoing_gives_it_back` | activo |
| `ortofoto` | §9 | CLI | `cli/ortofoto.rs::the_import_reports_the_photo_and_what_it_misses`, `cli/ortofoto.rs::the_photo_changes_no_output` | activo; en la app sin prueba (`ortho_gpu.rs` no tiene tests) |
| `terreno-en-la-vista` (sombreado, rampa, curvas, obras visibles, densidad, suavizada) | §9 | app | `app/main.rs::the_terrain_section_drives_the_look_and_the_legend`, `app/main.rs::the_terrain_panel_turns_the_contours_on`, `app/main.rs::works_visible_opens_the_terrain_around_the_works` | activo, sin golden de imagen |
| `crs` (obligatorio, reproyección, área de uso) | §10 | CLI | `cli/crs.rs::a_new_project_without_crs_is_e_crs_and_writes_nothing`, `cli/crs.rs::exports_take_crs_and_a_dxf_refuses_degrees`, `cli/topografia.rs::coordinates_of_another_zone_fail_with_e_crs_fuera_de_area` | activo |
| `epoca` | §10 | CLI | `cli/epoca.rs::deliveries_in_two_epochs_warn` | activo |
| `exportar-dxf` (R12) | §11 | CLI | `cli/dxf_r12.rs::the_chain_goes_out_as_r12_files_autocad_opens`, `cli/salidas.rs::one_network_per_dxf_and_per_geojson` | activo; golden `core/golden_exportaciones.rs::dxf_r12_de_la_esperanza` |
| `exportar-geojson` | §11 | CLI | `cli/salidas.rs::the_geojson_carries_only_the_approved_when_asked`, `cli/salidas.rs::the_terrain_goes_out_as_its_triangles` | activo; golden `core/golden_exportaciones.rs::geojson_de_la_esperanza` |
| `exportar-planta` | §11 | CLI | `cli/planta.rs::the_plan_never_writes_a_length_or_slope_nobody_declared` | activo |
| `exportar-perfiles` | §11 | CLI | `cli/perfiles.rs::the_profile_of_the_chain_has_its_layers_texts_and_the_heights_of_redes_perfil` | activo |
| `exportar-blender` | §11 | CLI | `cli/exportar_blender.rs::blender_builds_the_scene_and_the_same_project_gives_the_same_text` (con Blender), `cli/exportar_blender.rs::without_blender_it_fails_and_writes_nothing` | activo |
| `exportar-ifc` | §11 | CLI | `cli/exportar_ifc.rs::ifcopenshell_writes_the_model_and_reads_it_back` (con Blender e IfcOpenShell) | activo |
| `exportar-gltf` | §11 | CLI + app | solo `app/cli_equals_app.rs::the_cli_and_the_app_write_the_same_files` (los dos escriben lo mismo; nadie relee el `.glb`) | parcial: falta releer el `.glb` y `--sin-terreno` |
| `perfil` (SVG y JSON) | §11 | CLI | `cli/perfil.rs::perfil_desde_hasta_escribe_svg_y_json` | activo |
| `vista-svg` | §11 | CLI | — | **pendiente** |
| `acta` | §11 | CLI + app | `cli/acta.rs::acta_csv_y_html_con_las_observaciones` | activo; golden `core/golden_exportaciones.rs::acta_csv_de_la_esperanza` |
| `proyecto-diff` | §11 | CLI | `cli/contrato.rs::proyecto_diff_reporta_altas_bajas_y_cambios_y_escribe_csv` | activo |
| `contrato-cli` (sobre, salida, errores) | §12.1 | CLI | `cli/contrato.rs::todo_sobre_declara_su_esquema_y_su_ok`, `cli/errores.rs::each_error_exits_with_the_code_the_catalogue_publishes` | activo |
| `esquema` | §12.1 | CLI | `cli/esquema.rs::every_command_is_published_with_the_arguments_its_help_shows`, `cli/esquema.rs::every_code_the_sources_emit_is_in_the_catalogue` | activo; golden `cli/golden_esquema.rs::esquema_completo` |
| `aplicar-lote` | §12.1 | CLI | `cli/aplicar.rs::a_batch_leaves_the_same_project_as_its_commands_one_by_one`, `cli/aplicar.rs::a_batch_with_one_invalid_command_writes_nothing` | activo |
| `proyecto-nuevo-y-demos` | §12.2, §14 | CLI | `cli/contrato.rs::un_proyecto_nuevo_se_crea_y_se_puede_leer`, `cli/contrato.rs::los_proyectos_de_demo_abren` | parcial: `proyecto plantilla` no lo corre ninguna prueba |
| `paquete` | §14 | CLI | `cli/hornear_paquete.rs::the_packaged_binary_finds_its_recipes_and_bakes_from_the_cache_without_blender` | parcial: `scripts/empaquetar.ps1` no se prueba |

Cuenta: 54 features; 46 activas (4 de ellas sin golden de imagen), 5 parciales y 3
pendientes.

## Cuál escribir primero

Ordenadas por el riesgo que cubren (los tres de [REVIEW.md](../../REVIEW.md): número sin fuente,
proyecto dañado, contrato roto), no por el tamaño de la feature.

1. **`piezas-de-respaldo` por la app** (número sin fuente). Es donde un tamaño inventado entra sin
   que nadie lo vea: el dibujo de una pieza sin `.glb`. Hoy solo la prueba el núcleo. La prueba:
   sobre `proyecto catalogo-total`, para cada familia con respaldo, un nodo sin su medida principal
   da «sin dato» en el inspector y en `objeto lista`, y lo que se dibuja de presentación sale como
   línea «dibujo: …», nunca como dato. Cierra también la fila «número sin fuente» del mapa, que hoy
   está en texto para todo lo que no es el tipo `Dato`.
2. **`tornilleria-por-union` por la CLI** (número sin fuente). `cantidades --grupo despiece` sobre un
   plan con bridas: pernos contados una vez por unión con su fuente, y «—» cuando no hay fuente.
   Hoy solo en el núcleo, y es una cifra que va a una lista de materiales.
3. ~~**Goldens del contrato**~~: hechos el 2026-12-14 (`cli/golden_esquema.rs`,
   `core/golden_exportaciones.rs`).
4. **Proyecto dañado por la CLI**: cada importación rechazada (plan, topografía, ortofoto, catálogo)
   deja el `.redes` idéntico byte a byte, como ya hace `canal.rs` con la revisión. Complementa las
   propiedades `comando-fallido-intacto` y `guardar-abrir-identidad`.
5. Después, por orden: `capturas` con el binario real (`redes-app --snap` a un PNG y `--tree` con la
   selección); `exportar-gltf` releyendo el
   `.glb`; `vista-svg`; SWMM y EPANET a plan por la CLI; `proyecto plantilla`.

## Guiones de demo

`scripts/demo.ps1 <feature>` busca `demos/<feature>.tape` (CLI, vhs) o `demos/<feature>.app.json`
(app). El formato está en la cabecera del script. Hay dos de ejemplo:
- `demos/validar.tape`: crea La Esperanza y la valida (CLI).
- `demos/buscar.app.json` con `demos/buscar.guion.json`: abre La Esperanza, orbita, acerca y busca
  `PZ-007` con Ctrl K (app; graba Rune con `--video`, o la ventana con `-Grabador gdigrab`).
- `demos/vista-de-cerca.app.json` con `demos/vista-de-cerca.guion.json`: la cadena demo horneada con
  VL-111 fijada (el campo `preparar` del manifiesto corre `redes biblioteca fijar` sobre una copia en
  la carpeta de trabajo, con la capa oficial del repo); su prueba de feature, en `versioned_scripts.rs`,
  reproduce el guion y comprueba cada paso.
- `demos/paridad-cli-app.tape`: sobre una copia de la cadena con VL-111 fijada, la CLI lee lo que
  muestra la ventana (válvulas de agua, fichas de TB-112 y VL-111, aspecto del terreno y curvas,
  historial, colector por PZ-304) y el rescate que deja una ventana cerrada sin guardar, sin tocarlo.
- `demos/respaldo-visual.app.json` con `demos/respaldo-visual.guion.json`: la cadena sin hornear
  (`"proyecto": "cadena"`) a 2,5 m de VL-110, y por la búsqueda AX-002, AX-001, TB-003, VL-108 en ámbar
  (también en planta) y RJ-002 en planta en su canal, y la lista de hallazgos hasta el aviso de VL-108;
  `demos/respaldo-visual-cli.tape` (`scripts/demo.ps1 respaldo-visual-cli`) da el mismo aviso con
  `redes validar --solo cambio_direccion` y la nota con `objeto ver`. Las dos partes las comprueba
  `feature_respaldo_visual_…` en `versioned_scripts.rs`.

`versioned_scripts.rs` recorre también `demos/`: todo `--script` necesita su fila en `WALKTHROUGHS`
y se reproduce en `check`, teclas (`key`, con `cmd`) y texto (`type`) incluidos. El de `buscar` tiene
además `the_search_walkthrough_presses_its_keys`, que comprueba que acaba con PZ-007 seleccionado.

Ninguno de los dos se ha grabado todavía (sin binarios nuevos y sin permiso para correr la app el
2026-12-14). El `.tape` generado pasa `vhs validate`.
