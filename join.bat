@echo off
rem Joins a server that somebody else runs.
cd /d "%~dp0"
set /p ADDRESS="Server address: "
set /p CODE="Join code: "
client.exe --server "%ADDRESS%" --key "%CODE%"
if errorlevel 1 pause
