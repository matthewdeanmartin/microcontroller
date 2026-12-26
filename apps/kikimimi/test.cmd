@echo off
call "C:\Program Files\Microsoft Visual Studio\2022\Community\Common7\Tools\VsDevCmd.bat" -arch=x64 -no_logo
if errorlevel 1 exit /b 1
if not exist .local mkdir .local
cl /nologo /O2 /std:c11 /Fo.local\test.obj /Fe.local\test.exe test_alarm.c && .local\test.exe
