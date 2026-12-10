"""Model and source contracts for on-demand application and NWA RAM."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import unittest


ROOT = Path(__file__).parents[2]
PAGE = 4096
REGIONS = ((0, 80), (80, 96), (96, 104), (104, 112))
NWA_START_PAGE = 39
NWA_PAGES = 41


class PageModel:
    def __init__(self) -> None:
        self.pages: list[int | None] = [None] * 112

    def alloc(self, owner: int, count: int) -> int | None:
        for start, end in REGIONS:
            for page in range(start, end - count + 1):
                if all(self.pages[index] is None for index in range(page, page + count)):
                    self.pages[page : page + count] = [owner] * count
                    return page
        return None

    def alloc_at(self, owner: int, page: int, count: int) -> bool:
        if any(self.pages[index] is not None for index in range(page, page + count)):
            return False
        self.pages[page : page + count] = [owner] * count
        return True

    def free_owner(self, owner: int) -> None:
        self.pages = [None if current == owner else current for current in self.pages]


@dataclass
class Process:
    state: str
    parent: int | None


def discard(memory: PageModel, processes: dict[int, Process], owner: int) -> bool:
    process = processes.pop(owner, None)
    if process is None:
        return False
    for child in processes.values():
        if child.parent == owner:
            child.parent = process.parent
    memory.free_owner(owner)
    return True


def alloc_reclaiming(
    memory: PageModel,
    processes: dict[int, Process],
    owner: int,
    count: int,
    protected: int | None = None,
) -> int | None:
    while (address := memory.alloc(owner, count)) is None:
        candidate = next(
            (
                process_id
                for process_id, process in processes.items()
                if process.state == "paused"
                and process_id != owner
                and process_id != protected
            ),
            None,
        )
        if candidate is None:
            return None
        discard(memory, processes, candidate)
    return address


class MemoryReclaimModelTests(unittest.TestCase):
    def test_native_allocations_can_use_the_idle_nwa_window(self) -> None:
        memory = PageModel()
        self.assertEqual(memory.alloc(1, 39), 0)
        self.assertEqual(memory.alloc(1, 8), NWA_START_PAGE)

    def test_heap_growth_evicts_a_paused_process_then_retries(self) -> None:
        memory = PageModel()
        processes = {
            1: Process("paused", None),
            2: Process("running", 1),
        }
        self.assertEqual(memory.alloc(2, 39), 0)
        self.assertEqual(memory.alloc(1, NWA_PAGES), NWA_START_PAGE)
        self.assertEqual(memory.alloc(2, 8), 80)

        allocation = alloc_reclaiming(memory, processes, 2, 16)

        self.assertEqual(allocation, NWA_START_PAGE)
        self.assertNotIn(1, processes)
        self.assertIsNone(processes[2].parent)
        self.assertEqual(memory.pages[80:88], [2] * 8)

    def test_nwa_launch_reclaims_then_exit_releases_the_fixed_window(self) -> None:
        memory = PageModel()
        processes = {
            1: Process("paused", None),
            2: Process("running", 1),
        }
        self.assertEqual(memory.alloc(1, 39), 0)
        self.assertEqual(memory.alloc(2, 8), NWA_START_PAGE)
        self.assertEqual(memory.alloc(1, 16), NWA_START_PAGE + 8)

        for process_id in list(processes):
            discard(memory, processes, process_id)
        self.assertTrue(memory.alloc_at(1, NWA_START_PAGE, NWA_PAGES))
        self.assertEqual(memory.pages[NWA_START_PAGE : NWA_START_PAGE + NWA_PAGES], [1] * NWA_PAGES)

        memory.free_owner(1)
        self.assertEqual(memory.alloc(4, NWA_START_PAGE), 0)
        self.assertEqual(memory.alloc(3, NWA_PAGES), NWA_START_PAGE)


class MemoryReclaimSourceTests(unittest.TestCase):
    def test_syscall_allocates_through_process_reclamation(self) -> None:
        syscall = (ROOT / "kernel/abi/src/syscalls.rs").read_text()
        process = (ROOT / "kernel/src/process.rs").read_text()
        self.assertIn("crate::process::alloc(owner, size as usize, true)?", syscall)
        self.assertIn("Err(Error::ENOMEM) if discard_paused", process)
        self.assertIn("child.parent = process.parent", process)

    def test_nwa_clears_processes_before_reserving_its_runtime(self) -> None:
        process = (ROOT / "kernel/src/process.rs").read_text()
        launch = process[process.index("pub fn launch_nwa(") : process.index("fn find_nwa_manager")]
        create = process[process.index("fn create(") : process.index("fn take_area(")]
        self.assertLess(launch.index("discard(processes, id)"), launch.index("create(processes"))
        self.assertIn("memory::alloc_at(", create)
        self.assertIn("crate::nwa::runtime_capacity() as usize", create)

    def test_no_nwa_ram_is_excluded_and_relocation_scratch_is_temporary(self) -> None:
        memory = (ROOT / "kernel/src/memory.rs").read_text()
        relocation = (ROOT / "kernel/src/nwa_driver/relocation.rs").read_text()
        self.assertNotIn("overlaps_nwa_runtime", memory)
        self.assertNotIn("RELOCATION_SCRATCH_START", memory)
        allocated = relocation.index("crate::process::alloc(0, FLASH_SECTOR_SIZE, true)?")
        released = relocation.index("crate::memory::free(0, buffer_address)")
        self.assertLess(allocated, released)


if __name__ == "__main__":
    unittest.main()
