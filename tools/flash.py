#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""DFU helper for the bootloader's DFU interface.

This tool talks only to the bootloader DFU class through dfu-util. It never
uses the UnboundOS USB serial protocol. Internal flash is disabled by default
and requires an explicit --allow-bootloader confirmation.
"""

from __future__ import annotations

import argparse
import shutil
import struct
import subprocess
import sys
from pathlib import Path

VID = "0483"
PID = "a291"
EXTERNAL_START = 0x9000_0000
EXTERNAL_END = 0x9080_0000
def parser() -> argparse.ArgumentParser:
    result = argparse.ArgumentParser(description="Flasher DFU externe UnboundOS")
    result.add_argument("--list", action="store_true", help="afficher les périphériques DFU détectés")
    result.add_argument("--file", type=Path, help="DFU externe à flasher (par défaut: build/librecalc-ext.dfu)")
    result.add_argument("--binary", type=Path, help="binaire brut à flasher avec --address")
    result.add_argument("--address", type=parse_any_address, help="adresse DFU (externe par défaut)")
    result.add_argument("--allow-bootloader", action="store_true", help="autoriser explicitement 0x08000000..0x0807FFFF")
    result.add_argument("--yes", action="store_true", help="ne pas demander de confirmation")
    return result


def parse_any_address(value: str) -> int:
    try:
        address = int(value, 0)
    except ValueError as error:
        raise argparse.ArgumentTypeError("adresse invalide") from error
    if not (EXTERNAL_START <= address < EXTERNAL_END or 0x0800_0000 <= address < 0x0808_0000):
        raise argparse.ArgumentTypeError("adresse hors des Flashs STM32/OSPI supportées")
    return address


def require_dfu_util() -> str:
    command = shutil.which("dfu-util")
    if command is None:
        raise SystemExit("dfu-util est requis. Installez-le avec le paquet dfu-util de votre distribution.")
    return command


def show_devices(command: str) -> None:
    subprocess.run([command, "-l"], check=False)


def detect_device() -> bool:
    try:
        import usb.core  # type: ignore[import-not-found]
    except ImportError:
        return True
    return usb.core.find(idVendor=int(VID, 16), idProduct=int(PID, 16)) is not None


def confirm(message: str, automatic: bool) -> None:
    if automatic:
        return
    answer = input(f"{message}\nContinuer ? [o/N] ").strip().lower()
    if answer not in {"o", "oui", "y", "yes"}:
        raise SystemExit("Opération annulée.")


def dfu_addresses(image: Path) -> list[int]:
    data = image.read_bytes()
    if data[:5] != b"DfuSe":
        raise SystemExit(f"Format DFU non reconnu : {image}")
    target_offset = 11
    if data[target_offset : target_offset + 6] != b"Target":
        raise SystemExit(f"Cible DfuSe non reconnue : {image}")
    elements_length = struct.unpack_from("<I", data, target_offset + 266)[0]
    element_count = struct.unpack_from("<I", data, target_offset + 270)[0]
    cursor = target_offset + 274
    addresses = []
    for _ in range(element_count):
        if cursor + 8 > len(data):
            raise SystemExit(f"DFU tronqué : {image}")
        address, length = struct.unpack_from("<II", data, cursor)
        addresses.append(address)
        cursor += 8 + length
    if cursor != target_offset + 274 + elements_length:
        raise SystemExit(f"Taille DFU incohérente : {image}")
    return addresses


def dfu_elements(image: Path) -> list[tuple[int, bytes]]:
    data = image.read_bytes()
    addresses = dfu_addresses(image)
    cursor = 11 + 274
    elements = []
    for address in addresses:
        length = struct.unpack_from("<I", data, cursor + 4)[0]
        cursor += 8
        elements.append((address, data[cursor : cursor + length]))
        cursor += length
    return elements


def flash_dfu(command: str, image: Path, automatic: bool, allow_bootloader: bool) -> None:
    if not image.is_file():
        raise SystemExit(f"Fichier introuvable : {image}")
    addresses = dfu_addresses(image)
    internal = [address for address in addresses if 0x0800_0000 <= address < 0x0808_0000]
    if internal and not allow_bootloader:
        raise SystemExit("Ce DFU contient le bootloader. Relancez avec --allow-bootloader après vérification.")
    if any(not (EXTERNAL_START <= address < EXTERNAL_END or 0x0800_0000 <= address < 0x0808_0000) for address in addresses):
        raise SystemExit("Refus : ce DFU contient une adresse non supportée.")
    if internal:
        confirm("ATTENTION : ce DFU va réécrire le bootloader interne (0x08000000).", False)
    confirm(f"Flash DFU externe : {image}", automatic)
    subprocess.run([command, "-d", f"{VID}:{PID}", "-D", str(image)], check=True)


def flash_binary(command: str, binary: Path, address: int, automatic: bool, allow_bootloader: bool) -> None:
    if not binary.is_file():
        raise SystemExit(f"Fichier introuvable : {binary}")
    end = address + binary.stat().st_size
    internal = 0x0800_0000 <= address < 0x0808_0000
    limit = 0x0808_0000 if internal else EXTERNAL_END
    if end > limit:
        raise SystemExit("Le binaire dépasse la région Flash sélectionnée.")
    if internal and not allow_bootloader:
        raise SystemExit("Adresse interne refusée. Ajoutez --allow-bootloader après vérification.")
    if internal:
        confirm("ATTENTION : ce binaire va réécrire le bootloader interne (0x08000000).", False)
    confirm(f"Flash brut : {binary} à 0x{address:08X}", automatic)
    subprocess.run(
        [command, "-d", f"{VID}:{PID}", "-a", "0", "-s", f"0x{address:08X}:force", "-D", str(binary)],
        check=True,
    )


def interactive(command: str) -> int:
    print("UnboundOS DFU — communication via le bootloader uniquement")
    print("1. Détecter les périphériques DFU")
    print("2. Flasher build/librecalc-ext.dfu (Flash externe)")
    print("3. Flasher build/librecalc.dfu (externe + bootloader)")
    print("4. Extraire et flasher séparément un élément de librecalc.dfu")
    print("5. Flasher un binaire externe à une adresse 0x900...")
    print("6. Flasher un binaire interne 0x080... (dangereux)")
    choice = input("Choix [1-6] : ").strip()
    if choice == "1":
        show_devices(command)
    elif choice == "2":
        flash_dfu(command, Path("build/librecalc-ext.dfu"), False, False)
    elif choice == "3":
        flash_dfu(command, Path("build/librecalc.dfu"), False, True)
    elif choice == "4":
        image = Path(input("DFU source [build/librecalc.dfu] : ").strip() or "build/librecalc.dfu")
        elements = dfu_elements(image)
        print("Éléments détectés :")
        for index, (address, data) in enumerate(elements, 1):
            print(f"{index}. 0x{address:08X} · {len(data):,} octets")
        selected = int(input("Élément à flasher [0=annuler] : ").strip())
        if selected == 0:
            return 0
        if not 1 <= selected <= len(elements):
            raise SystemExit("Élément invalide.")
        address, data = elements[selected - 1]
        output = Path("build") / "dfu-elements" / image.stem / f"0x{address:08x}.bin"
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(data)
        internal = 0x0800_0000 <= address < 0x0808_0000
        flash_binary(command, output, address, False, internal)
    elif choice in {"5", "6"}:
        binary = Path(input("Binaire : ").strip())
        raw_address = input("Adresse (ex. 0x90000000) : ").strip()
        address = parse_any_address(raw_address)
        internal = 0x0800_0000 <= address < 0x0808_0000
        if (choice == "5" and internal) or (choice == "6" and not internal):
            raise SystemExit("L’adresse ne correspond pas au choix sélectionné.")
        flash_binary(command, binary, address, False, internal)
    else:
        raise SystemExit("Choix invalide.")
    return 0


def main() -> int:
    if len(sys.argv) == 1:
        return interactive(require_dfu_util())
    args = parser().parse_args()
    command = require_dfu_util()
    if args.list:
        show_devices(command)
        return 0
    if args.binary is not None and args.address is None:
        raise SystemExit("--binary doit être utilisé avec --address.")
    if args.binary is not None and args.file is not None:
        raise SystemExit("Choisissez --file ou --binary, pas les deux.")
    if not detect_device():
        print("Calculatrice non détectée. Démarrez le mode DFU du bootloader.", file=sys.stderr)
        show_devices(command)
        return 1
    if args.binary is not None:
        flash_binary(command, args.binary, args.address, args.yes, args.allow_bootloader)
        return 0
    flash_dfu(command, args.file or Path("build/librecalc-ext.dfu"), args.yes, args.allow_bootloader)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
