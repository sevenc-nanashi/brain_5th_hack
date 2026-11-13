CARGO ?= cargo
OBJCOPY ?= llvm-objcopy-20
BUILD_DIR ?= target
REFLEX = $(CARGO) run --quiet -p reflex-cli -- --target-dir "$(BUILD_DIR)" --objcopy "$(OBJCOPY)"

.PHONY: tic80 tic80-fetch tic80-preview tetris tetris-preview hello-world doom inspector log calculator explorer browser pocketjs doom-fetch browser-fetch doom-preview calculator-preview browser-preview pocketjs-preview
hello-world doom inspector log calculator explorer browser pocketjs tetris tic80 llm:
	$(REFLEX) build $@

tic80-fetch:
	ruby scripts/fetch-tic80.rb "$(BUILD_DIR)/tic80-inputs"

tic80: tic80-fetch

tic80-preview: tic80-fetch
	TIC80_INPUTS=$(abspath $(BUILD_DIR)/tic80-inputs) $(CARGO) run -p brain-tic80 --example preview --features engine --release --target-dir $(BUILD_DIR) -- $(BUILD_DIR)/tic80-inputs/cart.tic $(BUILD_DIR)/tic80-preview

doom-fetch:
	ruby scripts/fetch-doom.rb "$(BUILD_DIR)/doom-inputs"

browser-fetch:
	ruby scripts/fetch-netsurf.rb "$(BUILD_DIR)/netsurf-inputs"

browser: browser-fetch

browser-preview: browser-fetch
	ruby scripts/build-netsurf.rb "$(BUILD_DIR)/netsurf-inputs" host
	ruby scripts/browser-preview.rb "$(BUILD_DIR)/netsurf-inputs" "$(BUILD_DIR)/browser-preview.ppm"

doom-preview:
	DOOM_INPUTS=$(abspath $(BUILD_DIR)/doom-inputs) $(CARGO) run -p brain-doom --example preview --features engine --release --target-dir $(BUILD_DIR) -- $(BUILD_DIR)/doom-preview.ppm

calculator-preview:
	$(CARGO) run -p brain-calculator --example preview --target-dir $(BUILD_DIR) -- $(BUILD_DIR)/calculator-preview

pocketjs-preview:
	$(CARGO) run -p brain-pocketjs --example preview --target-dir $(BUILD_DIR) -- $(BUILD_DIR)/pocketjs-preview

tetris-preview:
	$(CARGO) run -p brain-tetris --example preview --target-dir $(BUILD_DIR) -- $(BUILD_DIR)/tetris-preview

.PHONY: llm
