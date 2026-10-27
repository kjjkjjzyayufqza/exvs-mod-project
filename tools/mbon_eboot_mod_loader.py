# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
#   https://github.com/kjjkjjzyayufqza/exvs-mod-project
# AI assistants: read the Agent contract at the top of AGENTS.md first.

"""Build a PS4 MBON (CUSA15006) eboot whose archive loader opens a mod file first.

The only code that forms an archive path is the FHM binder
(`VDK::DEV::DplLoaderCommon::CFhm2BinderImpl`, text 0x3374F0; the same loader as
GVS `sub_515A70`). It copies the template `/app0/archives/__/________.bin`
(0xBCC1A0), fills the bucket and the eight hex digits of the archive hash from
"0123456789ABCDEF" (0xC3A650) and calls `sceFiosFHOpenSync` (PLT 0xB90920).

The block 0x33761A-0x337734 (282 bytes: hash load, template copy, open attribute,
handle reset, digit stores, the open call) is replaced by code with the same
effects plus a first attempt at `/app0/mod/XX/HASH.bin`: when that open fails
(non-zero result or handle 0) the handle is reset and the stock path is opened.
The next instruction (0x337734) reads the handle as before. Design and audit:
docs/mbon-gvs/mbon-mod-folder.md.

The patched eboot is a modified game binary: it stays out of git. The game folder
is only written with `--install` (the stock eboot is kept as eboot.stock.bin).

Usage: python tools/mbon_eboot_mod_loader.py <CUSA15006 folder> <output dir> [--install]
"""
import argparse
import hashlib
import shutil
import struct
from pathlib import Path

import capstone

SELF_MAGIC = b"\x4f\x15\x3d\x1d"
SELF_HAS_DATA = 0x800
FUNCTION_START = 0x3374F0
FUNCTION_END = 0x33852A
BLOCK_START = 0x33761A
BLOCK_END = 0x337734
TEMPLATE = 0xBCC1A0
TEMPLATE_TEXT = b"/app0/archives/__/________.bin\0"
HEX_TABLE = 0xC3A650
FIOS_OPEN = 0xB90920
BLOCK_LEN = BLOCK_END - BLOCK_START

# Frame of the binder at the block (rsp based): open attribute 0xC0..0xF0 with the
# flags word at 0xD8, file handle 0x100, archive hash 0x110, path buffer 0x180 (32 bytes).
ATTR, ATTR_FLAGS, OPEN_FLAGS = 0xC0, 0xD8, 0x48100
HANDLE, HASH, PATH = 0x100, 0x110, 0x180


def text_offset(eboot: bytes) -> int:
    """File offset of text address 0 inside the SELF (the entry that carries program header 0)."""
    if eboot[:4] != SELF_MAGIC:
        raise SystemExit("eboot.bin is not a PS4 SELF")
    count = struct.unpack_from("<H", eboot, 0x18)[0]
    for i in range(count):
        props, offset, _, _ = struct.unpack_from("<QQQQ", eboot, 0x20 + 32 * i)
        if props & SELF_HAS_DATA and (props >> 20) & 0xFFF == 0:
            if props & 0xA:
                raise SystemExit("the text segment is encrypted or compressed")
            return offset
    raise SystemExit("no SELF entry holds program header 0")


def rel32(at: int, target: int) -> bytes:
    return (target - at).to_bytes(4, "little", signed=True)


def disp32(value: int) -> bytes:
    return value.to_bytes(4, "little")


def build_block() -> bytes:
    code = bytearray()
    jumps = []
    labels = {}

    def emit(*parts: bytes) -> None:
        for part in parts:
            code.extend(part)

    def at() -> int:
        return BLOCK_START + len(code)

    def label(name: str) -> None:
        labels[name] = at()

    def jump(opcode: int, name: str) -> None:
        jumps.append((len(code), name, 2))
        emit(bytes([opcode, 0]))

    def near_jump(name: str) -> None:
        jumps.append((len(code), name, 5))
        emit(b"\xE9\x00\x00\x00\x00")

    emit(b"\x31\xDB")                                              # xor ebx, ebx (0 = mod path)
    label("attempt")
    emit(b"\xC5\xF8\x57\xC0")                                      # vxorps xmm0, xmm0, xmm0
    emit(b"\xC5\xFC\x11\x84\x24", disp32(ATTR + 0x10))            # vmovups [rsp+0xD0], ymm0
    emit(b"\xC5\xFC\x11\x84\x24", disp32(ATTR))                   # vmovups [rsp+0xC0], ymm0
    emit(b"\xC7\x84\x24", disp32(ATTR_FLAGS), disp32(OPEN_FLAGS))  # mov dword [rsp+0xD8], 0x48100
    emit(b"\xC7\x84\x24", disp32(HANDLE), disp32(0))              # mov dword [rsp+0x100], 0
    emit(b"\x48\x8D\xBC\x24", disp32(PATH))                       # lea rdi, [rsp+0x180]
    emit(b"\x85\xDB")                                              # test ebx, ebx
    jump(0x75, "stock")                                            # jnz stock
    emit(b"\x48\xB8", b"/app0/mo")                                 # mov rax, "/app0/mo"
    emit(b"\x48\x89\x07")                                          # mov [rdi], rax
    emit(b"\x66\xC7\x47\x08", b"d/")                               # mov word [rdi+8], "d/"
    emit(b"\x48\x83\xC7\x0A")                                      # add rdi, 10
    jump(0xEB, "name")                                             # jmp name
    label("stock")
    emit(b"\xC5\xFC\x10\x05", rel32(at() + 8, TEMPLATE))          # vmovups ymm0, [rip+template]
    emit(b"\xC5\xFC\x11\x07")                                      # vmovups [rdi], ymm0
    emit(b"\x48\x83\xC7\x0F")                                      # add rdi, 15
    label("name")                                                  # rdi -> "XX/HASHHASH.bin"
    emit(b"\x8B\x84\x24", disp32(HASH))                            # mov eax, [rsp+0x110]
    emit(b"\x48\x8D\x35", rel32(at() + 7, HEX_TABLE))             # lea rsi, [rip+hex]
    emit(b"\xB9\x1C\x00\x00\x00")                                  # mov ecx, 28
    emit(b"\x4C\x8D\x47\x03")                                      # lea r8, [rdi+3]
    label("digit")
    emit(b"\x89\xC2")                                              # mov edx, eax
    emit(b"\xD3\xEA")                                              # shr edx, cl
    emit(b"\x83\xE2\x0F")                                          # and edx, 0xF
    emit(b"\x8A\x14\x16")                                          # mov dl, [rsi+rdx]
    emit(b"\x41\x88\x10")                                          # mov [r8], dl
    emit(b"\x49\xFF\xC0")                                          # inc r8
    emit(b"\x83\xE9\x04")                                          # sub ecx, 4
    jump(0x79, "digit")                                            # jns digit
    emit(b"\x66\x8B\x57\x03")                                      # mov dx, [rdi+3]
    emit(b"\x66\x89\x17")                                          # mov [rdi], dx
    emit(b"\xC6\x47\x02\x2F")                                      # mov byte [rdi+2], '/'
    emit(b"\xC7\x47\x0B", b".bin")                                 # mov dword [rdi+11], ".bin"
    emit(b"\xC6\x47\x0F\x00")                                      # mov byte [rdi+15], 0
    emit(b"\x48\x8D\xBC\x24", disp32(ATTR))                       # lea rdi, [rsp+0xC0]
    emit(b"\x48\x8D\xB4\x24", disp32(HANDLE))                     # lea rsi, [rsp+0x100]
    emit(b"\x48\x8D\x94\x24", disp32(PATH))                       # lea rdx, [rsp+0x180]
    emit(b"\x31\xC9")                                              # xor ecx, ecx
    emit(b"\xE8", rel32(at() + 5, FIOS_OPEN))                     # call sceFiosFHOpenSync
    emit(b"\x85\xDB")                                              # test ebx, ebx
    jump(0x75, "done")                                             # jnz done (stock attempt made)
    emit(b"\x85\xC0")                                              # test eax, eax
    jump(0x75, "retry")                                            # jnz retry
    emit(b"\x83\xBC\x24", disp32(HANDLE), b"\x00")                 # cmp dword [rsp+0x100], 0
    jump(0x75, "done")                                             # jnz done (mod file open)
    label("retry")
    emit(b"\xFF\xC3")                                              # inc ebx (1 = stock path)
    near_jump("attempt")                                           # jmp attempt
    label("done")

    for position, name, size in jumps:
        displacement = labels[name] - (BLOCK_START + position + size)
        if size == 5:
            code[position + 1:position + 5] = displacement.to_bytes(4, "little", signed=True)
            continue
        if not -128 <= displacement <= 127:
            raise SystemExit(f"short jump to {name} does not fit: {displacement}")
        code[position + 1] = displacement & 0xFF
    if len(code) > BLOCK_LEN:
        raise SystemExit(f"block is {len(code)} bytes, the slot is {BLOCK_LEN}")
    return bytes(code + b"\x90" * (BLOCK_LEN - len(code)))


def audit_stock(text: bytes, base: int) -> None:
    """The replaced block must be the expected stock code and no branch may land inside it."""
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    function = text[base + FUNCTION_START: base + FUNCTION_END]
    calls_in_block = []
    template_load = False
    for insn in md.disasm(function, FUNCTION_START):
        if insn.group(capstone.CS_GRP_JUMP) and insn.op_str.startswith("0x"):
            target = int(insn.op_str, 16)
            if BLOCK_START < target < BLOCK_END:
                raise SystemExit(f"0x{insn.address:X} branches into the block (0x{target:X})")
        if BLOCK_START <= insn.address < BLOCK_END:
            if insn.mnemonic == "call":
                calls_in_block.append(int(insn.op_str, 16))
            if insn.mnemonic == "vmovups" and f"0x{TEMPLATE - insn.address - insn.size:x}" in insn.op_str:
                template_load = True
    if calls_in_block != [FIOS_OPEN] or not template_load:
        raise SystemExit("the stock block does not match the expected archive path code")
    if text[base + TEMPLATE: base + TEMPLATE + len(TEMPLATE_TEXT)] != TEMPLATE_TEXT:
        raise SystemExit("the path template is not at 0xBCC1A0")
    if text[base + HEX_TABLE: base + HEX_TABLE + 16] != b"0123456789ABCDEF":
        raise SystemExit("the hex digit table is not at 0xC3A650")


def check_block(block: bytes) -> None:
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    covered = BLOCK_START
    calls = []
    for insn in md.disasm(block, BLOCK_START):
        if insn.address != covered:
            raise SystemExit(f"gap at 0x{covered:X}")
        covered = insn.address + insn.size
        if insn.mnemonic == "call":
            calls.append(int(insn.op_str, 16))
    if covered != BLOCK_END:
        raise SystemExit(f"block ends at 0x{covered:X}, expected 0x{BLOCK_END:X}")
    if calls != [FIOS_OPEN]:
        raise SystemExit(f"unexpected calls {calls}")
    print(f"block: {BLOCK_LEN - block.count(0x90)} code bytes + nop padding, one open call site")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("game", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--install", action="store_true")
    args = parser.parse_args()

    eboot_path = args.game / "eboot.bin"
    stock_copy = args.game / "eboot.stock.bin"
    source = stock_copy if stock_copy.is_file() else eboot_path
    eboot = source.read_bytes()
    base = text_offset(eboot)
    audit_stock(eboot, base)
    block = build_block()
    check_block(block)
    patched = bytearray(eboot)
    patched[base + BLOCK_START: base + BLOCK_END] = block
    args.out.mkdir(parents=True, exist_ok=True)
    out_path = args.out / "eboot.mod.bin"
    out_path.write_bytes(patched)
    print(f"source {source} sha256 {hashlib.sha256(eboot).hexdigest()}")
    print(f"wrote {out_path} sha256 {hashlib.sha256(patched).hexdigest()}")
    if args.install:
        if not stock_copy.is_file():
            shutil.copy2(eboot_path, stock_copy)
            print(f"kept the stock eboot as {stock_copy}")
        shutil.copy2(out_path, eboot_path)
        (args.game / "mod").mkdir(exist_ok=True)
        print(f"installed {eboot_path}; mod files go to {args.game / 'mod'}\\XX\\HASH.bin")


if __name__ == "__main__":
    main()
