#!/bin/sh
# Builds Duskayde Sound and puts it where Duskayde takes it from
cd "$(dirname "$0")" && cargo build --release --offline --target-dir ../target/sound && cp ../target/sound/release/duskayde_sound.dll ../src/sound.dll
