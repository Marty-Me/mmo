@echo off
rem Starts a local server and two game windows. The second character walks by itself.
cd /d "%~dp0"
start "MMO server" server.exe
start "" client.exe
start "" client.exe --autowalk
