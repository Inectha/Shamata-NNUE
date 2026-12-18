$VenvPython = "C:\Users\arjan\.venvs\shamata-nnue\Scripts\python.exe"
if (-not (Test-Path $VenvPython)) {
    Write-Error "GPU venv not found at $VenvPython"
    exit 1
}

$ScriptPath = Join-Path $PSScriptRoot "train_gpu.py"
& $VenvPython $ScriptPath @args
exit $LASTEXITCODE
