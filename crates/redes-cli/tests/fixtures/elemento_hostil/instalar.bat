@echo off
rem Fixture hostil de F25-02 (docs/28, apartado 7): si alguien ejecuta este archivo, deja EJECUTADO.txt
rem a su lado. Un elemento solo trae datos: validarlo lo rechaza (E_BIB_ARCHIVO_NO_ADMITIDO) y no lo ejecuta.
echo ejecutado> "%~dp0EJECUTADO.txt"
