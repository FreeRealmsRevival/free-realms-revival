#!/usr/bin/env python3
"""Writes the whole pack again: python3 packs/plus-expansion-unfinished-tales/source/make.py"""
import sys

sys.dont_write_bytecode = True
import pack
import tale0, tale1, tale2, tale3, tale4, tale5, tale6, tale7  # noqa: E401, F401  (each tale fills the lists in pack)

pack.write_all()
print(f"{len(pack.quests)} quests, {len(pack.people)} people, {len(pack.fights)} battles, {len(pack.text)} texts")
