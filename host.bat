@echo off
rem Starts a server that other computers can join with the code in join-code.txt.
cd /d "%~dp0"
server.exe --bind 0.0.0.0:5000
pause
