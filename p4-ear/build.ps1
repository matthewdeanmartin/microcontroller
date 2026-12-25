$ErrorActionPreference = 'Stop'
Remove-Item Env:MSYSTEM -ErrorAction SilentlyContinue
$env:PYTHONUTF8 = '1'
$env:IDF_PATH = 'C:/Espressif/frameworks/esp-idf-v5.5.3'
$env:IDF_TARGET = 'esp32p4'
$env:IDF_TOOLS_PATH = 'C:/Espressif'
$env:IDF_PYTHON_ENV_PATH = 'C:/Espressif/python_env/idf5.5_py3.11_env'
$env:ESP_ROM_ELF_DIR = 'C:/Espressif/tools/esp-rom-elfs/20241011'
$env:Path = "$env:IDF_PYTHON_ENV_PATH/Scripts;C:/Espressif/tools/cmake/3.30.2/bin;C:/Espressif/tools/ninja/1.12.1;C:/Espressif/tools/riscv32-esp-elf/esp-14.2.0_20251107/riscv32-esp-elf/bin;$env:Path"
Set-Location $PSScriptRoot
python -X utf8 "$env:IDF_PATH/tools/idf.py" -B build build
exit $LASTEXITCODE
