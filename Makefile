# SPDX-License-Identifier: GPL-3.0-only

BUILD ?= build
RENODE ?= renode
.DEFAULT_GOAL := all
SYSROOT := $(shell rustc --print sysroot)
OBJCOPY := LD_LIBRARY_PATH=$(SYSROOT)/lib $(SYSROOT)/lib/rustlib/$(shell rustc --print host-tuple)/bin/rust-objcopy
LLD := LD_LIBRARY_PATH=$(SYSROOT)/lib $(SYSROOT)/lib/rustlib/$(shell rustc --print host-tuple)/bin/rust-lld -flavor gnu
CXX ?= c++
FIRMWARE_PROFILE ?= firmware
FIRMWARE_TARGET := target/thumbv7em-none-eabihf/$(FIRMWARE_PROFILE)
CARGO_FIRMWARE := cargo build --profile $(FIRMWARE_PROFILE)
# Keep the kernel's flash/USB finalization paths on the proven -Os profile.  With -Oz,
# their RAM-resident code grows and real-device transfers can stall before the final ACK.
KERNEL_TARGET := target/thumbv7em-none-eabihf/release
CARGO_KERNEL := cargo build --release
UI_SHARED_SYMBOLS := \
	-u graphite_ui_stay -u graphite_ui_repaint_all -u graphite_ui_column -u graphite_ui_row \
	-u graphite_ui_grid -u graphite_ui_icon \
	-u graphite_ui_shape -u graphite_ui_shapes -u graphite_ui_spacer -u graphite_ui_spinner \
	-u graphite_ui_overlay -u graphite_ui_place -u graphite_ui_pressed -u graphite_ui_held \
	-u graphite_ui_leaving -u graphite_ui_insert -u graphite_ui_take -u graphite_ui_typed \
	-u graphite_ui_animate -u graphite_ui_repaint_after -u graphite_ui_set_focus \
	-u graphite_ui_transition -u graphite_ui_exit -u graphite_ui_launch -u graphite_ui_push \
	-u graphite_ui_node_gap -u graphite_ui_node_padding -u graphite_ui_node_align \
	-u graphite_ui_node_grow -u graphite_ui_node_width -u graphite_ui_node_height \
	-u graphite_ui_node_scroll -u graphite_ui_node_background -u graphite_ui_node_radius \
	-u graphite_ui_node_color -u graphite_ui_node_font -u graphite_ui_node_size \
	-u graphite_ui_node_focusable -u graphite_ui_node_focus_highlight \
	-u graphite_ui_run_loop \
	-u graphite_ui_wrap -u graphite_ui_fit -u graphite_ui_tabs -u graphite_ui_math_field \
	-u graphite_ui_status_bar -u graphite_ui_hints -u graphite_ui_button \
	-u graphite_ui_list_row -u graphite_ui_toggle -u graphite_ui_slider \
	-u graphite_ui_progress -u graphite_ui_divider -u graphite_ui_text_field \
	-u graphite_ui_dialog -u graphite_ui_menu

PLOT_SHARED_SYMBOLS := \
	-u graphite_plot_window_is_valid -u graphite_plot_window_x_at \
	-u graphite_plot_window_y_at -u graphite_plot_window_column \
	-u graphite_plot_window_row -u graphite_plot_window_zoom \
	-u graphite_plot_window_pan -u graphite_plot_window_navigate \
	-u graphite_plot_tick_step -u graphite_plot_tick_label \
	-u graphite_plot_new -u graphite_plot_blank -u graphite_plot_axes \
	-u graphite_plot_pixel -u graphite_plot_rect -u graphite_plot_text_at \
	-u graphite_plot_label -u graphite_plot_runs -u graphite_plot_add_run \
	-u graphite_plot_push_runs -u graphite_plot_curve \
	-u graphite_plot_curve_between -u graphite_plot_segment \
	-u graphite_plot_polyline -u graphite_plot_dot -u graphite_plot_cross \
	-u graphite_plot_bar -u graphite_plot_fill_under \
	-u graphite_plot_vertical -u graphite_plot_horizontal \
	-u graphite_plot_cursor -u graphite_plot_push -u graphite_plot_finish
NUMERIC_SHARED_SYMBOLS := -u librecalc_numeric_format -u librecalc_numeric_format_g \
	-u librecalc_numeric_format_fixed -u librecalc_numeric_format_exp \
	-u librecalc_numeric_parse_float

BOOTLOADER_BIN := $(BUILD)/librecalc-bootloader.bin
KERNEL_BIN := $(BUILD)/librecalc-kernel.bin
TRAMPOLINE_BIN := $(BUILD)/librecalc-bootloader-table.bin
APPS_BIN := $(BUILD)/apps.bin
LIBRARY_BIN := $(BUILD)/graphite-ui.bin
MATH_LIBRARY_BIN := $(BUILD)/librecalc-math.bin
EXAMPLE_HELLO_BIN := $(BUILD)/examples/hello-world.bin
STATE ?= emulator/state
APPS := home $(filter-out home,$(notdir $(wildcard apps/*)))
BOOT ?= home
DEV_FLAG := $(if $(filter dev,$(MAKECMDGOALS)),--features dev,)

.PHONY: all dev help clean bootloader kernel example-hello flash-virtual panel run-panel emulator run visual-test visual-update
EMULATOR_DIR ?= ../N0120-Emulator
EMULATOR ?= $(EMULATOR_DIR)/target/dist/numworks-linux-$(shell uname -m)

all: bootloader kernel
	python3 tools/pack_dfu.py $(BOOTLOADER_BIN) $(TRAMPOLINE_BIN) $(KERNEL_BIN) $(LIBRARY_BIN) $(MATH_LIBRARY_BIN) $(APPS_BIN) $(BUILD)/librecalc.dfu

# Same compact build as `all`, with development-only settings enabled.  Keeping this as a
# dependency also makes both `make dev` and `make all dev` behave consistently.
dev: all

help:
	@echo 'make                         build the bootloader, kernel, and combined DFU'
	@echo 'make dev                     compact build with development-only settings enabled'
	@echo 'make bootloader              build the bootloader DFU and raw artifacts'
	@echo 'make kernel                  build the apps and kernel; BOOT=<app> picks the app it boots,'
	@echo 'make clean                   remove generated files'
	@echo 'make emulator                build the N0120 emulator in EMULATOR_DIR (default ../N0120-Emulator)'
	@echo 'make run                     build everything and open it in the emulator GUI'
	@echo 'make visual-test             replay tests/visual/scenarios.txt and compare LCD frames with goldens'
	@echo 'make visual-update           re-record the golden frames (review build/visual first)'

$(BUILD):
	mkdir -p $@

bootloader: | $(BUILD)
	cargo build --release --package librecalc-bootloader
	cp target/thumbv7em-none-eabihf/release/librecalc-bootloader $(BUILD)/librecalc-bootloader.elf
	$(OBJCOPY) -O binary --remove-section=.trampoline $(BUILD)/librecalc-bootloader.elf $(BOOTLOADER_BIN)
	$(OBJCOPY) -O binary --only-section=.trampoline $(BUILD)/librecalc-bootloader.elf $(TRAMPOLINE_BIN)
	python3 tools/pack_dfu.py $(BOOTLOADER_BIN) $(TRAMPOLINE_BIN) $(BUILD)/librecalc-bootloader.dfu

kernel: | $(BUILD)
	$(CARGO_FIRMWARE) --package librecalc-math-library
	$(LLD) -T tools/math-library.ld $(NUMERIC_SHARED_SYMBOLS) --gc-sections --icf=all $(FIRMWARE_TARGET)/liblibrecalc_math_library.a -o $(BUILD)/librecalc-math.elf
	$(OBJCOPY) -O binary $(BUILD)/librecalc-math.elf $(MATH_LIBRARY_BIN)
	$(CARGO_FIRMWARE) --package graphite-ui-library
	$(LLD) -T tools/library.ld $(UI_SHARED_SYMBOLS) $(PLOT_SHARED_SYMBOLS) --just-symbols=$(BUILD)/librecalc-math.elf --gc-sections --icf=all $(FIRMWARE_TARGET)/libgraphite_ui_library.a -o $(BUILD)/graphite-ui.elf
	$(OBJCOPY) -O binary $(BUILD)/graphite-ui.elf $(LIBRARY_BIN)
	$(CARGO_FIRMWARE) $(addprefix --package librecalc-,$(APPS)) $(if $(CRASH),--features librecalc-hello/crash) $(if $(filter dev,$(MAKECMDGOALS)),--features librecalc-settings/dev)
	: > $(APPS_BIN)
	for app in $(APPS); do \
		truncate -s %4096 $(APPS_BIN) && \
		address=$$((0x90100000 + $$(stat -c %s $(APPS_BIN)))) && \
		$(LLD) -r -u _start -u __app_name -u __app_icon -u __app_flags -u __app_heap $(FIRMWARE_TARGET)/liblibrecalc_$$app.a -o $(BUILD)/$$app.lca && \
		$(LLD) -T tools/app.ld --defsym=__app_flash=$$address --just-symbols=$(BUILD)/graphite-ui.elf --just-symbols=$(BUILD)/librecalc-math.elf --gc-sections --icf=all $(BUILD)/$$app.lca -o $(BUILD)/$$app.elf && \
		$(OBJCOPY) -O binary $(BUILD)/$$app.elf $(BUILD)/$$app.bin && \
		cat $(BUILD)/$$app.bin >> $(APPS_BIN) || exit 1; \
	done
	$(OBJCOPY) --strip-all --keep-symbol=__app_header $(BUILD)/$(BOOT).elf $(BUILD)/boot.sym
	$(CARGO_KERNEL) --package librecalc-kernel $(DEV_FLAG)
	cp $(KERNEL_TARGET)/librecalc-kernel $(BUILD)/librecalc-kernel.elf
	$(OBJCOPY) -O binary $(BUILD)/librecalc-kernel.elf $(KERNEL_BIN)

example-hello: | $(BUILD)
	$(CARGO_FIRMWARE) --package unboundos-example-hello
	mkdir -p $(dir $(EXAMPLE_HELLO_BIN))
	$(LLD) -r -u _start -u __app_name -u __app_icon -u __app_flags -u __app_heap $(FIRMWARE_TARGET)/libunboundos_example_hello.a -o $(BUILD)/hello-world.lca
	$(LLD) -T tools/app.ld --defsym=__app_flash=0x90790000 --gc-sections --icf=all $(BUILD)/hello-world.lca -o $(BUILD)/hello-world.elf
	$(OBJCOPY) -O binary $(BUILD)/hello-world.elf $(EXAMPLE_HELLO_BIN)
	truncate -s 65536 $(EXAMPLE_HELLO_BIN)

emulator:
	$(EMULATOR_DIR)/linux/build.sh

run: all
	$(EMULATOR) $(BUILD)/librecalc.dfu

visual-test: all
	EMULATOR=$(EMULATOR) python3 tools/visual_test.py

visual-update: all
	EMULATOR=$(EMULATOR) python3 tools/visual_test.py --update
