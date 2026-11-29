#!/usr/bin/env python3
"""Render the rectangle-based N mark to deterministic native-window PNGs.

The SVG is the editable source. No image library or build dependency is needed.
Run from any directory: python3 tools/generate-player-icon.py [--check]
"""
import argparse
from pathlib import Path
import struct
import xml.etree.ElementTree as ET
import zlib


def png(source, size):
    pixels = [bytearray(size * 4) for _ in range(size)]
    for rect in source.findall('{http://www.w3.org/2000/svg}rect'):
        x, y, width, height = (int(rect.get(key, '0')) for key in ('x', 'y', 'width', 'height'))
        color = bytes.fromhex(rect.attrib['fill'].removeprefix('#')) + b'\xff'
        x1, y1, x2, y2 = (round(value * size / 64) for value in (x, y, x + width, y + height))
        for row in pixels[y1:y2]:
            row[x1 * 4:x2 * 4] = color * (x2 - x1)

    def chunk(kind, data):
        return struct.pack('!I', len(data)) + kind + data + struct.pack('!I', zlib.crc32(kind + data))

    return (b'\x89PNG\r\n\x1a\n'
            + chunk(b'IHDR', struct.pack('!2I5B', size, size, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(b''.join(b'\0' + row for row in pixels), 9))
            + chunk(b'IEND', b''))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='fail if committed PNGs differ from the SVG')
    args = parser.parse_args()
    directory = Path(__file__).resolve().parents[1] / 'src/player/assets/icons'
    source = ET.parse(directory / 'neko.svg').getroot()
    for size in (16, 32, 64, 128, 256):
        path = directory / f'neko-{size}.png'
        data = png(source, size)
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                parser.exit(1, f'{path.name} differs; run this script without --check\n')
        else:
            path.write_bytes(data)
    print('Player icons match SVG' if args.check else 'Generated 16/32/64/128/256px player icons')


if __name__ == '__main__':
    main()
