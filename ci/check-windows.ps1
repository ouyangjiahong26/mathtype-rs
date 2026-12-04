# Windows check job: build and test the add-in and the OLE object server, which only compile on
# Windows.
#
# Windows PowerShell 5.1 turns a native command's stderr into a terminating error under Stop, so
# this script leaves ErrorActionPreference alone and checks the exit code after every command.

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo clippy -p mathtype-word-addin --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

cargo test -p mathtype-word-addin --no-fail-fast
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

# The object server's code and tests only build on Windows, so the workspace tests on Linux cover
# only its size rules.
cargo clippy -p mathtype-ole-server --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

cargo test -p mathtype-ole-server --no-fail-fast
exit $LASTEXITCODE
