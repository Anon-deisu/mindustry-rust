@echo off
cd /d "%~dp0"
start "" "%~dp0Mindustry.exe" --assets "%~dp0target/assets" --locale zh_CN --data-dir "%~dp0target/preview-user-data"
