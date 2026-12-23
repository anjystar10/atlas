#!/usr/bin/env python3
"""
Are the words of a PDF Atlas made still the words that were written, when they are copied or searched?
A typeface may draw some letters with other shapes that the PDF can't turn back into letters.

Usage: pdf_words.py SAID.txt READ.txt     SAID: one line for each phrase, each written at least 3 times (heading, words,
list); READ: what pdftotext got out. Prints what is missing; fails if anything is.
"""
import re, sys
flat = lambda s: re.sub(r"\s+", " ", s)
said = [x for x in open(sys.argv[1], encoding="utf-8").read().splitlines() if x]
read = open(sys.argv[2], encoding="utf-8").read(); one = flat(read); bad = 0
for s in said:
    n = one.count(flat(s)); bad += n < 3
    print("ok  " if n >= 3 else "LOST", n, s)
if bad or not said: print("--- what came out ---\n" + read); sys.exit(1)
