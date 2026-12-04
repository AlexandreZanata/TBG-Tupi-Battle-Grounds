#!/usr/bin/env python3
"""Refuses a Windows executable that needs a Visual C++ redistributable a player must install.

Usage: origins-windows-imports.py EXE

Lists every DLL the PE file imports (normal and delay-loaded) and exits 1 when one belongs to
the Visual C++ redistributable. Windows 10 and 11 ship the Universal CRT (api-ms-win-crt-*,
ucrtbase.dll) themselves, so those stay allowed.
"""
import re
import struct
import sys

REDISTRIBUTABLE = re.compile(r"^(vcruntime|msvcp|vcomp|concrt|vccorlib|vcamp|mfc)\d.*\.dll$", re.I)
IMPORT_DIRECTORY, DELAY_IMPORT_DIRECTORY = 1, 13


def sections(data, header):
    count, optional_size = struct.unpack_from("<H12xH", data, header + 6)
    first = header + 24 + optional_size
    for index in range(count):
        size, address, raw_size, raw_pointer = struct.unpack_from("<IIII", data, first + 40 * index + 8)
        yield address, max(size, raw_size), raw_pointer


def offset_of(table, rva):
    for address, size, raw_pointer in table:
        if address <= rva < address + size:
            return raw_pointer + rva - address
    raise ValueError(f"RVA {rva:#x} is outside every section")


def c_string(data, offset):
    return data[offset:data.index(b"\0", offset)].decode("ascii")


def directory(data, header, index):
    magic = struct.unpack_from("<H", data, header + 24)[0]
    if magic != 0x20B:
        raise ValueError("Only 64-bit (PE32+) executables are released")
    return struct.unpack_from("<II", data, header + 24 + 112 + 8 * index)


def descriptor_names(data, table, rva, stride, name_field):
    offset = offset_of(table, rva)
    while True:
        name_rva = struct.unpack_from("<I", data, offset + name_field)[0]
        if name_rva == 0:
            return
        yield c_string(data, offset_of(table, name_rva))
        offset += stride


def imports(data):
    header = struct.unpack_from("<I", data, 0x3C)[0]
    if data[:2] != b"MZ" or data[header:header + 4] != b"PE\0\0":
        raise ValueError("Not a PE executable")
    table = list(sections(data, header))
    found = set()
    for index, stride, name_field in ((IMPORT_DIRECTORY, 20, 12), (DELAY_IMPORT_DIRECTORY, 32, 4)):
        rva, size = directory(data, header, index)
        if rva and size:
            found.update(descriptor_names(data, table, rva, stride, name_field))
    return sorted(found, key=str.lower)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with open(sys.argv[1], "rb") as exe:
        names = imports(exe.read())
    print("\n".join(names))
    needed = [name for name in names if REDISTRIBUTABLE.match(name)]
    if needed:
        sys.exit(f"Players would have to install the Visual C++ runtime for: {', '.join(needed)}")


if __name__ == "__main__":
    main()
