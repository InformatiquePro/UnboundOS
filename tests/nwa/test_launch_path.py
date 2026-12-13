"""End-to-end host replay of the NWA load and first-run path.

This is intentionally a model of the kernel boundary, not a second ELF
loader.  It follows the same observable phases as ``storage.rs``,
``process.rs`` and ``memory.rs``:

    record -> section layout -> relocation image -> process allocation ->
    MPU page visibility -> .data/.bss preparation -> Thumb entry.

The model is useful for the hardware fault reported at PC 0x90210972: that
instruction is the first ``.bss`` store in paper.nwa.  A fixture is only
considered launchable when the exact destination of that store is both in the
reserved NWA allocation and visible through the page map.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import importlib.util
import struct
import unittest


ROOT = Path(__file__).parents[2]
EXAMPLES = ROOT / "examples_nwa"
PAGE = 4096
AXI_BASE = 0x2400_0000
RAM_BASE = 0x2402_7000
RAM_END = 0x2405_0000
SHIM_DATA = RAM_END - 0x500
NWA_START = 0x9021_0000
EXTERNAL_START = 0x9000_0000
EXTERNAL_END = 0x9080_0000
PAYLOAD_OFFSET = 0x100
FLASH_PAGE = 256
SECTOR = 0x1_0000


def _legacy_helpers():
    path = ROOT / "tests/nwa/test_nwa.py"
    spec = importlib.util.spec_from_file_location("nwa_test_helpers", path)
    if spec is None or spec.loader is None:
        raise AssertionError("cannot load the existing NWA relocation model")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


HELPERS = _legacy_helpers()


def parse_elf(path: Path) -> tuple[bytes, list[tuple[int, ...]]]:
    data = path.read_bytes()
    if data[:6] != b"\x7fELF\x01\x01":
        raise AssertionError(f"{path.name}: invalid ELF identity")
    _, kind, machine, _, _, _, shoff, _, _, _, _, shentsize, shnum, shstrndx = struct.unpack_from(
        "<16sHHIIIIIHHHHHH", data
    )
    if (kind, machine, shentsize) != (1, 40, 40):
        raise AssertionError(f"{path.name}: unsupported ELF layout")
    if shoff < 52 or shnum == 0 or shstrndx >= shnum:
        raise AssertionError(f"{path.name}: invalid section table")
    end = shoff + shentsize * shnum
    if end > len(data):
        raise AssertionError(f"{path.name}: section table outside file")
    return data, [
        struct.unpack_from("<IIIIIIIIII", data, shoff + index * shentsize)
        for index in range(shnum)
    ]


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
            bases[index] = NWA_START + PAYLOAD_OFFSET + section[4]
    if offset > SHIM_DATA - RAM_BASE:
        raise AssertionError("writable sections exceed NWA runtime")
    return bases


def section_names(data: bytes, sections: list[tuple[int, ...]]) -> list[bytes]:
    string_section = sections[struct.unpack_from("<H", data, 50)[0]]
    strings = data[string_section[4]:string_section[4] + string_section[5]]
    return [strings[section[0]:].split(b"\0", 1)[0] for section in sections]


def entry_offset(data: bytes, sections: list[tuple[int, ...]]) -> int:
    records, _ = HELPERS.symbols(data, sections)
    selected = [record for record in records if record[0] in {b"main", b"eadk_main"}]
    if not selected:
        raise AssertionError("NWA has no main or eadk_main symbol")
    _, value, _, section_index = selected[-1]
    return sections[section_index][4] + value


@dataclass(frozen=True)
class Allocation:
    owner: int
    start: int
    end: int


class KernelMemoryModel:
    """The relevant behavior of memory::alloc_at and memory::map_pages."""

    def __init__(self) -> None:
        self.allocations: list[Allocation] = []
        self.visible: dict[int, set[int]] = {}

    def alloc_at(self, owner: int, address: int, size: int) -> None:
        if address % PAGE or size == 0 or size % PAGE:
            raise AssertionError("alloc_at must reserve complete pages")
        end = address + size
        if not (AXI_BASE <= address < end <= RAM_END):
            raise AssertionError(f"allocation outside AXI SRAM: {address:#x}..{end:#x}")
        if any(address < item.end and item.start < end for item in self.allocations):
            raise AssertionError("overlapping process allocations")
        self.allocations.append(Allocation(owner, address, end))

    def map_pages(self, owner: int) -> set[int]:
        pages = {
            address
            for item in self.allocations
            if item.owner == owner
            for address in range(item.start, item.end, PAGE)
        }
        self.visible[owner] = pages
        return pages

    def owns(self, owner: int, address: int, length: int) -> bool:
        if length == 0:
            return False
        end = address + length
        return all(
            page in self.visible.get(owner, set())
            for page in range(address & ~(PAGE - 1), end, PAGE)
        )


class LaunchReplay:
    """Replay one launch without executing arbitrary application code."""

    def __init__(self, path: Path) -> None:
        self.path = path
        self.data, self.sections = parse_elf(path)
        self.bases = section_layout(self.sections)
        self.payload_address = NWA_START + PAYLOAD_OFFSET
        self.image = bytes(HELPERS.simulate_relocations(self.data, self.sections, return_image=True))
        self.memory = KernelMemoryModel()
        self.owner = 3

    def reserve_process_and_runtime(self) -> None:
        # The child has a globals page and a stack before launch_nwa reserves
        # the stable NWA window. Their exact addresses are allocator details;
        # the invariant we need is that they do not overlap the NWA window.
        self.memory.alloc_at(self.owner, 0x2400_0000, PAGE)
        stack = 0x2401_0000
        self.memory.alloc_at(self.owner, stack, 8 * PAGE)
        runtime_size = RAM_END - RAM_BASE
        self.memory.alloc_at(self.owner, RAM_BASE, runtime_size)
        self.visible = self.memory.map_pages(self.owner)

    def prepare_runtime(self) -> list[tuple[int, int, str]]:
        writes: list[tuple[int, int, str]] = []
        for index, section in enumerate(self.sections):
            kind, flags, size = section[1], section[2], section[5]
            if not flags & 1 or size == 0:
                continue
            destination = self.bases[index]
            if not RAM_BASE <= destination < destination + size <= SHIM_DATA:
                raise AssertionError(f"{self.path.name}: section {index} leaves runtime")
            if not self.memory.owns(self.owner, destination, size):
                raise AssertionError(f"{self.path.name}: section {index} is MPU-invisible")
            source_kind = "bss-zero" if kind == 8 else "data-copy"
            writes.append((destination, size, source_kind))
        return writes

    def entry(self) -> int:
        entry = self.payload_address + entry_offset(self.data, self.sections)
        entry |= 1
        if not EXTERNAL_START <= (entry & ~1) < EXTERNAL_END:
            raise AssertionError(f"{self.path.name}: entry outside executable XIP")
        return entry

    def paper_first_store(self) -> tuple[int, int]:
        if self.path.name != "paper.nwa":
            raise AssertionError("the PC-specific replay is only for paper.nwa")
        names = section_names(self.data, self.sections)
        text_index = names.index(b".text.eadk_main")
        text = self.sections[text_index]
        pc = self.payload_address + text[4] + 0xA
        if pc != 0x90210972:
            raise AssertionError(f"paper startup PC moved: {pc:#x}")
        target = struct.unpack_from("<I", self.image, text[4] + 0xFC)[0]
        if not self.memory.owns(self.owner, target, 4):
            raise AssertionError(f"paper first .bss store is not visible: {target:#x}")
        return pc, target


def sector_rebuild_order(data: bytes, sections: list[tuple[int, ...]]) -> list[int]:
    """Return the safe order used by the one-sector NOR reconstruction model."""
    targets: set[int] = set()
    edges: set[tuple[int, int]] = set()
    for section in sections:
        if section[1] != 9:
            continue
        target = sections[section[7]]
        if not target[2] & 2:
            continue
        metadata = set(range(
            (PAYLOAD_OFFSET + section[4]) // SECTOR,
            (PAYLOAD_OFFSET + section[4] + section[5] - 1) // SECTOR + 1,
        ))
        section_targets = set()
        for offset in range(section[4], section[4] + section[5], 8):
            relocation, _ = struct.unpack_from("<II", data, offset)
            target_sector = (PAYLOAD_OFFSET + target[4] + relocation) // SECTOR
            targets.add(target_sector)
            section_targets.add(target_sector)
        edges.update(
            (target_sector, metadata_sector)
            for target_sector in section_targets
            for metadata_sector in metadata
            if target_sector != metadata_sector
        )

    order: list[int] = []
    remaining = set(targets)
    while remaining:
        ready = sorted(
            sector for sector in remaining
            if not any(source in remaining and destination == sector for source, destination in edges)
        )
        if not ready:
            raise AssertionError("relocation metadata dependency cycle")
        order.extend(ready)
        remaining.difference_update(ready)
    return order


class NwaLaunchPathTests(unittest.TestCase):
    def test_one_sector_rebuild_replays_every_example_without_erasing_metadata(self):
        """Exercise the install-side order, not only the final ELF arithmetic."""
        for path in sorted(EXAMPLES.glob("*.nwa")):
            data, sections = parse_elf(path)
            order = sector_rebuild_order(data, sections)
            expected = bytes(HELPERS.simulate_relocations(data, sections, return_image=True))
            image = bytearray(data)
            payload_base = NWA_START + PAYLOAD_OFFSET
            for sector_index in order:
                sector_address = sector_index * SECTOR
                start = max(0, sector_address - PAYLOAD_OFFSET)
                end = min(len(image), sector_address + SECTOR - PAYLOAD_OFFSET)
                self.assertLess(start, end, path.name)
                # This is the sector staging/erase/program cycle. The model
                # replaces exactly the payload portion, so any later scan of
                # a relocation table exposes an unsafe ordering immediately.
                image[start:end] = expected[start:end]
                for section in sections:
                    if section[1] != 9:
                        continue
                    table_start = section[4]
                    table_end = table_start + section[5]
                    if table_start < end and start < table_end:
                        dependent_targets = {
                            (PAYLOAD_OFFSET + sections[section[7]][4] + struct.unpack_from(
                                "<I", data, offset)[0]) // SECTOR
                            for offset in range(section[4], section[4] + section[5], 8)
                        }
                        future_targets = set(order[order.index(sector_index) + 1:])
                        if dependent_targets & future_targets:
                            self.fail(f"{path.name}: erased relocation table still needed later")
            self.assertEqual(image, expected, path.name)
            self.assertLessEqual(len(order) * SECTOR, len(data) + SECTOR, path.name)

    def test_every_example_replays_storage_to_first_entry(self):
        examples = sorted(EXAMPLES.glob("*.nwa"))
        self.assertGreaterEqual(len(examples), 4)
        for path in examples:
            replay = LaunchReplay(path)
            replay.reserve_process_and_runtime()
            writes = replay.prepare_runtime()
            self.assertTrue(writes, path.name)
            entry = replay.entry()
            self.assertEqual(entry & 1, 1, path.name)
            self.assertGreaterEqual(entry & ~1, NWA_START, path.name)

    def test_paper_fault_pc_replays_the_exact_bss_store(self):
        replay = LaunchReplay(EXAMPLES / "paper.nwa")
        replay.reserve_process_and_runtime()
        replay.prepare_runtime()
        pc, target = replay.paper_first_store()
        self.assertEqual(pc, 0x90210972)
        self.assertEqual(target, 0x2402_81A0)
        self.assertEqual(target & (PAGE - 1), 0x1A0)

    def test_mpu_page_map_has_no_hidden_page_inside_runtime(self):
        for path in EXAMPLES.glob("*.nwa"):
            replay = LaunchReplay(path)
            replay.reserve_process_and_runtime()
            expected = set(range(RAM_BASE, RAM_END, PAGE))
            self.assertTrue(
                expected.issubset(replay.memory.visible[replay.owner]),
                path.name,
            )

    def test_source_keeps_runtime_reservation_before_final_page_map(self):
        process = (ROOT / "kernel/src/process.rs").read_text()
        memory = (ROOT / "kernel/src/memory.rs").read_text()
        reserve = process.index("memory::alloc_at(")
        final_map = process.index("memory::map_pages(id);", reserve)
        self.assertLess(reserve, final_map)
        self.assertIn("owned(memory, owner, start + page * PAGE_SIZE)", memory)
        self.assertIn("NWA_RAM_END - NWA_RAM_BASE", (ROOT / "kernel/src/nwa_driver/runtime.rs").read_text())

    def test_every_relocated_abs32_data_pointer_is_nonzero_and_owned_when_ram(self):
        for path in EXAMPLES.glob("*.nwa"):
            data, sections = parse_elf(path)
            replay = LaunchReplay(path)
            replay.reserve_process_and_runtime()
            relocated = replay.image
            for relocation in sections:
                if relocation[1] != 9:
                    continue
                target_section = sections[relocation[7]]
                if not target_section[2] & 2:
                    continue
                symbol_section = sections[relocation[6]]
                for offset in range(relocation[4], relocation[4] + relocation[5], 8):
                    relocation_offset, info = struct.unpack_from("<II", data, offset)
                    if info & 0xFF != 2:
                        continue
                    target = target_section[4] + relocation_offset
                    value = struct.unpack_from("<I", relocated, target)[0]
                    symbol_index = info >> 8
                    symbol = struct.unpack_from("<IIIBBH", data, symbol_section[4] + symbol_index * 16)
                    symbol_type = symbol[3] & 0x0F
                    if symbol_type != 2 and RAM_BASE <= value < RAM_END:
                        self.assertTrue(replay.memory.owns(replay.owner, value, 4), path.name)
                    if symbol_type != 2 and symbol[5] != 0:
                        self.assertNotEqual(value, 0, f"{path.name}: null defined data relocation")


if __name__ == "__main__":
    unittest.main()
