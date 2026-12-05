@echo off
REM Build AntiSplit for Windows. Needs Rust from https://rustup.rs
cargo build --release
if errorlevel 1 exit /b 1
echo.
echo Done: target\release\AntiSplit.exe
