$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$tests = @(
  "tests/auto.test.cjs", "tests/decoder.test.cjs", "tests/discovery.test.cjs",
  "tests/mesh.test.cjs", "tests/multipart.test.cjs", "tests/page.test.cjs",
  "tests/scene.test.cjs", "tests/engine.test.cjs"
)
foreach ($test in $tests) { node --test $test }
$files = @(
  "extension/content.js", "extension/nexus-renderer.js", "extension/nexus-discovery.js",
  "extension/nexus-acquisition.js", "extension/nexus-jt-transfer-bridge.js",
  "core/crates/nexus-engine/src/page.js"
)
foreach ($file in $files) { node --check $file }
Write-Host "Nexus JavaScript checks passed."
