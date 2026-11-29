import sys

path = sys.argv[1]
lines = open(path, encoding="utf-8").read().splitlines()
depth = 0
in_str = False
esc = False
for n, line in enumerate(lines, 1):
    j = 0
    while j < len(line):
        c = line[j]
        if in_str:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
        else:
            if c == '"':
                in_str = True
            elif c == '/' and j + 1 < len(line) and line[j + 1] == '/':
                break
            elif c == '{':
                depth += 1
            elif c == '}':
                depth -= 1
        j += 1
    if 1300 <= n <= 1620 and n % 5 == 0:
        print(n, depth)
print("final", depth)
