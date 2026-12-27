@echo off
setlocal
echo === GlassBoard Windows Release Builder ===
where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] Rust/Cargo not found. Install from https://rustup.rs/ and Visual Studio C++ Build Tools.
    pause
    exit /b 1
)
cargo build --release --workspace
if errorlevel 1 (
    echo.
    echo [ERROR] Build failed. Copy the compiler error above to fix it.
    pause
    exit /b 1
)
if not exist dist mkdir dist
copy /Y target\release\glassboard.exe dist\glassboard.exe >nul
copy /Y target\release\glassboard_apo.dll dist\glassboard_apo.dll >nul
echo.
echo [OK] Build complete! Files ready in: %CD%\dist\
echo      - dist\glassboard.exe
echo      - dist\glassboard_apo.dll
pause
