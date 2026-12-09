# Resume the native preview without rebuilding

Use only the exact previously built development executable and its adjacent ANGLE DLLs. The new option does not overwrite or replace the Cargo output executable:

```powershell
python scripts/verify-native-preview.py --existing-exe "<actual path to urn-engine-demo.exe>"
```

The script copies the selected executable into a fresh timestamped directory, verifies the staged file hashes, and runs the existing native loopback smoke through real Win32 controls. If the binary is locked against reading or required DLLs/licensing files are missing, it fails rather than changing the build cache or terminating unrelated processes.

The manifest marks the source revision and build features as unknown in reuse mode, retains the checkout revision separately, and records the selected binary's SHA-256. Passing this smoke verifies the selected binary's observed behavior only; it does not prove it matches the current source tree. Run the normal build path for source-to-binary verification. Physical input, cross-monitor DPI, actual renderer confinement and release readiness remain separate gates.
