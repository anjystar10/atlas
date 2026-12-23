import gdb, re
pc = int(gdb.parse_and_eval('$pc')); print('PC %x' % pc, 'THREAD', gdb.selected_thread().name)
for l in gdb.execute('info proc mappings', to_string=True).splitlines():
    f = l.split()
    if len(f) > 3 and f[0].startswith('0x') and int(f[0], 16) <= pc < int(f[1], 16): print('MAPPED', l.strip())
for l in gdb.execute('maintenance info sections', to_string=True).splitlines():
    m = re.search(r'0x([0-9a-f]+)->0x([0-9a-f]+).*: (.*)', l)
    if m and int(m.group(1), 16) <= pc < int(m.group(2), 16): print('SECTION', l.strip())
sp = int(gdb.parse_and_eval('$rsp')); seen = {}
mem = gdb.selected_inferior().read_memory(sp, 65536).tobytes()
for i in range(0, len(mem) - 8, 8):
    v = int.from_bytes(mem[i:i+8], 'little')
    if v > 0x10000:
        s = gdb.solib_name(v)
        if s: seen[s.split('/')[-1]] = seen.get(s.split('/')[-1], 0) + 1
print('LIBRARIES ON ITS STACK', seen)
