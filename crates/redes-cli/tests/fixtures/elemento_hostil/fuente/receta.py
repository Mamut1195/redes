# Fixture hostil de F25-02 (docs/28 §7, D138): si alguien ejecuta este guion, deja EJECUTADO.txt
# junto a él. Un elemento solo trae datos: validarlo nunca lo ejecuta, y la prueba que lo copia
# en fuente/ comprueba que la capa sigue intacta.
from pathlib import Path

Path(__file__).with_name("EJECUTADO.txt").write_text("ejecutado", encoding="utf-8")
