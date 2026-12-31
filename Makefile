# Short names for the commands of docs/building.md and docs/testing.md. Nothing depends on this file: each name only stands for a command that you can run yourself.
# More options go into A: make test A="suite adb"
.PHONY: help setup java build run test unit lang compiles
help: ## this list
	@sed -n 's/^\([a-z]*\):.*## /\1\t/p' $(firstword $(MAKEFILE_LIST)) | expand -t 10
setup: ## fetch Google's build tools and the system image; asks for the license of the Android SDK
	tools/dev/setup.sh $(A)
java: ## build the system services and the home screen, after a change in java/ or apps/home/
	tools/dev/java.sh $(A)
build: ## build the program, after a change in core/ or host/
	cargo build --profile quick -p tinydroid
run: build ## build and start it, with the screen at http://localhost:8080
	target/quick/tinydroid --serve 8080 --net $(A)
test: build ## the tests, or only some of them: make test A="suite adb"
	tests/all.sh $(A)
unit: ## the tests in core/ and host/, which need no system image
	cargo test --profile quick -p tinydroid-core -p tinydroid $(A)
lang: ## do the texts and their translations belong together?
	python3 tests/lang.py $(A)
compiles: ## what has to compile, too: the browser, Windows and the package
	cargo build -p tinydroid-web --target wasm32-unknown-unknown --release
	cargo zigbuild --profile quick -p tinydroid --target x86_64-pc-windows-gnu
	cargo build --release -p tinydroid --no-default-features
