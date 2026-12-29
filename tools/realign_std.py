# -*- coding: utf-8 -*-
"""把 mod.wasm 里的 crate 符号哈希对齐到客户端自带 std 成员的哈希。

背景：客户端只接受“env 导入全部由自带 std 成员导出”的 mod。build-std 会在本地
重新编译 std，crate disambiguator（mangled name 里的 Cs<hash>）受构建环境影响，
与发布方构建 std 时不同，于是同义符号名字不匹配，mod 在 iOS 端被拒绝加载：
  libxxx.so: imports env._RNvNtCs<hash>_5alloc..., which no earlier member has

做法：按“去掉哈希后的符号名”在 std 导出集合里找到唯一对应项，改写哈希段，
再用 std 导出集合闭环校验（等价于客户端与 tools/verify_mod.py 的检查）。

用法: python tools/realign_std.py <in.hmod> <out.hmod> [--std <std.wasm>]
"""
import argparse
import hashlib
import os
import re
import shutil
import zipfile

DEFAULT_STD = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    '..', 'nclr-repo', 'ios', 'wasm-std', 'horizon-wasm-std-1.99.1.wasm')

IGNORED = {"memory", "__indirect_function_table", "__stack_pointer",
           "__memory_base", "__table_base"}
HASH = re.compile(r'Cs[0-9A-Za-z]{9,12}')
TOKEN = re.compile(rb'Cs[0-9A-Za-z]{9,12}')


def uleb(data, pos):
    value = shift = 0
    while True:
        byte = data[pos]
        pos += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if not byte & 0x80:
            return value, pos


def sections(data):
    pos = 8
    while pos < len(data):
        sid = data[pos]
        pos += 1
        size, pos = uleb(data, pos)
        end = pos + size
        yield sid, data[pos:end]
        pos = end


def limits(data, pos):
    flags, pos = uleb(data, pos)
    _, pos = uleb(data, pos)
    if flags & 1:
        _, pos = uleb(data, pos)
    return pos


def imports(data):
    out = []
    for sid, payload in sections(data):
        if sid != 2:
            continue
        count, pos = uleb(payload, 0)
        for _ in range(count):
            n, pos = uleb(payload, pos)
            module = payload[pos:pos + n].decode()
            pos += n
            n, pos = uleb(payload, pos)
            field = payload[pos:pos + n].decode()
            pos += n
            kind = payload[pos]
            pos += 1
            if kind == 0:
                _, pos = uleb(payload, pos)
            elif kind == 1:
                pos += 1
                pos = limits(payload, pos)
            elif kind == 2:
                pos = limits(payload, pos)
            elif kind == 3:
                pos += 2
            out.append((module, field))
    return out


def exports(data):
    names = set()
    for sid, payload in sections(data):
        if sid != 7:
            continue
        count, pos = uleb(payload, 0)
        for _ in range(count):
            n, pos = uleb(payload, pos)
            names.add(payload[pos:pos + n].decode())
            pos += n + 1
            _, pos = uleb(payload, pos)
    return names


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--std", default=os.path.normpath(DEFAULT_STD))
    args = ap.parse_args()

    zin = zipfile.ZipFile(args.src)
    wasm = zin.read("mod.wasm")
    std_exports = exports(open(args.std, "rb").read())

    norm = {}
    for name in std_exports:
        m = HASH.search(name)
        if m:
            norm.setdefault(HASH.sub("CsHASH", name), set()).add(m.group(0))

    mapping, unmappable = {}, []
    # 客户端 2.31 起，PIC 的 GOT.func / GOT.mem 全局导入也会被客户端按 std 导出符号解析，
    # 它们里面的 crate 哈希同样必须对齐，不能只改 env 函数导入。
    for module, field in imports(wasm):
        if field in IGNORED or field in std_exports:
            continue
        m = HASH.search(field)
        targets = norm.get(HASH.sub("CsHASH", field)) if m else None
        if not targets or len(targets) != 1:
            if module == "env" or m:
                unmappable.append(field)
            continue
        target = next(iter(targets))
        if mapping.setdefault(m.group(0), target) != target:
            raise SystemExit("conflicting hash mapping for " + m.group(0))
    if unmappable:
        raise SystemExit("unmappable imports (%d): %s" % (len(unmappable), unmappable[:5]))

    def enc(v):
        out = bytearray()
        while True:
            b = v & 0x7F
            v >>= 7
            if v:
                out.append(b | 0x80)
            else:
                out.append(b)
                return bytes(out)

    def rewrite_imports(data, mapping):
        out = bytearray(data[:8])
        pos = 8
        while pos < len(data):
            sec_start = pos
            sid = data[pos]
            pos += 1
            size, pos = uleb(data, pos)
            payload = data[pos:pos + size]
            pos += size
            if sid != 2:
                out.extend(data[sec_start:pos])
                continue
            n_imp, q = uleb(payload, 0)
            entries = []
            for _ in range(n_imp):
                mlen, q = uleb(payload, q)
                module = payload[q:q + mlen]
                q += mlen
                flen, q = uleb(payload, q)
                field_start = q
                field = payload[q:q + flen].decode()
                q += flen
                desc_start = q
                kind = payload[q]
                q += 1
                if kind == 0:
                    _, q = uleb(payload, q)
                elif kind == 1:
                    q += 1
                    q = limits(payload, q)
                elif kind == 2:
                    q = limits(payload, q)
                elif kind == 3:
                    q += 2
                desc = payload[desc_start:q]
                if module in (b"env", b"GOT.func", b"GOT.mem") and field not in std_exports:
                    for k, v in mapping.items():
                        if k in field:
                            field = field.replace(k, v)
                entries.append(enc(mlen) + module + enc(len(field.encode())) + field.encode() + desc)
            body = enc(n_imp) + b"".join(entries)
            out.append(2)
            out.extend(enc(len(body)))
            out.extend(body)
        return bytes(out)

    patched = rewrite_imports(wasm, mapping)

    needed = [f for module, f in imports(patched)
              if module in ("env", "GOT.func", "GOT.mem") and f not in IGNORED]
    still = [f for f in needed if f not in std_exports]
    if still:
        raise SystemExit("after realign, %d imports unresolved: %s" % (len(still), still[:5]))

    manifest = zin.read("horizon-mod.toml").decode()
    new_sha = hashlib.sha512(patched).hexdigest()
    manifest = re.sub(r'sha512\s*=\s*"[0-9a-fA-F]{128}"', 'sha512 = "%s"' % new_sha, manifest)

    tmp = args.dst + ".tmp"
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zout:
        for name in zin.namelist():
            data = zin.read(name)
            if name == "mod.wasm":
                data = patched
            elif name == "horizon-mod.toml":
                data = manifest.encode()
            zout.writestr(name, data)
    shutil.move(tmp, args.dst)

    print("hash mapping:", mapping)
    print("env imports checked: %d  unresolved: 0" % len(needed))
    print("sha512:", new_sha)


if __name__ == "__main__":
    main()
