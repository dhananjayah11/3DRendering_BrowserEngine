@echo off
setlocal
cd /d "%~dp0"
where node >nul 2>nul || (echo Node.js is required.& exit /b 1)
for %%T in (
  tests\auto.test.cjs tests\decoder.test.cjs tests\discovery.test.cjs
  tests\mesh.test.cjs tests\multipart.test.cjs tests\page.test.cjs
  tests\scene.test.cjs tests\engine.test.cjs
) do (node --test "%%T" || exit /b 1)
for %%F in (
  extension\content.js extension\nexus-renderer.js extension\nexus-discovery.js
  extension\nexus-acquisition.js extension\nexus-jt-transfer-bridge.js
  core\crates\nexus-engine\src\page.js
) do (node --check "%%F" || exit /b 1)
echo Nexus JavaScript checks passed.
