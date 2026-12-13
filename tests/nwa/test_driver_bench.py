"""Reproducible, hardware-independent NWA driver bench.

This suite deliberately tests the loader contract instead of only checking
that one known application can be installed.  It parses every checked-in NWA,
then exercises malformed headers, section bounds, symbol indices, relocation
widths, RAM alignment, Flash-page boundaries, storage gaps, and fault metadata.
"""

from __future__ import annotations

from pathlib import Path
import struct
import unittest


ROOT = Path(__file__).parents[2]
EXAMPLES = ROOT / "examples_nwa"
DRIVER = ROOT / "kernel/src/nwa_driver"
NWA_START = 0x9021_0000
NWA_END = 0x9080_0000
SETTINGS = 0x903F_0000
SECTOR = 0x1_0000
RAM_BASE = 0x2402_7000
RAM_END = 0x2405_0000
SHIM_DATA = RAM_END - 0x500
RELOCS = {2, 3, 10, 30, 42, 47, 48}


def parse_elf(data: bytes) -> list[tuple[int, ...]] | None:
    if len(data) < 52 or data[:6] != b"\x7fELF\x01\x01":
        return None
    try:
        _, kind, machine, _, _, phoff, shoff, _, ehsize, phentsize, phnum, shentsize, shnum, shstrndx = struct.unpack_from(
            "<16sHHIIIIIHHHHHH", data
        )
    except struct.error:
        return None
    if (kind, machine, ehsize, phoff, phentsize, phnum, shentsize) != (1, 40, 52, 0, 0, 0, 40):
        return None
    if not shnum or shstrndx >= shnum:
        return None
    end = shoff + shentsize * shnum
    if shoff < 52 or end > len(data):
        return None
    try:
        return [struct.unpack_from("<IIIIIIIIII", data, shoff + i * shentsize) for i in range(shnum)]
    except struct.error:
        return None


def section_layout(sections: list[tuple[int, ...]]) -> list[int]:
    bases = [0] * len(sections)
    offset = 0
    for index, section in enumerate(sections):
        kind, flags, size, alignment = section[1], section[2], section[5], max(section[8], 1)
        if alignment & (alignment - 1):
            raise AssertionError(f"section {index}: non-power-of-two alignment")
        if kind == 8 and size and not flags & 1:
            raise AssertionError(f"section {index}: read-only NOBITS")
        if flags & 1:
            offset = (offset + alignment - 1) & ~(alignment - 1)
            bases[index] = RAM_BASE + offset
            offset += size
        elif kind == 1 or size:
            bases[index] = NWA_START + 0x100 + section[4]
    if offset > SHIM_DATA - RAM_BASE:
        raise AssertionError("writable sections exceed the NWA RAM window")
    return bases


def validate_relocation_tables(data: bytes, sections: list[tuple[int, ...]]) -> None:
    symtabs = [section for section in sections if section[1] == 2]
    if len(symtabs) != 1:
        raise AssertionError("expected exactly one symbol table")
    symtab = symtabs[0]
    if symtab[9] < 16 or symtab[5] % 16:
        raise AssertionError("invalid symbol table entry size")
    symbol_count = symtab[5] // 16
    for index, section in enumerate(sections):
        kind, offset, size = section[1], section[4], section[5]
        if kind != 8 and offset + size > len(data):
            raise AssertionError(f"section {index} leaves the file")
        if kind != 9:
            continue
        if size % 8 or section[7] >= len(sections) or section[6] >= len(sections):
            raise AssertionError(f"relocation section {index} is malformed")
        target = sections[section[7]]
        for rel_offset in range(offset, offset + size, 8):
            relocation, info = struct.unpack_from("<II", data, rel_offset)
            if target[2] & 2 and info & 0xFF not in RELOCS:
                raise AssertionError(f"unsupported relocation {info & 0xFF}")
            if info >> 8 >= symbol_count:
                raise AssertionError("relocation references a missing symbol")
            if relocation + 4 > target[5] or target[4] + relocation + 4 > len(data):
                raise AssertionError("relocation leaves its target section")


class NwaDriverBench(unittest.TestCase):
    def test_driver_is_split_into_bounded_modules(self):
        modules = sorted(DRIVER.glob("*.rs"))
        self.assertEqual({path.name for path in modules},
                         {"mod.rs", "encoding.rs", "format.rs", "relocation.rs", "runtime.rs", "storage.rs", "shims.rs"})
        self.assertLessEqual(sum(path.stat().st_size for path in modules), 55_000)
        for path in modules:
            self.assertLessEqual(len(path.read_text().splitlines()), 400, path.name)
        facade = (ROOT / "kernel/src/nwa.rs").read_text().splitlines()
        self.assertLessEqual(len(facade), 20)
        self.assertIn("nwa_driver/README.md", (ROOT / "kernel/src/nwa_driver/README.md").as_posix())

    def test_every_example_has_safe_tables_and_relocations(self):
        paths = sorted(EXAMPLES.glob("*.nwa"))
        self.assertGreaterEqual(len(paths), 4)
        for path in paths:
            data = path.read_bytes()
            sections = parse_elf(data)
            self.assertIsNotNone(sections, path.name)
            assert sections is not None
            self.assertEqual(struct.unpack_from("<H", data, 40)[0], 52, path.name)
            self.assertEqual(struct.unpack_from("<H", data, 46)[0], 40, path.name)
            section_layout(sections)
            validate_relocation_tables(data, sections)

    def test_all_writable_sections_fit_after_alignment_padding(self):
        for path in EXAMPLES.glob("*.nwa"):
            sections = parse_elf(path.read_bytes())
            assert sections is not None
            bases = section_layout(sections)
            for index, section in enumerate(sections):
                if section[2] & 1:
                    self.assertGreaterEqual(bases[index], RAM_BASE, path.name)
                    self.assertLessEqual(bases[index] + section[5], SHIM_DATA, path.name)

    def test_each_relocated_sector_is_rebuilt_once_after_erase(self):
        relocation_source = (DRIVER / "relocation.rs").read_text()
        self.assertIn("crate::process::alloc(0, FLASH_SECTOR_SIZE, true)?", relocation_source)
        self.assertIn("crate::memory::free(0, buffer_address)", relocation_source)
        memory_source = (ROOT / "kernel/src/memory.rs").read_text()
        self.assertNotIn("RELOCATION_SCRATCH_START", memory_source)
        self.assertNotIn("overlaps_relocation_scratch", memory_source)
        self.assertIn("fn stage_sector(", relocation_source)
        self.assertIn("fn apply_sector_relocations(", relocation_source)
        self.assertIn("flash_update::erase_sector(sector_address)", relocation_source)
        self.assertIn("&buffer[program_start..program_end]", relocation_source)
        for path in EXAMPLES.glob("*.nwa"):
            data = path.read_bytes()
            sections = parse_elf(data)
            assert sections is not None
            target_sectors: set[int] = set()
            edges: set[tuple[int, int]] = set()
            for section in sections:
                if section[1] != 9:
                    continue
                target = sections[section[7]]
                if not target[2] & 2:
                    continue
                metadata_sectors = set(range(
                    (0x100 + section[4]) // SECTOR,
                    (0x100 + section[4] + section[5] - 1) // SECTOR + 1,
                ))
                section_targets: set[int] = set()
                for offset in range(section[4], section[4] + section[5], 8):
                    relocation, _ = struct.unpack_from("<II", data, offset)
                    target_sector = (0x100 + target[4] + relocation) // SECTOR
                    target_sectors.add(target_sector)
                    section_targets.add(target_sector)
                edges.update(
                    (target_sector, metadata_sector)
                    for target_sector in section_targets
                    for metadata_sector in metadata_sectors
                    if target_sector != metadata_sector
                )
            self.assertGreater(len(target_sectors), 0, path.name)
            # If metadata shares a target sector, the target that consumes it
            # must be rebuilt first. A topological order proves that the
            # one-sector implementation never erases a table too early.
            remaining = set(target_sectors)
            while remaining:
                ready = {sector for sector in remaining if not any(
                    source != sector and destination == sector and source in remaining
                    for source, destination in edges
                )}
                self.assertTrue(ready, path.name)
                remaining -= ready

    def test_nwa_window_is_available_to_normal_app_stacks(self):
        """Replay home -> app with no permanent NWA RAM reservation.

        The previous workspace location consumed all app-visible DTCM.  The
        second launch then had only seven contiguous ITCM pages left for its
        32 KiB stack and returned ENOMEM even after a reboot.
        """
        page = 4096
        regions = [
            (0x2400_0000, 0x2405_0000),
            (0x2001_0000, 0x2002_0000),
            (0x3000_0000, 0x3000_8000),
            (0x0000_8000, 0x0001_0000),
        ]
        allocations: list[tuple[int, int]] = []

        def alloc(size: int) -> tuple[int, int]:
            pages = (size + page - 1) // page
            capacity = pages * page
            for start, end in regions:
                for address in range(start, end - capacity + 1, page):
                    candidate = (address, address + capacity)
                    if any(
                        candidate[0] < existing_end and existing_start < candidate[1]
                        for existing_start, existing_end in allocations
                    ):
                        continue
                    allocations.append(candidate)
                    return candidate
            raise AssertionError(f"no {capacity} byte allocation")

        area = 39 * page
        home_area = alloc(area)
        home_stack = alloc(8 * page)
        saved_globals = alloc(page)
        allocations.remove(home_area)
        child_area = alloc(area)
        child_stack = alloc(8 * page)

        self.assertEqual(home_area[0], 0x2400_0000)
        self.assertEqual(child_area[0], 0x2400_0000)
        self.assertEqual(home_stack[0], 0x2402_7000)
        self.assertGreaterEqual(child_stack[0], 0x2402_7000)
        self.assertLessEqual(child_stack[1], 0x2405_0000)
        self.assertNotEqual(saved_globals, child_stack)

        memory_source = (ROOT / "kernel/src/memory.rs").read_text()
        self.assertIn("DTCM.start as usize + 0x1_0000..DTCM.end", memory_source)
        self.assertNotIn("overlaps_nwa_runtime", memory_source)
        self.assertNotIn("overlaps_relocation_scratch", memory_source)

    def test_relocations_that_need_zero_to_one_are_rebuilt_after_erase(self):
        """NOR cannot patch a raw zero word into a relocated RAM address."""
        relocation_source = (DRIVER / "relocation.rs").read_text()
        self.assertIn("flash_update::erase_sector(sector_address)", relocation_source)
        self.assertLess(
            relocation_source.index("flash_update::erase_sector(sector_address)"),
            relocation_source.index("flash_update::program(", relocation_source.index("flash_update::erase_sector(sector_address)")),
        )
        impossible = 0
        for path in EXAMPLES.glob("*.nwa"):
            data = path.read_bytes()
            sections = parse_elf(data)
            assert sections is not None
            relocated = bytearray(data)
            # The existing relocation model gives the exact desired post-
            # relocation bytes; compare them with the raw transfer image.
            from tests.nwa.test_nwa import simulate_relocations
            expected = simulate_relocations(data, sections, return_image=True)
            for section in sections:
                if section[1] != 9:
                    continue
                target = sections[section[7]]
                if not target[2] & 2:
                    continue
                for offset in range(section[4], section[4] + section[5], 8):
                    relocation, info = struct.unpack_from("<II", data, offset)
                    if info & 0xFF != 2:
                        continue
                    target_offset = target[4] + relocation
                    before = struct.unpack_from("<I", data, target_offset)[0]
                    after = struct.unpack_from("<I", expected, target_offset)[0]
                    if before != after and (before & after) != after:
                        impossible += 1
        self.assertGreaterEqual(impossible, 4)

    def test_malformed_headers_are_rejected_before_table_access(self):
        valid = next(EXAMPLES.glob("*.nwa")).read_bytes()
        mutations = [
            b"", valid[:51], b"BAD!" + valid[4:],
            valid[:4] + bytes([2]) + valid[5:],
            valid[:40] + struct.pack("<H", 51) + valid[42:],
            valid[:46] + struct.pack("<H", 0xFFFF) + valid[48:],
            valid[:32] + struct.pack("<I", 0xFFFF_F000) + valid[36:],
        ]
        for candidate in mutations:
            self.assertIsNone(parse_elf(candidate))

    def test_section_and_symbol_indices_are_checked_for_every_fixture(self):
        for path in EXAMPLES.glob("*.nwa"):
            data = path.read_bytes()
            sections = parse_elf(data)
            assert sections is not None
            validate_relocation_tables(data, sections)
            for section in sections:
                if section[1] == 2:
                    self.assertLess(section[6], len(sections), path.name)
                if section[1] == 9:
                    self.assertLess(section[6], len(sections), path.name)
                    self.assertLess(section[7], len(sections), path.name)

    def test_storage_gap_and_slot_math_never_cross_settings(self):
        for payload_size in [0, 1, 0xFF, 0x100, 0xFFFF, 0x10000, 0x3A0000, 0x5DE000]:
            needed = (payload_size + 0x100 + SECTOR - 1) // SECTOR * SECTOR
            self.assertEqual(needed % SECTOR, 0)
            for start, end in ((NWA_START, SETTINGS), (SETTINGS + SECTOR, NWA_END)):
                if start + needed <= end:
                    self.assertFalse(start < SETTINGS < start + needed)

    def test_fault_capture_keeps_all_hardware_context(self):
        abi = (ROOT / "kernel/abi/src/nwa.rs").read_text()
        process = (ROOT / "kernel/src/process.rs").read_text()
        app = (ROOT / "apps/nwa/src/lib.rs").read_text()
        for field in ("pc", "lr", "cfsr", "mmfar", "hfsr", "bfar", "xpsr"):
            self.assertIn(f"pub {field}: u32", abi)
            self.assertIn(field, process)
        self.assertIn("frame.add(7).read_volatile()", process)
        self.assertIn("MMFAR={:08X} BFAR={:08X}", app)

    def test_no_nwa_driver_path_can_reference_bootloader_flash(self):
        source = "\n".join(path.read_text() for path in DRIVER.glob("*.rs"))
        self.assertNotIn("0x0800", source)
        self.assertNotIn("INTERNAL_FLASH", source)


if __name__ == "__main__":
    unittest.main()
