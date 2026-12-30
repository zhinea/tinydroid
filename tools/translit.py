#!/usr/bin/env python3
# translit.py <icu4j-66_1.jar> <out>: makes java/icu/translit66l.dat again, out of three files of ICU4J 66.1, which are not changed. https://github.com/unicode-org/icu/releases/tag/release-66-1
import struct, sys, zipfile

jar = zipfile.ZipFile(sys.argv[1])
files = [(f'icudt66l/translit/{n}.res', jar.read(f'com/ibm/icu/impl/data/icudt66b/translit/{n}.res')) for n in ('el', 'en', 'root')]
pad = lambda b, by=b'\0': b + by * (-len(b) % 16)
# the header of ICU's own data files, then where each name and each file begins, then the names and the files
head = pad(struct.pack('<HBBHHBBBB4s4B4B', 144, 0xda, 0x27, 20, 0, 0, 0, 2, 0, b'CmnD', 1, 0, 0, 0, 3, 0, 0, 0) + b' Copyright (C) 2016 and later: Unicode, Inc. and others. License & terms of use: http://www.unicode.org/copyright.html \0')
names, bodies, places, start = b'', b'', b'', 4 + 8 * len(files)
first = len(pad(b'x' * (start + sum(len(n) + 1 for n, _ in files))))
for n, b in files:
    places += struct.pack('<II', start + len(names), first + len(bodies)); names += n.encode() + b'\0'; bodies += pad(b, b'\xaa')
open(sys.argv[2], 'wb').write(head + pad(struct.pack('<I', len(files)) + places + names) + bodies)
