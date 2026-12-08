@echo off
chcp 936 >nul
cd /d "%~dp0"

set EXE=target\release\rustatlas.exe
if not exist "%EXE%" set EXE=target\debug\rustatlas.exe
if not exist "%EXE%" (
    echo.
    echo   找不到 rustatlas.exe，请先构建：
    echo       cargo build --release
    echo.
    pause
    exit /b 1
)

rem 拖一个 .shp 到本文件上，直接用它启动；否则打开示例数据。
if not "%~1"=="" (
    set SHP=%~1
) else (
    set SHP=samples\ArcGIS_Resource\ArcGIS Pro批量出图示例数据\面.shp
)

if exist "%SHP%" (
    "%EXE%" "%SHP%"
) else (
    "%EXE%"
)
