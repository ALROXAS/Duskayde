#!/bin/sh
# Builds the plug-in and puts it where Duskayde takes it from
cd "$(dirname "$0")" && cargo build --release --offline --target-dir ../target/mic && cp ../target/mic/release/duskayde_mic.dll ../src/mic.dll
