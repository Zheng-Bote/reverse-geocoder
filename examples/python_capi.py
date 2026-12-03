#!/usr/bin/env python3
"""Minimal ctypes example for the Rust re-geocode C API.

Usage:
    python3 examples/python_capi.py --config re-geocode.ini \
        --lat 48.137154 --lon 11.576124 --api nominatim --lang de
"""

from __future__ import annotations

import argparse
import ctypes
import json
import platform
from pathlib import Path


class GeocodeResult(ctypes.Structure):
    _fields_ = [
        ("address_english", ctypes.c_char_p),
        ("address_local", ctypes.c_char_p),
        ("country_code", ctypes.c_char_p),
        ("json_full", ctypes.c_char_p),
        ("success", ctypes.c_int),
    ]


def default_library() -> Path:
    extension = ".dylib" if platform.system() == "Darwin" else ".so"
    root = Path(__file__).resolve().parent.parent
    for profile in ("release", "debug"):
        candidate = root / "target" / profile / f"libregeocode{extension}"
        if candidate.exists():
            return candidate
    return root / "target" / "debug" / f"libregeocode{extension}"


def main() -> int:
    parser = argparse.ArgumentParser(description="regeocode C API example")
    parser.add_argument("--library", type=Path, default=None)
    parser.add_argument("--config", default="re-geocode.ini")
    parser.add_argument("--lat", type=float, required=True)
    parser.add_argument("--lon", type=float, required=True)
    parser.add_argument("--api", default="nominatim")
    parser.add_argument("--lang", default="")
    args = parser.parse_args()

    library_path = args.library or default_library()
    lib = ctypes.CDLL(str(library_path))

    lib.geocoder_new.argtypes = [ctypes.c_char_p]
    lib.geocoder_new.restype = ctypes.c_void_p

    lib.geocoder_lookup.argtypes = [
        ctypes.c_void_p,
        ctypes.c_double,
        ctypes.c_double,
        ctypes.c_char_p,
        ctypes.c_char_p,
    ]
    lib.geocoder_lookup.restype = GeocodeResult

    lib.geocoder_result_free.argtypes = [ctypes.POINTER(GeocodeResult)]
    lib.geocoder_free.argtypes = [ctypes.c_void_p]

    handle = lib.geocoder_new(args.config.encode())
    if not handle:
        print("geocoder_new returned NULL (check the configuration path)")
        return 1

    try:
        result = lib.geocoder_lookup(
            handle,
            args.lat,
            args.lon,
            args.api.encode(),
            args.lang.encode() or None,
        )

        if not result.success:
            print("Lookup failed")
            return 1

        print(f"English: {result.address_english.decode() if result.address_english else ''}")
        print(f"Local:   {result.address_local.decode() if result.address_local else ''}")
        print(f"Country: {result.country_code.decode() if result.country_code else ''}")
        if result.json_full:
            print(json.dumps(json.loads(result.json_full.decode()), indent=2))

        lib.geocoder_result_free(ctypes.byref(result))
        return 0
    finally:
        lib.geocoder_free(handle)


if __name__ == "__main__":
    raise SystemExit(main())
