SHELL := /bin/bash

.PHONY: native app desktop install clean check

## Compile the Rust core into app/src/main/jniLibs (arm64-v8a + armeabi-v7a + x86_64)
native:
	cd rust && cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ../app/src/main/jniLibs build --release

## Full debug APK (native + Gradle)
app: native
	./gradlew :app:assembleDebug

## Desktop dev server (no device needed): cargo run -- --http 8080 --ftp 2121
desktop:
	cd rust && cargo run

## Install the debug APK on the connected device
install: app
	./gradlew :app:installDebug

## Cheap local sanity checks (XML well-formedness, JS syntax)
check:
	python3 scripts/sanity_check.py

clean:
	./gradlew clean || true
	cd rust && cargo clean || true
