#!/usr/bin/env python3
"""試験用の偽の PE（x86-64。PE32+）を書く。標準ライブラリだけ。

使い方: fake-pe.py <出力> <exe|dll> [--text <ファイル>] [--delay] [<読み込む DLL>...]

--delay を付けると、データの表の遅延読み込みの項（13 番）に 0 でない場所を書く
（check-dll-imports.sh が遅延読み込みの表を持つ PE を落とすことの試験用。中身は読まれない）。
読み込みの表に指定の DLL を並べた最小の PE を書き、--text のファイルの中身を末尾に足す
（印の文字列は末尾の文字として strings で読める。objdump -p は末尾の文字があっても読める）。
読む DLL が 0 個なら、読み込みの表を持たない PE を書く。
本物の Microsoft・EDB の DLL は使わない。偽物を試験の中で作る（CH28 design D6）。
"""
import struct
import sys

FILE_ALIGN = 0x200
SECT_ALIGN = 0x1000
SECT_RVA = 0x1000


def build(kind, dlls, text, delay=False):
    # 節の中身: [記述子 (n+1) * 20][ILT: 各 DLL 8 バイトの 0][名前 (NUL 終端・2 バイト境界)]
    n = len(dlls)
    desc_size = (n + 1) * 20
    ilt_off = desc_size
    names_off = ilt_off + n * 8
    names = b""
    name_offs = []
    for d in dlls:
        name_offs.append(names_off + len(names))
        raw = d.encode("ascii") + b"\0"
        if len(raw) % 2:
            raw += b"\0"
        names += raw
    if n:
        body = bytearray()
        for i in range(n):
            # OriginalFirstThunk, TimeDateStamp, ForwarderChain, Name, FirstThunk
            body += struct.pack("<IIIII", SECT_RVA + ilt_off + i * 8, 0, 0,
                                SECT_RVA + name_offs[i], SECT_RVA + ilt_off + i * 8)
        body += b"\0" * 20
        body += b"\0" * (n * 8)
        body += names
        sect_name = b".idata\0\0"
        import_rva, import_size = SECT_RVA, desc_size
    else:
        body = bytearray(b"\xc3")  # 読み込みの表を持たない
        sect_name = b".text\0\0\0"
        import_rva, import_size = 0, 0
    virt_size = len(body)
    raw_size = (len(body) + FILE_ALIGN - 1) // FILE_ALIGN * FILE_ALIGN
    body += b"\0" * (raw_size - len(body))

    dos = bytearray(64)
    dos[0:2] = b"MZ"
    struct.pack_into("<I", dos, 0x3C, 0x40)

    characteristics = 0x0022  # EXECUTABLE_IMAGE | LARGE_ADDRESS_AWARE
    if kind == "dll":
        characteristics |= 0x2000
    opt_size = 112 + 16 * 8
    coff = struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, opt_size, characteristics)
    size_of_image = SECT_RVA + (virt_size + SECT_ALIGN - 1) // SECT_ALIGN * SECT_ALIGN
    opt = bytearray()
    opt += struct.pack("<H", 0x20B)            # Magic
    opt += struct.pack("<BB", 14, 0)           # Linker version
    opt += struct.pack("<III", raw_size, 0, 0)  # SizeOfCode / InitData / UninitData
    opt += struct.pack("<I", SECT_RVA)         # AddressOfEntryPoint
    opt += struct.pack("<I", SECT_RVA)         # BaseOfCode
    opt += struct.pack("<Q", 0x180000000)      # ImageBase
    opt += struct.pack("<II", SECT_ALIGN, FILE_ALIGN)
    opt += struct.pack("<HHHHHH", 6, 0, 0, 0, 6, 0)  # OS / image / subsystem versions
    opt += struct.pack("<I", 0)                # Win32VersionValue
    opt += struct.pack("<I", size_of_image)
    opt += struct.pack("<I", FILE_ALIGN)       # SizeOfHeaders
    opt += struct.pack("<I", 0)                # CheckSum
    opt += struct.pack("<HH", 3, 0)            # Subsystem (CUI) / DllCharacteristics
    opt += struct.pack("<QQQQ", 0x100000, 0x1000, 0x100000, 0x1000)
    opt += struct.pack("<II", 0, 16)           # LoaderFlags / NumberOfRvaAndSizes
    assert len(opt) == 112, len(opt)
    dirs = bytearray(16 * 8)
    struct.pack_into("<II", dirs, 8, import_rva, import_size)  # [1] = Import
    if delay:
        struct.pack_into("<II", dirs, 13 * 8, SECT_RVA, 32)  # [13] = Delay Import
    opt += dirs

    sect = sect_name + struct.pack("<IIIIIIHHI", virt_size, SECT_RVA, raw_size, FILE_ALIGN,
                                   0, 0, 0, 0, 0x40000040 if n else 0x60000020)
    headers = bytes(dos) + b"PE\0\0" + coff + bytes(opt) + sect
    headers += b"\0" * (FILE_ALIGN - len(headers))
    return headers + bytes(body) + text


def main(argv):
    args = argv[1:]
    text_file = None
    if "--text" in args:
        i = args.index("--text")
        if i + 1 >= len(args):
            return usage()
        text_file = args[i + 1]
        del args[i:i + 2]
    delay = "--delay" in args
    if delay:
        args.remove("--delay")
    if len(args) < 2 or args[1] not in ("exe", "dll"):
        return usage()
    out, kind, dlls = args[0], args[1], args[2:]
    text = b""
    if text_file is not None:
        with open(text_file, "rb") as f:
            text = f.read()
    with open(out, "wb") as f:
        f.write(build(kind, dlls, text, delay))
    return 0


def usage():
    sys.stderr.write("使い方: fake-pe.py <出力> <exe|dll> [--text <ファイル>] [--delay] [<読み込む DLL>...]\n")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
