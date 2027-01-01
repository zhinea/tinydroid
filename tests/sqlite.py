#!/usr/bin/env python3
# sqlite.py: is core/sqlite/sqlite3.c still the file that SQLite has published? It needs Python and nothing else, and fetches nothing.
# Whoever takes a newer SQLite puts the checksum of its sqlite3.c here, out of the archive from https://sqlite.org/download.html.
import hashlib, os, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
# sqlite-amalgamation-3550000.zip
PUBLISHED = 'd16663a4682aed21b2e595c68d94758b94c1efba655636093cf18f12b4c1df5a'
found = hashlib.sha256(open('core/sqlite/sqlite3.c', 'rb').read()).hexdigest()
print('all the same' if found == PUBLISHED else f'FAILED: core/sqlite/sqlite3.c is not the published file, its SHA-256 is {found}')
sys.exit(found != PUBLISHED)
