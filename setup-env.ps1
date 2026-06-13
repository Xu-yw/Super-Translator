# SuperTranslator 开发环境设置
# 用法: . .\setup-env.ps1

$env:RUSTUP_HOME = "D:\CC\rust\rustup"
$env:CARGO_HOME = "D:\CC\rust\cargo"
$env:MINGW_HOME = "D:\CC\mingw64\mingw64"
$env:OLLAMA_MODELS = "D:\CC\ollama\models"
$env:LLVM_MINGW = "D:\CC\llvm-mingw\llvm-mingw-20260602-ucrt-x86_64"
$env:PATH = "D:\CC\rust\cargo\bin;$env:LLVM_MINGW\bin;$env:MINGW_HOME\bin;" + $env:PATH

Write-Host "Rust/Cargo + LLVM MinGW 环境已设置 (D盘)" -ForegroundColor Green
