@echo off
setlocal
if "%~1"=="" goto :help
"%~dp0runtime\python.exe" -I -X utf8 "%~dp0server\win_server.py" %*
exit /b %errorlevel%
:help
echo servidor setup "D:\Musica"
echo servidor status ^| enable ^| disable ^| pause ^| resume ^| run ^| address ^| https ^| https-off ^| acceso ^| users
echo servidor invite NOMBRE [--download] [--upload] [--jam]
echo servidor permissions NOMBRE [--download] [--upload] [--jam]
echo servidor renew NOMBRE ^| revoke NOMBRE
