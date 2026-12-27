#!/usr/bin/env python3
"""Writes the whole pack again: python3 packs/plus-story-other-half/source/make.py"""
import sys

sys.dont_write_bytecode = True
import pack
import chapter1, chapter2, chapter3, chapter4, chapter5  # noqa: E401, F401  (each chapter fills the lists in pack)

pack.write_all()
print(f"{len(pack.quests)} quests, {len(pack.people)} people, {len(pack.fights)} battles, {len(pack.text)} texts")
