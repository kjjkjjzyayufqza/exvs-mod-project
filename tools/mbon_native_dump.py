"""Name and dump the C++ classes of an Itanium-ABI game binary (MBON PS4 eboot) from its RTTI.

Run headless on a COPY of the IDB (the run renames symbols and IDA saves on exit). PowerShell,
Windows paths:

    idat -A -L<log> "-S<repo>\\tools\\mbon_native_dump.py <out dir> [--namespace GAM]
        [--no-decompile] [--no-callees] [--limit N]" <copy>.i64

Pass 1 (always) finds every typeinfo and vtable from 8-byte data pointers, reads the base
classes (__si_class_type_info: one base, __vmi_class_type_info: base list) and names in the IDB,
with standard Itanium symbols so IDA and Hex-Rays print demangled C++ names:

* typeinfo `_ZTI<type>`, typeinfo name `_ZTS<type>`, primary vtable `_ZTV<type>`;
* every unnamed (`sub_`) virtual slot function `_ZN<type>vf<slot>Ev`, owned by the class that
  is an ancestor of every class whose vtable holds it (base classes first, so an inherited
  slot keeps its base-class name); functions shared by unrelated classes stay unnamed;
* every unnamed function that writes a class's vtable address point
  `_ZN<type>vptr_write<k>Ev` (constructors and destructors).

Pass 2 decompiles, for every class of the namespace, the functions it owns, plus (unless
--no-callees) the unnamed functions they call directly, and writes:

* `<out>/classes/<family>/<class>.cpp`: bases, vtables, slot table, owned function listings;
* `<out>/callees/<0xADDRESS block>.cpp`: the directly called helper functions;
* `<out>/index.json` and `<out>/function_index.tsv`: names, addresses, slots, bases, files
  and line numbers only (no code); `<out>/README.md`: how to search the dump.

The listings are publisher code: keep `<out>` out of git (ACCEPTABLE_USE.md). The index
files hold metadata only.
"""
import json
import os
import re
import struct
import time
import traceback
import zlib
from collections import Counter, defaultdict

import idaapi
import idautils
import idc
import ida_bytes
import ida_funcs
import ida_hexrays
import ida_name
import ida_nalt
import ida_segment

TYPE_NAME = re.compile(r"^(?:N[A-Za-z0-9_]+E|\d+[A-Za-z_][A-Za-z0-9_]*)$")
DECL_COMMENT = re.compile(r"\s*// (?:[a-z0-9_]+|\[[^\]]*\](?: \[[^\]]*\])?)(?: BYREF)?$")
MAX_SLOTS = 600
MAX_OFFSET_TO_TOP = 0x10000
SMALL_VPTR = 0x100
CALLEE_BLOCK = 0x10000
PROGRESS_EVERY = 500
FAMILY_PREFIXES = ("CUnitManipulator", "CCmdAction", "CMessage", "CInstanceHandle", "CPartFileHolder",
                   "CUnitTask", "CProjectile", "CBullet", "CArms", "CEffect", "CCamera", "CMotion")


class Options:
    def __init__(self, argv):
        if not argv:
            raise ValueError("usage: mbon_native_dump.py <out dir> [--namespace NS] [--no-decompile] "
                             "[--no-callees] [--limit N]")
        self.out = argv[0]
        self.namespace = "GAM"
        self.decompile = True
        self.callees = True
        self.limit = None
        i = 1
        while i < len(argv):
            arg = argv[i]
            if arg == "--namespace":
                self.namespace = argv[i + 1]
                i += 2
            elif arg == "--no-decompile":
                self.decompile = False
                i += 1
            elif arg == "--no-callees":
                self.callees = False
                i += 1
            elif arg == "--limit":
                self.limit = int(argv[i + 1])
                i += 2
            else:
                raise ValueError(f"unknown argument {arg}")


def log(text):
    print(f"[mbon_native_dump] {text}")


def is_auto_name(name):
    return name.startswith("sub_")


def pretty(ea):
    """Short demangled name of a function (`GAM::CFoo::vf12`), `j_` kept for IDA thunks."""
    name = idc.get_func_name(ea) or f"0x{ea:X}"
    prefix, core = ("j_", name[2:]) if name.startswith("j__Z") else ("", name)
    core = re.sub(r"_\d+$", "", core) if prefix else core
    text = idc.demangle_name(core, idc.get_inf_attr(idc.INF_SHORT_DN))
    return prefix + text.split("(")[0] if text else name


def type_display(type_name):
    text = idc.demangle_name("_ZTS" + type_name, idc.get_inf_attr(idc.INF_SHORT_DN))
    if not text:
        return type_name
    return text.replace("typeinfo name for ", "").replace("`typeinfo name for'", "").strip()


def member_mangled(type_name, member):
    inner = type_name[1:-1] if type_name.startswith("N") and type_name.endswith("E") else type_name
    return f"_ZN{inner}{len(member)}{member}Ev"


def set_name(ea, name):
    return bool(ida_name.set_name(ea, name, ida_name.SN_NOWARN | ida_name.SN_NOCHECK))


def data_qwords():
    """{address: value} of every 8-byte aligned qword of the DATA-class segments. The PS4 loader's
    SCE_DYNLIBDATA segment holds the relocation table, whose addends also point at type names."""
    qwords = {}
    for seg_ea in idautils.Segments():
        seg = ida_segment.getseg(seg_ea)
        if ida_segment.get_segm_class(seg) != "DATA" or "DYNLIB" in ida_segment.get_segm_name(seg):
            continue
        start = seg.start_ea + (-seg.start_ea) % 8
        size = seg.end_ea - start
        if size < 8:
            continue
        data = ida_bytes.get_bytes(start, size)
        if not data:
            continue
        count = len(data) // 8
        for index, value in enumerate(struct.unpack_from(f"<{count}Q", data)):
            qwords[start + 8 * index] = value
    return qwords


def c_string(ea, limit=512):
    data = ida_bytes.get_bytes(ea, limit)
    if not data:
        return None
    end = data.find(b"\0")
    if end <= 0:
        return None
    try:
        return data[:end].decode("ascii")
    except UnicodeDecodeError:
        return None


def type_name_strings(qwords):
    """Type-name strings: IDA's string list plus the C string read at every pointer that sits
    where a typeinfo's name field would (the qword before it is a small unapplied vptr
    relocation); IDA does not define every type name as a string."""
    strings = idautils.Strings(False)
    strings.setup(strtypes=[ida_nalt.STRTYPE_C], minlen=2, only_7bit=True, ignore_instructions=True,
                  display_only_existing_strings=False)
    found = {item.ea: str(item) for item in strings if TYPE_NAME.match(str(item))}
    for addr, value in qwords.items():
        if value in found or qwords.get(addr - 8, 1 << 32) >= SMALL_VPTR or not idc.is_loaded(value):
            continue
        text = c_string(value)
        if text and TYPE_NAME.match(text):
            found[value] = text
    return found


def is_func_start(ea):
    func = ida_funcs.get_func(ea)
    return func is not None and func.start_ea == ea


def is_code(ea):
    return ida_bytes.is_code(ida_bytes.get_full_flags(ea))


def make_function_start(ea):
    """Make ea a function start; IDA merges small adjacent virtual functions into one."""
    func = ida_funcs.get_func(ea)
    if func is not None and func.start_ea == ea:
        return True
    if func is None:
        return bool(ida_funcs.add_func(ea))
    container = func.start_ea
    ida_funcs.del_func(container)
    made = ida_funcs.add_func(ea)
    ida_funcs.add_func(container)
    return bool(made)


class Model:
    def __init__(self):
        self.typeinfo = {}                 # ea -> {"name", "kind", "bases": [ea]}
        self.vtables = defaultdict(list)   # typeinfo ea -> [{"ea", "point", "offsetToTop", "slots"}]
        self._ancestors = {}

    def scan(self):
        qwords = data_qwords()
        log(f"data qwords: {len(qwords)}")
        strings = type_name_strings(qwords)
        log(f"type-name strings: {len(strings)}")
        # A typeinfo is {vptr, name, ...}. Its vptr is an unapplied symbol relocation to a
        # __cxxabiv1 vtable (raw value 0 or an addend), so the kind comes from the layout.
        known = {addr - 8: strings[value] for addr, value in qwords.items() if value in strings}
        if not known:
            raise RuntimeError("no typeinfo name pointer found in the DATA segments")
        self.classify(known, qwords)
        split = self.find_vtables(qwords)
        log(f"typeinfo: {len(self.typeinfo)} (kinds {Counter(i['kind'] for i in self.typeinfo.values())}), "
            f"classes with vtables: {len(self.vtables)}, functions split for slots: {split}")

    def classify(self, known, qwords):
        for ti, name in known.items():
            packed = qwords.get(ti + 16, 0)
            if packed in known:
                kind, bases = "si", [packed]
            elif (packed & 0xFFFFFFFF) < 0x10 and 1 <= (packed >> 32) <= 64 and qwords.get(ti + 24) in known:
                kind = "vmi"
                bases = [qwords.get(ti + 24 + 16 * k) for k in range(packed >> 32)]
            else:
                kind, bases = "class", []
            self.typeinfo[ti] = {"name": name, "kind": kind, "bases": [b for b in bases if b in known]}

    def find_vtables(self, qwords):
        pending = set()
        for addr, value in qwords.items():
            if value not in self.typeinfo:
                continue
            top = qwords.get(addr - 8)
            if top is None:
                continue
            signed = top - (1 << 64) if top >= (1 << 63) else top
            if signed > 0 or -signed > MAX_OFFSET_TO_TOP:
                continue
            point = addr + 8
            slots = []
            for i in range(MAX_SLOTS):
                target = qwords.get(point + 8 * i)
                if target is None or target in self.typeinfo or not is_code(target):
                    break
                slots.append(target)
            if slots:
                pending.update(s for s in slots if not is_func_start(s))
                self.vtables[value].append({"ea": addr - 8, "point": point, "offsetToTop": signed, "slots": slots})
        split = sum(1 for ea in sorted(pending) if make_function_start(ea))
        idaapi.auto_wait()
        missing = [ea for ea in pending if not is_func_start(ea)]
        if missing:
            log(f"slot targets still inside other functions: {len(missing)} (first 0x{missing[0]:X})")
        for groups in self.vtables.values():
            groups.sort(key=lambda v: (v["offsetToTop"] != 0, v["ea"]))
        return split

    def ancestors(self, ti):
        if ti not in self._ancestors:
            self._ancestors[ti] = set()
            found = set()
            for base in self.typeinfo[ti]["bases"]:
                found.add(base)
                found |= self.ancestors(base)
            self._ancestors[ti] = found
        return self._ancestors[ti]

    def base_first(self):
        return sorted(self.typeinfo, key=lambda ti: (len(self.ancestors(ti)), ti))


class Namer:
    def __init__(self, model):
        self.model = model
        self.owner = {}                        # function ea -> (typeinfo ea, slot)
        self.users = defaultdict(set)          # function ea -> typeinfo eas whose vtables hold it
        self.vptr_writers = defaultdict(list)  # typeinfo ea -> function eas
        self.shared = {}                       # function ea -> (common ancestor ea or None, slot, users)
        self.vptr_written_by = set()           # (typeinfo ea, function ea): function writes that vtable
        self.renamed = Counter()

    def run(self):
        model = self.model
        for ti, info in model.typeinfo.items():
            set_name(ti, "_ZTI" + info["name"])
            set_name(ida_bytes.get_qword(ti + 8), "_ZTS" + info["name"])
            for vt in model.vtables.get(ti, []):
                for fn in vt["slots"]:
                    self.users[fn].add(ti)
            groups = model.vtables.get(ti, [])
            if groups and groups[0]["offsetToTop"] == 0:
                set_name(groups[0]["ea"], "_ZTV" + info["name"])
        for ti in model.base_first():
            groups = model.vtables.get(ti, [])
            if not groups:
                continue
            for slot, fn in enumerate(groups[0]["slots"]):
                if fn in self.owner:
                    continue
                if all(u == ti or ti in model.ancestors(u) for u in self.users[fn]):
                    self.owner[fn] = (ti, slot)
                    if is_auto_name(idc.get_func_name(fn)) and \
                            set_name(fn, member_mangled(model.typeinfo[ti]["name"], f"vf{slot}")):
                        self.renamed["slot"] += 1
        self.name_shared()
        written = defaultdict(set)   # function ea -> classes whose vtable address point it writes
        for ti, groups in model.vtables.items():
            for vt in groups:
                for ref in idautils.XrefsTo(vt["point"], 0):
                    func = ida_funcs.get_func(ref.frm)
                    if func is not None:
                        written[func.start_ea].add(ti)
        # A constructor also writes its bases' (and inlined members') vtables: it belongs to the
        # most derived class it writes.
        for fn, classes in written.items():
            if fn in self.owner or fn in self.shared:
                continue
            owner = max(classes, key=lambda t: (len(model.ancestors(t)), t))
            self.vptr_writers[owner].append(fn)
            self.vptr_written_by.update({(ti, fn) for ti in classes})
        for ti, fns in self.vptr_writers.items():
            for k, fn in enumerate(sorted(fns)):
                if is_auto_name(idc.get_func_name(fn)) and \
                        set_name(fn, member_mangled(model.typeinfo[ti]["name"], f"vptr_write{k}")):
                    self.renamed["vptr_write"] += 1
        log(f"renamed: {dict(self.renamed)}")

    def name_shared(self):
        """A slot function held by classes none of which is an ancestor of the others: it belongs
        to their deepest common ancestor (an implementation shared by several subclasses), or to
        no class when the users have no common ancestor."""
        model = self.model
        for fn, users in self.users.items():
            if fn in self.owner:
                continue
            common = None
            for user in users:
                line = {user} | model.ancestors(user)
                common = line if common is None else common & line
            lca = max(common, key=lambda t: (len(model.ancestors(t)), t)) if common else None
            slot = None
            for user in sorted(users):
                groups = model.vtables.get(user, [])
                if groups and fn in groups[0]["slots"]:
                    slot = groups[0]["slots"].index(fn)
                    break
            self.shared[fn] = (lca, slot, sorted(users))
            if lca is not None and slot is not None and is_auto_name(idc.get_func_name(fn)) and \
                    set_name(fn, member_mangled(model.typeinfo[lca]["name"], f"vf{slot}_shared")):
                self.renamed["shared"] += 1


def family_of(display):
    leaf = display.split("::", 1)[1] if "::" in display else display
    for prefix in FAMILY_PREFIXES:
        if leaf.startswith(prefix):
            return prefix
    return "misc"


def file_stem(display):
    stem = re.sub(r"[^A-Za-z0-9_]+", "_", display.replace("::", "__")).strip("_")
    if len(stem) > 120:
        stem = stem[:100] + f"_{zlib.crc32(display.encode()):08x}"
    return stem


def compact(text):
    """Drop the register / stack-slot comments of the local declarations (`// rdx`,
    `// [rsp+20h] [rbp-68h] BYREF`); the code itself is unchanged."""
    out, state = [], "header"
    for line in text.split("\n"):
        if state == "header" and line.strip() == "{":
            state = "declarations"
        elif state == "declarations":
            if line.strip():
                line = DECL_COMMENT.sub("", line)
            else:
                state = "body"
        out.append(line)
    return "\n".join(out)


def decompile(ea):
    try:
        return compact(str(ida_hexrays.decompile(ea)))
    except ida_hexrays.DecompilationFailure as error:
        return f"// 0x{ea:X}: decompilation failed: {error}\n"


def direct_callees(ea):
    out = set()
    for item in idautils.FuncItems(ea):
        for ref in idautils.CodeRefsFrom(item, False):
            if ref != ea and is_func_start(ref):
                out.add(ref)
    return out


class Dumper:
    def __init__(self, model, namer, options):
        self.model = model
        self.namer = namer
        self.options = options
        self.functions = []   # (ea, name, class, file, line)
        self.classes = []
        self.owned_by = defaultdict(set)
        self.unowned = []
        for fn, (ti, _) in namer.owner.items():
            self.owned_by[ti].add(fn)
        for fn, (lca, _, _) in namer.shared.items():
            if lca is None:
                self.unowned.append(fn)
            else:
                self.owned_by[lca].add(fn)
        for ti, fns in namer.vptr_writers.items():
            self.owned_by[ti].update(fns)
        self.writers_of = defaultdict(list)
        for ti, fn in sorted(namer.vptr_written_by):
            self.writers_of[ti].append(fn)

    def owner_label(self, fn):
        if fn in self.namer.owner:
            return self.display(self.namer.owner[fn][0])
        lca = self.namer.shared.get(fn, (None,))[0]
        return f"{self.display(lca)} (shared)" if lca is not None else "(no common class)"

    def in_namespace(self, name):
        return name.startswith(f"N{len(self.options.namespace)}{self.options.namespace}")

    def display(self, ti):
        return type_display(self.model.typeinfo[ti]["name"])

    def class_entry(self, ti):
        """(index entry, full slot tables for the listing header, owned function eas). The index
        keeps only the slots this class implements; the header lists every slot."""
        info = self.model.typeinfo[ti]
        display = self.display(ti)
        vtables, tables = [], []
        for vt in self.model.vtables.get(ti, []):
            rows = [(slot, fn, pretty(fn), self.owner_label(fn)) for slot, fn in enumerate(vt["slots"])]
            tables.append((vt, rows))
            vtables.append({"ea": f"0x{vt['ea']:X}", "addressPoint": f"0x{vt['point']:X}",
                            "offsetToTop": vt["offsetToTop"], "slotCount": len(rows),
                            "ownSlots": [{"slot": slot, "ea": f"0x{fn:X}", "name": name}
                                         for slot, fn, name, owner in rows if owner.split(" (")[0] == display]})
        owned = sorted(self.owned_by.get(ti, ()))
        writers = [f"0x{fn:X} {pretty(fn)}" for fn in self.writers_of.get(ti, [])]
        entry = {"class": display, "typeName": info["name"], "typeinfo": f"0x{ti:X}", "kind": info["kind"],
                 "bases": [self.display(b) for b in info["bases"]], "vtables": vtables,
                 "vptrWrittenBy": writers, "owned": [f"0x{fn:X}" for fn in owned]}
        return entry, tables, owned

    def run(self):
        os.makedirs(self.options.out, exist_ok=True)
        selected = {ti for ti in self.model.typeinfo if self.in_namespace(self.model.typeinfo[ti]["name"])}
        for ti in list(selected):
            selected |= self.model.ancestors(ti)
        targets = [ti for ti in self.model.base_first() if ti in selected]
        if self.options.limit is not None:
            targets = targets[:self.options.limit]
        log(f"classes in namespace {self.options.namespace} and their ancestors: {len(targets)}")
        callees, owned_all = set(), set()
        started, done = time.time(), 0
        for ti in targets:
            entry, tables, owned = self.class_entry(ti)
            owned_all.update(owned)
            entry["file"] = f"classes/{family_of(entry['class'])}/{file_stem(entry['class'])}.cpp"
            self.classes.append(entry)
            if not self.options.decompile:
                continue
            for fn in owned:
                if self.options.callees:
                    callees.update(c for c in direct_callees(fn) if is_auto_name(idc.get_func_name(c)))
            done += self.write_listing(entry["file"], self.header(entry, tables), owned, entry["class"])
            if done and done % PROGRESS_EVERY < len(owned):
                log(f"decompiled {done} owned functions in {time.time() - started:.0f} s")
        if self.options.decompile:
            used = sorted(fn for fn in self.unowned
                          if any(self.in_namespace(self.model.typeinfo[u]["name"]) for u in self.namer.shared[fn][2]))
            self.write_listing("shared/unowned.cpp", "// Slot functions of classes with no common ancestor.\n\n",
                               used, None)
            owned_all.update(used)
            if self.options.callees:
                self.dump_callees(sorted(callees - owned_all))
        self.write_index()

    def write_listing(self, relative, header, eas, owner):
        path = os.path.join(self.options.out, relative)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        line = header.count("\n") + 1
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(header)
            for fn in eas:
                banner = f"// ===== 0x{fn:X} {pretty(fn)}\n"
                text = decompile(fn).rstrip("\n") + "\n\n"
                handle.write(banner + text)
                self.functions.append((fn, pretty(fn), owner, relative, line))
                line += banner.count("\n") + text.count("\n")
        return len(eas)

    def header(self, entry, tables):
        lines = [f"// {entry['class']}  (typeinfo {entry['typeinfo']}, {entry['kind']})"]
        if entry["bases"]:
            lines.append("// bases: " + ", ".join(entry["bases"]))
        for vt, rows in tables:
            lines.append(f"// vtable 0x{vt['ea']:X} address point 0x{vt['point']:X} offset-to-top "
                         f"{vt['offsetToTop']} slots {len(rows)}")
            for slot, fn, name, owner in rows:
                mark = f"  [{owner}]" if owner != entry["class"] else ""
                lines.append(f"//   [{slot:3d}] 0x{fn:X} {name}{mark}")
        if entry["vptrWrittenBy"]:
            lines.append("// vtable written by (constructors / destructors): " + ", ".join(entry["vptrWrittenBy"]))
        lines.append("// Decompiled with Hex-Rays from the MBON eboot. Publisher code: keep out of git.")
        return "\n".join(lines) + "\n\n"

    def dump_callees(self, eas):
        log(f"direct callees to decompile: {len(eas)}")
        blocks = defaultdict(list)
        for ea in eas:
            blocks[ea - ea % CALLEE_BLOCK].append(ea)
        for block, members in sorted(blocks.items()):
            self.write_listing(f"callees/0x{block:X}.cpp", "", members, None)

    def write_index(self):
        out = self.options.out
        index = {"tool": "tools/mbon_native_dump.py", "namespace": self.options.namespace,
                 "binary": idaapi.get_input_file_path(), "renamed": dict(self.namer.renamed),
                 "classes": self.classes}
        with open(os.path.join(out, "index.json"), "w", encoding="utf-8", newline="\n") as handle:
            json.dump(index, handle, indent=1)
        with open(os.path.join(out, "function_index.tsv"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write("ea\tname\tclass\tfile\tline\n")
            for fn, name, owner, relative, line in sorted(self.functions):
                handle.write(f"0x{fn:X}\t{name}\t{owner or ''}\t{relative}\t{line}\n")
        families = Counter(c["file"].split("/")[1] for c in self.classes)
        with open(os.path.join(out, "README.md"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write(README.format(namespace=self.options.namespace, classes=len(self.classes),
                                       functions=len(self.functions),
                                       families="\n".join(f"| `{k}` | {v} |" for k, v in families.most_common())))
        log(f"index: {len(self.classes)} classes, {len(self.functions)} functions")


README = """# MBON native class dump ({namespace})

Generated by `tools/mbon_native_dump.py` (Hex-Rays, MBON PS4 eboot). Publisher code: local only.

* {classes} classes, {functions} decompiled functions.
* `index.json`: per class the typeinfo, bases, vtables (slot count and the slots the class itself
  implements), the functions that write its vtable, the owned functions and the listing file.
  The full slot table (every slot with its owner class) is the header of the class listing.
* `function_index.tsv`: address, name, owner class, file, line of every listed function.
* `classes/<family>/<class>.cpp`: class header (bases, vtable slot table with the owner class of
  every slot) + owned functions. Slot functions are named `Class::vf<slot>`, an implementation
  shared by several subclasses `CommonBase::vf<slot>_shared`, constructors / destructors
  `Class::vptr_write<k>`. Classes of other namespaces appear when a {namespace} class derives
  from them.
* `shared/unowned.cpp`: slot functions of classes with no common ancestor.
* `callees/0x<block>.cpp`: unnamed helpers called directly by the class methods.

Find a class: `rg -n "CUnitManipulatorMineThrow" function_index.tsv` or open its file from `index.json`.

| family | classes |
|---|---|
{families}
"""


def main():
    options = Options(idc.ARGV[1:])
    idaapi.auto_wait()
    if options.decompile and not ida_hexrays.init_hexrays_plugin():
        raise RuntimeError("Hex-Rays decompiler is not available")
    model = Model()
    model.scan()
    namer = Namer(model)
    namer.run()
    Dumper(model, namer, options).run()


try:
    main()
except Exception:
    log("FAILED\n" + traceback.format_exc())
    idc.qexit(1)
idc.qexit(0)
