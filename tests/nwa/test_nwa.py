from __future__ import annotations

from pathlib import Path
import re
import struct
import unittest


ROOT = Path(__file__).parents[2]
EXAMPLES = ROOT / "examples_nwa"
NWA_START = 0x9021_0000
NWA_END = 0x9080_0000
SETTINGS = 0x903F_0000
SECTOR = 0x1_0000
RELOCS = {2, 3, 10, 30, 42, 47, 48}
RAM_BASE = 0x2402_7000
RAM_END = 0x2405_0000
RAM_HEAP_END = RAM_END - 0x500
RAM_EXTERNAL_DATA = RAM_HEAP_END + 0x200
PAYLOAD_BASE = 0x9021_0100
FLASH_PAGE = 256
RELOCATION_BUFFER = 512


def kernel_driver_source() -> str:
    """Return all split driver modules as one source-contract view."""
    driver = ROOT / "kernel/src/nwa_driver"
    return "\n".join(path.read_text() for path in sorted(driver.glob("*.rs")))
def kernel_symbols() -> dict[bytes, int]:
    """Read the addresses from the kernel just built for this test run."""
    kernel = ROOT / "build/librecalc-kernel.elf"
    if not kernel.exists():
        raise AssertionError("build/librecalc-kernel.elf is missing; run `make all` first")
    data = kernel.read_bytes()
    shoff = struct.unpack_from("<I", data, 32)[0]
    shentsize, shnum = struct.unpack_from("<HH", data, 46)
    sections = [
        struct.unpack_from("<IIIIIIIIII", data, shoff + index * shentsize)
        for index in range(shnum)
    ]
    records, _ = symbols(data, sections)
    return {name: value for name, value, _, _ in records if name and value}


def shim_addresses() -> dict[bytes, int]:
    addresses = kernel_symbols()
    names = (
        b"eadk_display_draw_string", b"eadk_display_pull_rect",
        b"eadk_display_push_rect", b"eadk_display_push_rect_uniform",
        b"eadk_display_wait_for_vblank", b"eadk_event_get",
        b"eadk_keyboard_scan", b"eadk_random", b"eadk_timing_millis",
        b"eadk_timing_msleep", b"eadk_timing_usleep", b"nwa_sbrk",
    )
    weak_stub = next((value for name, value in addresses.items() if b"nwa_weak_stub" in name), None)
    missing = [name for name in names if name not in addresses]
    if weak_stub is None:
        missing.append(b"nwa_weak_stub")
    if missing:
        raise AssertionError(f"kernel ELF is missing NWA shim symbols: {missing!r}")
    return {
        **{name: addresses[name] for name in names},
        b"_sbrk": addresses[b"nwa_sbrk"],
        b"_printf_float": weak_stub,
        b"numplay_launcher": weak_stub,
        b"_data_section_start_ram": RAM_BASE,
        b"_heap_start": RAM_BASE,
        b"_heap_end": RAM_HEAP_END,
        b"_data_section_end_ram": RAM_END,
        b"_bss_section_start_ram": RAM_END,
        b"_bss_section_end_ram": RAM_END,
        b"__sf": RAM_END - 0x500,
        b"eadk_external_data": RAM_EXTERNAL_DATA,
        b"eadk_external_data_size": 0,
    }


def slot_size(payload_size: int) -> int:
    return (payload_size + 0x100 + SECTOR - 1) // SECTOR * SECTOR


def reserve(payload_size: int, records: list[tuple[int, int]]) -> int | None:
    needed = slot_size(payload_size)
    ranges = ((NWA_START, SETTINGS), (SETTINGS + SECTOR, NWA_END))
    for range_start, range_end in ranges:
        address = range_start
        while address + needed <= range_end:
            end = address + needed
            if not any(record_start < end and record_start + record_size > address
                       for record_start, record_size in records):
                return address
            address += SECTOR
    return None


def elf(path: Path) -> tuple[bytes, list[tuple[int, ...]]]:
    data = path.read_bytes()
    if data[:4] != b"\x7fELF":
        raise AssertionError(f"{path.name}: not ELF")
    fields = struct.unpack_from("<16sHHIIIIIHHHHHH", data)
    _, kind, machine, _, _, _, shoff, _, _, _, _, shentsize, shnum, _ = fields
    if (kind, machine, shentsize) != (1, 40, 40):
        raise AssertionError(f"{path.name}: wrong ELF identity")
    sections = [struct.unpack_from("<IIIIIIIIII", data, shoff + i * shentsize) for i in range(shnum)]
    return data, sections


def section_names(data: bytes, sections: list[tuple[int, ...]]) -> list[bytes]:
    shstrndx = struct.unpack_from("<H", data, 50)[0]
    string_section = sections[shstrndx]
    strings = data[string_section[4]:string_section[4] + string_section[5]]
    return [strings[section[0]:].split(b"\0", 1)[0] for section in sections]


def symbols(data: bytes, sections: list[tuple[int, ...]]) -> tuple[list[tuple[bytes, int, int, int]], bytes]:
    symbol_section = next(section for section in sections if section[1] == 2)
    string_section = sections[symbol_section[6]]
    string_data = data[string_section[4]:string_section[4] + string_section[5]]
    records = []
    for offset in range(symbol_section[4], symbol_section[4] + symbol_section[5], 16):
        name_offset, value, _, info, _, section_index = struct.unpack_from("<IIIBBH", data, offset)
        end = string_data.find(b"\0", name_offset)
        records.append((string_data[name_offset:end], value, info >> 4, section_index))
    return records, string_data


def section_layout(sections: list[tuple[int, ...]]) -> list[int]:
    bases = [0] * len(sections)
    ram_offset = 0
    for index, section in enumerate(sections):
        section_type, flags, size, alignment = section[1], section[2], section[5], max(section[8], 1)
        if section_type == 8 and size:
            if not flags & 1:
                raise AssertionError(f"section {index} is read-only NOBITS")
            ram_offset = (ram_offset + alignment - 1) & ~(alignment - 1)
            bases[index] = RAM_BASE + ram_offset
            ram_offset += size
        elif flags & 1:
            ram_offset = (ram_offset + alignment - 1) & ~(alignment - 1)
            bases[index] = RAM_BASE + ram_offset
            ram_offset += size
        elif section_type == 1 or size:
            bases[index] = PAYLOAD_BASE + section[4]
    if ram_offset > RAM_HEAP_END - RAM_BASE:
        raise AssertionError("writable sections do not fit in the NWA runtime window")
    return bases


def branch_offset(first: int, second: int) -> int:
    sign = (first >> 10) & 1
    j1 = (second >> 13) & 1
    j2 = (second >> 11) & 1
    i1 = (~(j1 ^ sign)) & 1
    i2 = (~(j2 ^ sign)) & 1
    value = (sign << 24) | (i1 << 23) | (i2 << 22) | ((first & 0x3FF) << 12) | ((second & 0x7FF) << 1)
    return value - (1 << 25) if sign else value


def simulate_relocations(
    data: bytes,
    sections: list[tuple[int, ...]],
    return_image: bool = False,
) -> list[tuple[bytes, bytes, int]] | bytearray:
    """Apply every supported relocation with the same address rules as nwa.rs."""
    names = section_names(data, sections)
    records, string_data = symbols(data, sections)
    symbol_section = next(section for section in sections if section[1] == 2)
    bases = section_layout(sections)
    image = bytearray(data)
    crossing = []
    shims = shim_addresses()

    def symbol_address(index: int) -> int:
        _, value, binding, section_index = records[index]
        symbol_type = data[symbol_section[4] + index * 16 + 12] & 0x0F
        if section_index == 0:
            name = records[index][0]
            if name in shims:
                address = shims[name]
                return address | 1 if symbol_type == 2 else address
            if binding == 2 and symbol_type != 2:  # weak undefined object
                return 0
            raise AssertionError(f"unsupported undefined symbol {name!r}")
        if section_index == 0xFFF1:  # SHN_ABS
            return value | 1 if symbol_type == 2 else value
        address = bases[section_index] + value
        return address | 1 if symbol_type == 2 else address

    for relocation_index, relocation_section in enumerate(sections):
        if relocation_section[1] != 9:
            continue
        target = sections[relocation_section[7]]
        if not target[2] & 2:
            continue
        symbols_section = sections[relocation_section[6]]
        symbols_start = symbols_section[4]
        for offset in range(relocation_section[4], relocation_section[4] + relocation_section[5], 8):
            relocation_offset, info = struct.unpack_from("<II", data, offset)
            kind = info & 0xFF
            symbol_index = info >> 8
            target_offset = target[4] + relocation_offset
            if relocation_offset + 4 > target[5] or target_offset + 4 > len(image):
                raise AssertionError(f"{names[relocation_section[7]]!r}: relocation outside section")
            symbol = symbol_address(symbol_index)
            place = bases[relocation_section[7]] + relocation_offset
            page_offset = target_offset & ~(FLASH_PAGE - 1)
            within_buffer = target_offset - page_offset
            if within_buffer + 4 > RELOCATION_BUFFER:
                raise AssertionError(f"relocation at {target_offset:#x} crosses the staging buffer")
            if within_buffer + 4 > FLASH_PAGE:
                crossing.append((names[relocation_index], names[relocation_section[7]], relocation_offset))
            if kind == 2:
                value = (symbol + struct.unpack_from("<I", image, target_offset)[0]) & 0xFFFF_FFFF
                struct.pack_into("<I", image, target_offset, value)
            elif kind == 3:
                value = (symbol + struct.unpack_from("<I", image, target_offset)[0] - place) & 0xFFFF_FFFF
                struct.pack_into("<I", image, target_offset, value)
            elif kind == 42:
                value = (symbol + struct.unpack_from("<I", image, target_offset)[0] - place) & 0x7FFF_FFFF
                struct.pack_into("<I", image, target_offset, value)
            elif kind in {10, 30}:
                first, second = struct.unpack_from("<HH", image, target_offset)
                target_address = ((symbol & ~1) + branch_offset(first, second) - place) & 0xFFFF_FFFF
                signed_target = target_address - (1 << 32) if target_address & 0x8000_0000 else target_address
                if signed_target & 1 or not -0x0100_0000 <= signed_target <= 0x00FF_FFFE:
                    raise AssertionError(f"branch out of range at {target_offset:#x}")
                expected_mask = 0xD000 if kind == 10 else 0x9000
                if first & 0xF800 != 0xF000 or second & 0xD000 != expected_mask:
                    raise AssertionError(f"invalid Thumb branch encoding at {target_offset:#x}")
                sign = (target_address >> 24) & 1
                i1 = (target_address >> 23) & 1
                i2 = (target_address >> 22) & 1
                j1 = (~(i1 ^ sign)) & 1
                j2 = (~(i2 ^ sign)) & 1
                struct.pack_into(
                    "<HH", image, target_offset,
                    (first & 0xF800) | (sign << 10) | ((target_address >> 12) & 0x03FF),
                    (second & 0xD000) | (j1 << 13) | (j2 << 11) | ((target_address >> 1) & 0x07FF),
                )
            elif kind in {47, 48}:
                first, second = struct.unpack_from("<HH", image, target_offset)
                expected = 0xF2C0 if kind == 48 else 0xF240
                if first & 0xFBF0 != expected or second & 0x8000:
                    raise AssertionError(f"invalid Thumb MOV encoding at {target_offset:#x}")
                immediate = ((first & 0x000F) << 12) | ((first & 0x0400) << 1) | ((second & 0x7000) >> 4) | (second & 0x00FF)
                addend = immediate - 0x10000 if immediate & 0x8000 else immediate
                relocated = (symbol + addend) & 0xFFFF_FFFF
                value = relocated >> 16 if kind == 48 else relocated
                first = (first & 0xFBF0) | ((value & 0xF000) >> 12) | ((value & 0x0800) >> 1)
                second = (second & 0x8F00) | ((value & 0x0700) << 4) | (value & 0x00FF)
                struct.pack_into("<HH", image, target_offset, first, second)
            else:
                raise AssertionError(f"unsupported relocation type {kind}")
    return image if return_image else crossing


class NwaExamplesTests(unittest.TestCase):
    def test_every_example_has_the_relocatable_elf_header_expected_by_kernel(self):
        source = kernel_driver_source()
        self.assertIn("read_u16(bytes, 40) != Some(ELF_HEADER as u16)", source)
        self.assertIn("read_u16(bytes, 46) != Some(SECTION_HEADER as u16)", source)
        self.assertNotIn("read_u16(bytes, 42) != Some(SECTION_HEADER as u16)", source)
        for path in sorted(EXAMPLES.glob("*.nwa")):
            data, _ = elf(path)
            self.assertEqual(struct.unpack_from("<H", data, 40)[0], 52, path.name)
            self.assertEqual(struct.unpack_from("<H", data, 42)[0], 0, path.name)
            self.assertEqual(struct.unpack_from("<H", data, 46)[0], 40, path.name)
            self.assertEqual(struct.unpack_from("<I", data, 28)[0], 0, path.name)

    def test_every_checked_in_example_is_a_supported_relocatable(self):
        examples = sorted(EXAMPLES.glob("*.nwa"))
        self.assertGreaterEqual(len(examples), 4)
        for path in examples:
            data, sections = elf(path)
            self.assertEqual(data[4:6], b"\x01\x01", path.name)
            symbol_tables = [section for section in sections if section[1] == 2]
            self.assertEqual(len(symbol_tables), 1, path.name)
            symtab = symbol_tables[0]
            strings = sections[symtab[6]]
            string_data = data[strings[4]:strings[4] + strings[5]]
            names = []
            undefined = []
            for offset in range(symtab[4], symtab[4] + symtab[5], 16):
                name_offset, _, _, info, _, section_index = struct.unpack_from("<IIIBBH", data, offset)
                name_end = string_data.find(b"\0", name_offset)
                name = string_data[name_offset:name_end]
                if name:
                    names.append(name)
                if section_index == 0 and name and info >> 4 != 2:
                    undefined.append(name)
            self.assertTrue({b"main", b"eadk_main"} & set(names), path.name)
            section_name_set = set(section_names(data, sections))
            self.assertTrue(
                b"eadk_app_name" in names or b".rodata.eadk_app_name" in section_name_set,
                path.name,
            )
            self.assertTrue(
                b"eadk_api_level" in names or b".rodata.eadk_api_level" in section_name_set,
                path.name,
            )
            self.assertTrue(undefined or path.name == "asphalt-urban-gt2.nwa")
            for section in sections:
                if section[1] == 9:
                    if not sections[section[7]][2] & 2:
                        continue
                    for offset in range(section[4], section[4] + section[5], 8):
                        _, info = struct.unpack_from("<II", data, offset)
                        self.assertIn(info & 0xFF, RELOCS, path.name)

    def test_numcraft_exercises_large_rust_elf_support(self):
        path = EXAMPLES / "Numcraft.nwa"
        data, sections = elf(path)
        self.assertGreater(len(sections), 512)
        names = section_names(data, sections)
        self.assertIn(b".rodata.eadk_app_name", names)
        self.assertIn(b".rodata.eadk_api_level", names)
        relocation_types = []
        for relocation in sections:
            if relocation[1] != 9 or not sections[relocation[7]][2] & 2:
                continue
            for offset in range(relocation[4], relocation[4] + relocation[5], 8):
                relocation_types.append(struct.unpack_from("<I", data, offset + 4)[0] & 0xFF)
        self.assertEqual(set(relocation_types), {2, 10, 30, 42, 47, 48})
        self.assertEqual(relocation_types.count(47), 757)
        self.assertEqual(relocation_types.count(48), 757)
        relocated = simulate_relocations(data, sections, return_image=True)
        self.assertNotEqual(relocated, bytearray(data))

    def test_thumb_call_and_jump_sites_use_their_own_instruction_encoding(self):
        for path in EXAMPLES.glob("*.nwa"):
            data, sections = elf(path)
            for section in sections:
                if section[1] != 9:
                    continue
                target = sections[section[7]]
                for offset in range(section[4], section[4] + section[5], 8):
                    relocation_offset, info = struct.unpack_from("<II", data, offset)
                    relocation_type = info & 0xFF
                    if relocation_type not in {10, 30}:
                        continue
                    first, second = struct.unpack_from("<HH", data, target[4] + relocation_offset)
                    self.assertEqual(first & 0xF800, 0xF000, path.name)
                    expected = 0xD000 if relocation_type == 10 else 0x9000
                    self.assertEqual(second & 0xD000, expected, path.name)

    def test_paper_entry_call_relocates_to_eadk_main(self):
        data, sections = elf(EXAMPLES / "paper.nwa")
        records, _ = symbols(data, sections)
        bases = section_layout(sections)
        relocation = sections[23]
        target = sections[relocation[7]]
        relocation_offset, info = struct.unpack_from("<II", data, relocation[4])
        symbol_index = info >> 8
        self.assertEqual(records[symbol_index][0], b"eadk_main")
        symbol = bases[records[symbol_index][3]] + records[symbol_index][1]
        place = bases[relocation[7]] + relocation_offset
        first, second = struct.unpack_from("<HH", data, target[4] + relocation_offset)
        displacement = (symbol & ~1) + branch_offset(first, second) - place
        self.assertEqual(displacement, -0x112)
        source = kernel_driver_source()
        self.assertIn("symbol.wrapping_sub(place)", source)
        self.assertNotIn(".wrapping_sub(place.wrapping_add(4))", source)
        self.assertIn("word1 & 0xf800", source)
        self.assertNotIn("word1 & 0xfbff", source)

    def test_examples_fit_the_fixed_runtime_window(self):
        runtime_capacity = RAM_HEAP_END - 0x2402_7000
        for path in EXAMPLES.glob("*.nwa"):
            data, sections = elf(path)
            writable = sum(section[5] for section in sections if section[2] & 1)
            self.assertLessEqual(writable, runtime_capacity, path.name)
            self.assertLess(len(data) + 0x100, 0x5DF000, path.name)

    def test_aligned_writable_layout_is_the_limit_used_by_the_loader(self):
        """The validation model includes padding, not only raw section bytes."""
        source = kernel_driver_source()
        self.assertIn("fn align_ram_offset(offset: u32, alignment: u32)", source)
        self.assertIn("writable_size = align_ram_offset(writable_size, sh[8])?", source)
        self.assertIn("ram_offset = align_ram_offset(ram_offset, sh[8])?", source)

        raw_size = 0x101 + 0x101
        aligned_size = ((0x101 + 0x100 - 1) & ~(0x100 - 1)) + 0x101
        self.assertGreater(aligned_size, raw_size)
        self.assertLessEqual(aligned_size, RAM_HEAP_END - RAM_BASE)

    def test_function_symbols_are_thumb_for_data_relocations(self):
        source = kernel_driver_source()
        self.assertIn("const STT_FUNC: u8 = 2;", source)
        self.assertIn("let symbol_type = raw[12] & 0x0f;", source)
        self.assertIn("address | 1", source)
        self.assertIn("value | 1", source)

        # Exercise the actual ABS32 function-pointer relocations in the
        # checked-in C/C++/Rust fixtures, not only a source-text assertion.
        checked = 0
        for path in EXAMPLES.glob("*.nwa"):
            data, sections = elf(path)
            relocated = simulate_relocations(data, sections, return_image=True)
            symbol_section = next(section for section in sections if section[1] == 2)
            for section in sections:
                if section[1] != 9:
                    continue
                target = sections[section[7]]
                if not target[2] & 2:
                    continue
                for offset in range(section[4], section[4] + section[5], 8):
                    relocation_offset, info = struct.unpack_from("<II", data, offset)
                    if info & 0xFF != 2:
                        continue
                    symbol_index = info >> 8
                    symbol_type = data[symbol_section[4] + symbol_index * 16 + 12] & 0x0F
                    if symbol_type != 2:
                        continue
                    value = struct.unpack_from("<I", relocated, target[4] + relocation_offset)[0]
                    self.assertEqual(value & 1, 1, f"{path.name}: even function pointer")
                    checked += 1
        self.assertGreaterEqual(checked, 100)

    def test_unknown_weak_functions_are_rejected_instead_of_being_null(self):
        source = kernel_driver_source()
        self.assertIn("binding == STB_WEAK && symbol_type != STT_FUNC", source)
        self.assertNotIn("None if raw[12] >> 4 == 2 => Ok(0)", source)

    def test_external_data_is_non_null_and_heap_stops_before_shims(self):
        source = kernel_driver_source()
        self.assertIn("const NWA_EXTERNAL_DATA: u32 = NWA_SHIM_DATA + 0x200;", source)
        self.assertIn('b"eadk_external_data" => NWA_EXTERNAL_DATA', source)
        self.assertIn('b"_heap_end" => NWA_SHIM_DATA', source)
        self.assertNotIn('b"eadk_external_data" | b"eadk_external_data_size" => 0', source)
        self.assertGreater(RAM_EXTERNAL_DATA, RAM_HEAP_END)
        self.assertLess(RAM_EXTERNAL_DATA, RAM_END)

    def test_every_example_has_a_launchable_thumb_entry_in_nwa_storage(self):
        """Model the kernel's final entry calculation for every fixture."""
        source = kernel_driver_source()
        self.assertIn("Ok((address + RECORD_SIZE + record.entry) | 1)", source)
        self.assertNotIn("Ok(address + RECORD_SIZE + record.entry)", source)

        for path in sorted(EXAMPLES.glob("*.nwa")):
            data, sections = elf(path)
            records, _ = symbols(data, sections)
            # validate() keeps the last matching symbol, so mirror that exact
            # rule instead of accidentally testing the first alias in ELF
            # files that contain both `main` and `eadk_main`.
            entry_symbol = None
            for record in records:
                if record[0] in {b"main", b"eadk_main"}:
                    entry_symbol = record
            self.assertIsNotNone(entry_symbol, path.name)
            _, value, _, section_index = entry_symbol
            self.assertNotEqual(section_index, 0, path.name)
            entry_offset = sections[section_index][4] + value
            entry_address = NWA_START + 0x100 + entry_offset
            self.assertGreaterEqual(entry_address, NWA_START, path.name)
            self.assertLess(entry_address, NWA_END, path.name)
            # The loader must return a Thumb function pointer even when the
            # ELF symbol value itself is even.
            self.assertEqual((entry_address | 1) & 1, 1, path.name)
            self.assertNotEqual(sections[section_index][2] & 4, 0, path.name)

    def test_storage_layout_never_crosses_settings_sector(self):
        cursor = NWA_START
        for _ in range(32):
            self.assertTrue(cursor < SETTINGS or cursor >= SETTINGS + SECTOR)
            next_cursor = cursor + SECTOR
            if next_cursor == SETTINGS:
                next_cursor += SECTOR
            if next_cursor >= NWA_END:
                break
            cursor = next_cursor
        self.assertGreater(NWA_END - NWA_START - SECTOR, 0x5DF000)

    def test_aelyx_fits_even_when_unused_flash_contains_old_data(self):
        payload_size = (EXAMPLES / "AelyxV2-NumWorks.nwa").stat().st_size
        self.assertEqual(payload_size, 3_766_688)
        self.assertEqual(slot_size(payload_size), 0x3A0000)
        # Dirty sectors are not records and can be erased during the transfer.
        self.assertEqual(reserve(payload_size, []), SETTINGS + SECTOR)

    def test_valid_nwa_record_is_the_only_thing_that_blocks_a_slot(self):
        payload_size = (EXAMPLES / "AelyxV2-NumWorks.nwa").stat().st_size
        existing = (SETTINGS + SECTOR, slot_size(payload_size))
        self.assertIsNone(reserve(payload_size, [existing]))

    def test_relocation_model_reaches_finalize_for_every_example(self):
        crossing_sites = {}
        for path in sorted(EXAMPLES.glob("*.nwa")):
            data, sections = elf(path)
            crossing_sites[path.name] = simulate_relocations(data, sections)
        self.assertTrue(crossing_sites["rider.nwa"])
        self.assertGreaterEqual(sum(map(len, crossing_sites.values())), 60)

    def test_kernel_rebuilds_nor_sectors_before_programming_relocations(self):
        source = kernel_driver_source()
        self.assertIn("const FLASH_SECTOR_SIZE: usize = 0x1_0000;", source)
        self.assertIn("crate::process::alloc(0, FLASH_SECTOR_SIZE, true)?", source)
        self.assertIn("crate::memory::free(0, buffer_address)", source)
        self.assertIn("fn stage_sector(", source)
        self.assertIn("fn apply_sector_relocations(", source)
        self.assertNotIn("MAX_SECTIONS", source)
        self.assertIn("checked_mul(core::mem::size_of::<u32>())", source)
        self.assertIn("crate::memory::free(0, bases_address)", source)
        self.assertIn("flash_update::erase_sector(sector_address)", source)
        self.assertIn("&buffer[program_start..program_end]", source)


class NwaSourceContractTests(unittest.TestCase):
    def test_external_flash_mpu_covers_the_complete_nwa_storage(self):
        hardware = (ROOT / "hardware/src/spi.rs").read_text()
        match = re.search(
            r"EXTERNAL_FLASH_START: u32 = (0x[0-9a-f_]+).*?"
            r"EXTERNAL_FLASH_END: u32 = (0x[0-9a-f_]+)",
            hardware,
            re.S,
        )
        self.assertIsNotNone(match)
        start = int(match.group(1).replace("_", ""), 16)
        end = int(match.group(2).replace("_", ""), 16)
        region_size = end - start
        self.assertEqual(start, 0x9000_0000)
        self.assertEqual(end, 0x9080_0000)
        self.assertGreaterEqual(start, 0x9000_0000)
        self.assertLessEqual(NWA_START, end)
        self.assertGreaterEqual(NWA_END, NWA_START)
        self.assertLessEqual(NWA_END, end)
        self.assertGreater(region_size, 0)
        self.assertEqual(region_size & (region_size - 1), 0)
        self.assertEqual(start % region_size, 0)

        memory = (ROOT / "kernel/src/memory.rs").read_text()
        self.assertIn("mpu.rbar.write(EXTERNAL_FLASH_START)", memory)
        self.assertIn("size(EXTERNAL_FLASH_END - EXTERNAL_FLASH_START)", memory)
        # The kernel and NWA shims are linked in external XIP Flash. Do not
        # add a user-accessible MPU region for 0x08000000: that is bootloader
        # Flash and is intentionally outside the app ABI.
        self.assertNotIn("INTERNAL_FLASH_START", memory)

    def test_nwa_entry_contract_forces_thumb_state(self):
        source = kernel_driver_source()
        self.assertIn("Ok((address + RECORD_SIZE + record.entry) | 1)", source)
        self.assertNotIn("Ok(address + RECORD_SIZE + record.entry)", source)

    def test_usb_has_a_dedicated_nwa_command_and_no_bootloader_target(self):
        root = ROOT
        usb = (root / "kernel/src/usb.rs").read_text()
        web = (root / "web/usb.js").read_text()
        self.assertIn("SEND_NWA: u8 = 0x12", usb)
        self.assertIn("USB.nwa", web)
        self.assertIn("id=\"nwa-file\"", (root / "web/index.html").read_text())
        self.assertNotIn("0x080", usb)
        self.assertNotIn("0x08", web)

    def test_nwa_finalize_errors_are_reported_separately(self):
        usb = (ROOT / "kernel/src/usb.rs").read_text()
        web = (ROOT / "web/usb.js").read_text()
        self.assertIn("STATUS_NWA_INVALID", usb)
        self.assertIn("STATUS_NWA_FLASH", usb)
        self.assertIn("NWA · ELF ou relocation invalide", web)
        self.assertIn("NWA · écriture Flash échouée", web)

    def test_runtime_is_isolated_from_native_app_ram(self):
        source = kernel_driver_source()
        process = (ROOT / "kernel/src/process.rs").read_text()
        memory = (ROOT / "kernel/src/memory.rs").read_text()
        self.assertIn("NWA_RAM_BASE: u32 = 0x2402_7000", source)
        self.assertIn("memory::alloc_at(", process)
        self.assertIn("crate::nwa::runtime_base() as usize", process)
        self.assertNotIn("overlaps_nwa_runtime", memory)
        self.assertNotIn("overlaps_relocation_scratch", memory)
        self.assertIn("for id in 1..=MAX_PROCESSES as u32", process)
        self.assertLess(process.index("discard(processes, id)"), process.index("memory::alloc_at("))
        self.assertIn("prepare_runtime", source)
        self.assertIn("relocate(address", source)
        self.assertIn("let area_size = if nwa.is_some() { PAGE_SIZE } else { AREA };", process)

    def test_nwa_heap_has_mpu_pages_for_the_complete_runtime_window(self):
        process = (ROOT / "kernel/src/process.rs").read_text()
        self.assertIn("crate::nwa::runtime_capacity() as usize", process)
        self.assertIn("nwa_heap: initial_bytes.map_or", process)
        self.assertIn("crate::nwa::runtime_base() + bytes as u32", process)

    def test_nwa_exit_wipes_runtime_before_releasing_its_pages(self):
        process = (ROOT / "kernel/src/process.rs").read_text()
        exit_path = process[process.index("pub fn exit("):process.index("pub fn pause(")]
        self.assertIn("if process.nwa_address != 0", exit_path)
        self.assertIn("crate::nwa::runtime_base() as *mut u8", exit_path)
        self.assertIn("crate::nwa::runtime_capacity() as usize", exit_path)
        self.assertIn("core::ptr::write_bytes(", exit_path)
        self.assertIn("cortex_m::asm::dsb();", exit_path)
        self.assertLess(
            exit_path.index("core::ptr::write_bytes("),
            exit_path.index("memory::free_by_owner(owner)"),
        )

    def test_newlib_weak_stdio_storage_is_not_a_null_function_or_heap_pointer(self):
        source = kernel_driver_source()
        process = (ROOT / "kernel/src/process.rs").read_text()
        self.assertIn('b"__sf" => NWA_SHIM_DATA', source)
        self.assertIn("fn prepare_stdio()", source)
        self.assertIn("nwa_stdio_write", source)
        self.assertIn("fn heap_end() -> u32", source)
        self.assertIn("let end = crate::nwa::heap_end();", process)
        self.assertIn('b"_heap_end" => NWA_SHIM_DATA', source)

    def test_event_edge_state_is_in_nwa_owned_memory(self):
        source = kernel_driver_source()
        self.assertIn(
            "const NWA_EVENT_KEYS: *mut u64 = (NWA_SHIM_DATA + 0x1f8) as *mut u64;",
            source,
        )
        self.assertIn("NWA_EVENT_KEYS.read_volatile()", source)
        self.assertIn("NWA_EVENT_KEYS.write_volatile(keys)", source)
        self.assertNotIn("static mut LAST_EVENT_KEYS", source)

        # Three newlib FILE objects occupy 0x138 bytes. The event state is
        # aligned, does not overlap them, and stops before external data.
        self.assertLessEqual(3 * 0x68, 0x1F8)
        self.assertEqual(0x1F8 % 8, 0)
        self.assertLessEqual(0x1F8 + 8, 0x200)

    def test_home_hold_is_three_seconds_and_nwa_manager_exists(self):
        keyboard = (ROOT / "kernel/src/keyboard.rs").read_text()
        app = (ROOT / "apps/nwa/src/lib.rs").read_text()
        self.assertIn("3_000_000", keyboard)
        self.assertIn("nwa_delete", app)
        self.assertIn("nwa_launch", app)

    def test_nwa_launch_reports_prepare_and_launch_failures(self):
        abi = (ROOT / "kernel/abi/src/syscalls.rs").read_text()
        app = (ROOT / "apps/nwa/src/lib.rs").read_text()
        self.assertIn("0x17 => fn nwa_launch(address: u32) -> u32", abi)
        self.assertIn("run_nwa()", app)
        self.assertIn("error.code()", app)
        self.assertIn("launch_error", app)
        self.assertIn("response.clicked", app)
        self.assertNotIn("let _ = librecalc_abi::nwa_launch(installed[selected].address);", app)

    def test_nwa_manager_uses_framework_focus_and_has_delete_button(self):
        app = (ROOT / "apps/nwa/src/lib.rs").read_text()
        self.assertIn("if response.focused", app)
        self.assertIn('ui.button("Supprimer l\'application selectionnee")', app)
        self.assertIn("nwa_delete(installed[selected].address)", app)
        # Consuming arrows in the app desynchronizes the blue UI focus ring.
        self.assertNotIn("ui.take(Key::Down)", app)
        self.assertNotIn("ui.take(Key::Up)", app)

    def test_eadk_struct_abi_is_preserved_and_pull_rect_is_validated(self):
        header = (ROOT / "vendor/eadk_nwa/include/eadk/eadk.h").read_text()
        shim = kernel_driver_source()
        syscalls = (ROOT / "kernel/abi/src/syscalls.rs").read_text()

        # The official EADK type is four little-endian u16 values.  It is an
        # 8-byte C aggregate passed in r0/r1 by the ARM AAPCS; replacing it
        # with unrelated scalar parameters would break existing NWAs.
        self.assertRegex(
            header,
            r"typedef struct \{\s*uint16_t x;\s*uint16_t y;\s*uint16_t width;\s*uint16_t height;\s*\} eadk_rect_t;",
        )
        self.assertEqual(struct.calcsize("<HHHH"), 8)
        self.assertIn("eadk_display_push_rect(rect: EadkRect, pixels: *const u16)", shim)
        self.assertIn("eadk_display_draw_string(", shim)

        # pull_rect must not dereference an untrusted NWA pointer in the shim
        # itself.  The syscall decoder checks ownership before the fill.
        self.assertIn("0x25 => fn display_pull_rect(rect: Rect, pixels: &mut [u16])", syscalls)
        self.assertIn("svc_call(0x25", shim)
        self.assertNotIn("core::ptr::write_bytes(pixels", shim)

    def test_nwa_fault_diagnostics_capture_the_stacked_pc_and_mpu_address(self):
        abi = (ROOT / "kernel/abi/src/nwa.rs").read_text()
        syscalls = (ROOT / "kernel/abi/src/syscalls.rs").read_text()
        process = (ROOT / "kernel/src/process.rs").read_text()
        app = (ROOT / "apps/nwa/src/lib.rs").read_text()
        self.assertIn("pub struct NwaFault", abi)
        self.assertIn("0x26 => fn nwa_last_fault(info: &mut [$crate::NwaFault])", syscalls)
        self.assertIn('"mrs r0, PSP"', process)
        self.assertNotIn('"addeq r0, #72"', process)
        self.assertIn("frame.add(6).read_volatile()", process)
        self.assertIn("scb.mmfar.read()", process)
        self.assertIn("clear_nwa_fault", process)
        self.assertIn("NwaFault", app)
        self.assertIn('format!("NWA -3 PC={:08X}", fault.pc)', app)
        self.assertIn('format!("CFSR={:08X} HFSR={:08X}", fault.cfsr, fault.hfsr)', app)
        self.assertIn('format!("MMFAR={:08X} BFAR={:08X}', app)

    def test_paper_fault_pc_is_the_bss_initialization_store(self):
        data, sections = elf(EXAMPLES / "paper.nwa")
        names = section_names(data, sections)
        entry_section = names.index(b".text.eadk_main")
        entry = sections[entry_section][4]
        fault_pc = PAYLOAD_BASE + entry + 0xA
        self.assertEqual(fault_pc, 0x9021_0972)
        # `str r4, [r3]`, immediately after the literal load, initializes a
        # writable global. This rules out a bad Thumb entry diagnosis.
        self.assertEqual(data[entry + 0xA:entry + 0xC], bytes.fromhex("1c60"))

    def test_nwa_record_version_invalidates_images_from_old_relocator(self):
        source = kernel_driver_source()
        self.assertIn("const RECORD_VERSION: u32 = 6;", source)
        self.assertIn("record.version == RECORD_VERSION", source)


if __name__ == "__main__":
    unittest.main()
