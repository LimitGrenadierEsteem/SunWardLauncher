"""Read-only verification of Sunward PE resources; never loads executable code.

Run on Windows with standard Python. Exit 0 means all required checks passed.
Only the selected launcher EXE, Cargo package version, and assets/icon.ico are opened.
"""

import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import struct
import sys
import tomllib


MAX_RESOURCE = 16 * 1024 * 1024
MAX_VERSION = 1024 * 1024
MAX_PE_SIZE = 1024 * 1024 * 1024
FIELDS = (
    "CompanyName", "ProductName", "FileDescription", "InternalName",
    "OriginalFilename", "FileVersion", "ProductVersion", "LegalCopyright",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def file_sha256(path):
    require(path.stat().st_size <= MAX_PE_SIZE, "EXE exceeds the 1 GiB verification limit")
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def read_ico(path):
    require(path.stat().st_size <= MAX_RESOURCE, "ICO exceeds 16 MiB limit")
    data = path.read_bytes()
    require(len(data) >= 6, "ICO header is truncated")
    reserved, kind, count = struct.unpack_from("<HHH", data)
    require(reserved == 0 and kind == 1 and 1 <= count <= 256, "Invalid ICO header")
    table_end = 6 + 16 * count
    require(len(data) >= table_end, "ICO directory is truncated")
    entries = []
    for index in range(count):
        entry = struct.unpack_from("<BBBBHHII", data, 6 + 16 * index)
        size, offset = entry[-2:]
        require(size > 0 and offset >= table_end and offset + size <= len(data),
                f"Invalid ICO entry {index}")
        entries.append((entry[:-1], data[offset:offset + size]))
    return data, entries


class WindowsResources:
    def __init__(self):
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        version = ctypes.WinDLL("version", use_last_error=True)
        ptr, u32 = ctypes.c_void_p, ctypes.c_uint32
        self.load_library = kernel.LoadLibraryExW
        self.load_library.argtypes = (ctypes.c_wchar_p, ptr, u32)
        self.load_library.restype = ptr
        self.free_library = kernel.FreeLibrary
        self.free_library.argtypes = (ptr,)
        self.free_library.restype = ctypes.c_int
        self.find_resource = kernel.FindResourceW
        self.find_resource.argtypes = (ptr, ptr, ptr)
        self.find_resource.restype = ptr
        self.size_resource = kernel.SizeofResource
        self.size_resource.argtypes = (ptr, ptr)
        self.size_resource.restype = u32
        self.load_resource = kernel.LoadResource
        self.load_resource.argtypes = (ptr, ptr)
        self.load_resource.restype = ptr
        self.lock_resource = kernel.LockResource
        self.lock_resource.argtypes = (ptr,)
        self.lock_resource.restype = ptr
        self.version_size = version.GetFileVersionInfoSizeW
        self.version_size.argtypes = (ctypes.c_wchar_p, ctypes.POINTER(u32))
        self.version_size.restype = u32
        self.version_info = version.GetFileVersionInfoW
        self.version_info.argtypes = (ctypes.c_wchar_p, u32, u32, ptr)
        self.version_info.restype = ctypes.c_int
        self.version_query = version.VerQueryValueW
        self.version_query.argtypes = (ptr, ctypes.c_wchar_p, ctypes.POINTER(ptr),
                                      ctypes.POINTER(ctypes.c_uint))
        self.version_query.restype = ctypes.c_int

    def resource_bytes(self, module, kind, resource_id):
        resource = self.find_resource(module, ctypes.c_void_p(resource_id), ctypes.c_void_p(kind))
        if not resource:
            raise ctypes.WinError(ctypes.get_last_error())
        size = self.size_resource(module, resource)
        require(0 < size <= MAX_RESOURCE, f"Invalid resource size: {size}")
        loaded = self.load_resource(module, resource)
        if not loaded:
            raise ctypes.WinError(ctypes.get_last_error())
        address = self.lock_resource(loaded)
        require(bool(address), "LockResource returned NULL")
        return ctypes.string_at(address, size)

    def verify_icon(self, path, entries, errors):
        # DATAFILE | IMAGE_RESOURCE: map resources only; no imports, DllMain or entry point.
        module = self.load_library(str(path), None, 0x00000002 | 0x00000020)
        if not module:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            group = self.resource_bytes(module, 14, 1)  # RT_GROUP_ICON, group ID 1
            require(len(group) >= 6, "Icon group is truncated")
            reserved, kind, count = struct.unpack_from("<HHH", group)
            require(reserved == 0 and kind == 1 and count == len(entries),
                    "Icon group header/count differs from assets/icon.ico")
            require(len(group) >= 6 + 14 * count, "Icon group entries are truncated")
            results = []
            for index, (source_entry, source_payload) in enumerate(entries):
                group_entry = struct.unpack_from("<BBBBHHIH", group, 6 + 14 * index)
                resource_id = group_entry[-1]
                payload = self.resource_bytes(module, 3, resource_id)  # RT_ICON
                metadata_match = group_entry[:-1] == source_entry
                bytes_match = payload == source_payload
                if not metadata_match or not bytes_match:
                    errors.append(f"Icon entry {index} does not exactly match assets/icon.ico")
                results.append({
                    "index": index, "resource_id": resource_id, "bytes": len(payload),
                    "sha256": sha256(payload), "metadata_match": metadata_match,
                    "payload_matches_asset": bytes_match,
                })
            return {"group_id": 1, "image_count": count, "entries": results}
        finally:
            self.free_library(module)

    def verify_versions(self, path, expected, errors):
        ignored = ctypes.c_uint32()
        size = self.version_size(str(path), ctypes.byref(ignored))
        require(0 < size <= MAX_VERSION, f"Missing/invalid VersionInfo size: {size}")
        buffer = ctypes.create_string_buffer(size)
        if not self.version_info(str(path), 0, size, buffer):
            raise ctypes.WinError(ctypes.get_last_error())

        def query(key):
            pointer, length = ctypes.c_void_p(), ctypes.c_uint()
            ok = self.version_query(buffer, key, ctypes.byref(pointer), ctypes.byref(length))
            return (pointer.value, length.value) if ok else (None, 0)

        pointer, length = query("\\")
        require(bool(pointer) and length >= 52, "Missing VS_FIXEDFILEINFO")
        fixed = struct.unpack("<13I", ctypes.string_at(pointer, 52))
        require(fixed[0] == 0xFEEF04BD, "Invalid VS_FIXEDFILEINFO signature")

        def version_parts(ms, ls):
            return [ms >> 16, ms & 65535, ls >> 16, ls & 65535]

        numeric = {"FileVersion": version_parts(fixed[2], fixed[3]),
                   "ProductVersion": version_parts(fixed[4], fixed[5])}
        required_version = [int(part) for part in expected["FileVersion"].split(".")] + [0]
        for field, value in numeric.items():
            if value != required_version:
                errors.append(f"Numeric {field}: expected {required_version}, got {value}")
        pointer, length = query("\\VarFileInfo\\Translation")
        require(bool(pointer) and 0 < length <= 128 and length % 4 == 0,
                "Missing/invalid VersionInfo translations")
        translations = struct.iter_unpack("<HH", ctypes.string_at(pointer, length))
        strings = {}
        for language, codepage in translations:
            key = f"{language:04x}{codepage:04x}"
            values = {}
            for field in FIELDS:
                pointer, length = query(f"\\StringFileInfo\\{key}\\{field}")
                require(bool(pointer) and 0 < length <= 4096, f"Missing/invalid {key}/{field}")
                values[field] = ctypes.wstring_at(pointer, length).rstrip("\0")
            for field, wanted in expected.items():
                if field != "copyright_license" and values[field] != wanted:
                    errors.append(f"{key}/{field}: expected {wanted!r}, got {values[field]!r}")
            copyright_text = values["LegalCopyright"]
            if "Kayla's Systems" not in copyright_text or expected["copyright_license"] not in copyright_text:
                errors.append(f"{key}/LegalCopyright lacks company or {expected['copyright_license']}")
            strings[key] = values
        return {"fixed": numeric, "strings": strings}


class PEReader:
    """Bounded reads of PE headers/export data; does not map or execute code."""
    def __init__(self, path):
        self.file = path.open("rb")
        self.size = path.stat().st_size
        require(self.size <= MAX_PE_SIZE, "PE exceeds the 1 GiB limit")
        require(self.read(0, 2) == b"MZ", "Missing MZ header")
        header = struct.unpack("<I", self.read(0x3C, 4))[0]
        require(header <= 16 * 1024 * 1024, "PE header offset exceeds limit")
        require(self.read(header, 4) == b"PE\0\0", "Missing PE signature")
        coff = self.read(header + 4, 20)
        self.machine, count = struct.unpack_from("<HH", coff)
        optional_size = struct.unpack_from("<H", coff, 16)[0]
        require(1 <= count <= 96 and 120 <= optional_size <= 4096, "Invalid PE header sizes")
        optional = self.read(header + 24, optional_size)
        magic = struct.unpack_from("<H", optional)[0]
        require(magic in (0x10B, 0x20B), "Unsupported PE optional header")
        self.pointer_size = 8 if magic == 0x20B else 4
        base_offset = 24 if self.pointer_size == 8 else 28
        self.image_base = struct.unpack_from("<Q" if self.pointer_size == 8 else "<I", optional, base_offset)[0]
        self.header_size = struct.unpack_from("<I", optional, 60)[0]
        directory_offset = 112 if self.pointer_size == 8 else 96
        self.export_rva, self.export_size = struct.unpack_from("<II", optional, directory_offset)
        self.sections = []
        for index in range(count):
            section = self.read(header + 24 + optional_size + index * 40, 40)
            virtual_size, rva, raw_size, raw_offset = struct.unpack_from("<IIII", section, 8)
            self.sections.append((rva, virtual_size, raw_size, raw_offset))

    def read(self, offset, count):
        require(0 <= count <= MAX_RESOURCE and 0 <= offset <= self.size - count, "PE read out of bounds")
        self.file.seek(offset)
        data = self.file.read(count)
        require(len(data) == count, "Short PE read")
        return data

    def offset(self, rva, count=1):
        if 0 <= rva and rva + count <= self.header_size:
            return rva
        for start, _virtual_size, raw_size, raw_offset in self.sections:
            if start <= rva and rva + count <= start + raw_size:
                return raw_offset + rva - start
        raise ValueError(f"RVA 0x{rva:x} is not backed by file data")

    def at(self, rva, count):
        return self.read(self.offset(rva, count), count)

    def c_string(self, rva):
        offset = self.offset(rva)
        data = self.read(offset, min(256, self.size - offset))
        end = data.find(b"\0")
        require(end >= 0, "PE string exceeds 255 characters")
        return data[:end].decode("ascii")

    def agility_exports(self, errors):
        require(self.machine == 0x8664 and self.pointer_size == 8, "Runtime is not AMD64 PE32+")
        require(self.export_rva != 0 and self.export_size >= 40, "Missing export directory")
        directory = self.at(self.export_rva, 40)
        functions, names, function_rva, name_rva, ordinal_rva = struct.unpack_from("<IIIII", directory, 20)
        require(0 < names <= functions <= 65536, "Invalid export counts")
        function_table = struct.unpack(f"<{functions}I", self.at(function_rva, functions * 4))
        name_table = struct.unpack(f"<{names}I", self.at(name_rva, names * 4))
        ordinal_table = struct.unpack(f"<{names}H", self.at(ordinal_rva, names * 2))
        wanted = {"D3D12SDKVersion", "D3D12SDKPath"}
        found = {}
        for name_address, ordinal in zip(name_table, ordinal_table):
            name = self.c_string(name_address)
            if name not in wanted:
                continue
            require(ordinal < functions, "Export ordinal is out of range")
            address = function_table[ordinal]
            require(address != 0 and not self.export_rva <= address < self.export_rva + self.export_size,
                    f"{name} is empty or forwarded")
            found[name] = {"rva": f"0x{address:x}"}
            try:
                if name == "D3D12SDKVersion":
                    found[name]["value"] = struct.unpack("<I", self.at(address, 4))[0]
                else:
                    pointer = struct.unpack("<Q", self.at(address, 8))[0]
                    found[name]["value"] = self.c_string(pointer - self.image_base)
            except (ValueError, UnicodeError, struct.error) as exc:
                # Export presence is required; the informational data probe is optional.
                found[name]["data_probe_note"] = str(exc)
        for missing in sorted(wanted - found.keys()):
            errors.append(f"Required Agility SDK export missing: {missing}")
        return {"machine": "AMD64", "export_name_count": names, "symbols": found}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path(r"C:\Games\GTA6.Xbox.v1.0.2.1\sunward-pc"))
    parser.add_argument("--output", type=Path, help="Optional JSON report path")
    parser.add_argument("--exe", type=Path, help="Launcher to verify; defaults to the repository release output")
    args = parser.parse_args()
    report = {"ok": False, "errors": [], "files": {}}
    try:
        require(os.name == "nt", "Run this script on Windows")
        api = WindowsResources()
        asset, entries = read_ico(args.repo / "assets/icon.ico")
        report["asset"] = {"path": str(args.repo / "assets/icon.ico"), "bytes": len(asset),
                           "sha256": sha256(asset), "images": len(entries)}
        version = tomllib.loads((args.repo / "launcher/Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
        specs = (
            ("launcher", "launcher/target/release/PlayGTAVI.exe", "PlayGTAVI", version, "MIT"),
        )
        for kind, relative, internal, version, license_name in specs:
            path = (args.exe or (args.repo / relative)).resolve()
            result = {"path": str(path), "errors": []}
            report["files"][kind] = result
            expected = {
                "CompanyName": "Kayla's Systems", "ProductName": "Sunward PC",
                "FileDescription": f"Sunward PC {kind.title()}", "InternalName": internal,
                "OriginalFilename": internal + ".exe", "FileVersion": version,
                "ProductVersion": version, "copyright_license": license_name,
            }
            operations = (
                ("sha256", lambda: file_sha256(path)),
                ("version_info", lambda: api.verify_versions(path, expected, result["errors"])),
                ("icon", lambda: api.verify_icon(path, entries, result["errors"])),
            )
            for label, operation in operations:
                try:
                    result[label] = operation()
                except Exception as exc:
                    result["errors"].append(f"{label}: {type(exc).__name__}: {exc}")
            if kind == "runtime":
                pe = None
                try:
                    pe = PEReader(path)
                    result["agility_exports"] = pe.agility_exports(result["errors"])
                except Exception as exc:
                    result["errors"].append(f"agility_exports: {type(exc).__name__}: {exc}")
                finally:
                    if pe is not None:
                        pe.file.close()
            result["ok"] = not result["errors"]
        report["ok"] = all(item["ok"] for item in report["files"].values())
    except Exception as exc:
        report["errors"].append(f"{type(exc).__name__}: {exc}")
    encoded = json.dumps(report, ensure_ascii=True, indent=2) + "\n"
    if args.output:
        args.output.write_text(encoded, encoding="utf-8")
    sys.stdout.write(encoded)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
