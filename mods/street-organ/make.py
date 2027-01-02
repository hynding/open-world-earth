#!/usr/bin/env python3
"""Makes the files of the street organ: a model, a poster and two sounds.

Everything in them is made here from arithmetic, so nobody else has a claim to
any of it. Run it in this folder; it needs Python with numpy and Pillow, and
ffmpeg for the sounds.
"""

import io
import json
import math
import struct
import subprocess
import wave

import numpy as np
from PIL import Image, ImageDraw, ImageFont

RATE = 32_000


# The model. X is to the right, Y up and the front looks along +Z, which is the
# rule of glTF; the mod turns it round.


class Mesh:
    """Triangles of one material."""

    def __init__(self):
        self.at, self.normal, self.uv, self.color, self.order = [], [], [], [], []

    def face(self, corners, uvs=None, color=(1, 1, 1)):
        """A flat polygon, its corners anticlockwise as seen from outside."""
        c = [np.array(p, float) for p in corners]
        n = np.cross(c[1] - c[0], c[2] - c[0])
        n /= np.linalg.norm(n)
        first = len(self.at)
        for i, p in enumerate(c):
            self.corner(p, n, uvs[i] if uvs else (0, 0), color)
        for i in range(1, len(c) - 1):
            self.order += [first, first + i, first + i + 1]

    def corner(self, at, normal, uv, color):
        self.at.append(tuple(at))
        self.normal.append(tuple(normal))
        self.uv.append(uv)
        self.color.append(color)

    def box(self, middle, size, color=(1, 1, 1), front_uv=None):
        x, y, z = middle
        w, h, d = (s / 2 for s in size)
        p = lambda a, b, c: (x + a * w, y + b * h, z + c * d)
        sides = [
            [p(-1, -1, 1), p(1, -1, 1), p(1, 1, 1), p(-1, 1, 1)],
            [p(1, -1, -1), p(-1, -1, -1), p(-1, 1, -1), p(1, 1, -1)],
            [p(1, -1, 1), p(1, -1, -1), p(1, 1, -1), p(1, 1, 1)],
            [p(-1, -1, -1), p(-1, -1, 1), p(-1, 1, 1), p(-1, 1, -1)],
            [p(-1, 1, 1), p(1, 1, 1), p(1, 1, -1), p(-1, 1, -1)],
            [p(-1, -1, -1), p(1, -1, -1), p(1, -1, 1), p(-1, -1, 1)],
        ]
        for i, side in enumerate(sides):
            self.face(side, front_uv if i == 0 else None, color)

    def round(self, foot, axis, long, radii, sides=16, color=(1, 1, 1), ends=True):
        """A round solid along an axis, as wide at its foot and top as `radii`."""
        foot, axis = np.array(foot, float), np.array(axis, float)
        side = np.array([1.0, 0, 0]) if abs(axis[0]) < 0.9 else np.array([0, 0, 1.0])
        u = np.cross(axis, side)
        u /= np.linalg.norm(u)
        v = np.cross(axis, u)
        out = [
            u * math.cos(a) + v * math.sin(a)
            for a in (2 * math.pi * i / sides for i in range(sides + 1))
        ]
        first = len(self.at)
        lean = (radii[0] - radii[1]) / long
        for o in out:
            n = o + axis * lean
            n /= np.linalg.norm(n)
            for up, r in ((0, radii[0]), (long, radii[1])):
                self.corner(foot + axis * up + o * r, n, (0, 0), color)
        for i in range(sides):
            a, b, c, d = (first + i * 2 + k for k in range(4))
            self.order += [a, c, b, b, c, d]
        if ends:
            self.face([foot + o * radii[0] for o in reversed(out[:-1])], None, color)
            if radii[1] > 0:
                top = foot + axis * long
                self.face([top + o * radii[1] for o in out[:-1]], None, color)


def painted_front():
    """The panel under the pipes: a sunburst in a frame, 512 by 256 dots."""
    big = Image.new("RGB", (1024, 512), (122, 22, 28))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((24, 24, 1000, 488), 60, fill=(16, 74, 82), outline=(226, 178, 74), width=14)
    for i in range(36):
        a, b = math.radians(i * 10 - 2.5), math.radians(i * 10 + 2.5)
        far = lambda t, r: (512 + math.cos(t) * r * 1.6, 256 + math.sin(t) * r)
        d.polygon([far(a, 70), far(b, 70), far((a + b) / 2, 205)], fill=(232, 192, 96))
    d.ellipse((392, 166, 632, 346), fill=(196, 52, 40), outline=(246, 214, 130), width=10)
    font = ImageFont.truetype("DejaVuSerif-Bold.ttf", 54)
    d.text((512, 254), "1910", font=font, fill=(252, 236, 190), anchor="mm")
    for x in (130, 894):
        for y in (130, 256, 382):
            d.regular_polygon((x, y, 40), 5, fill=(246, 214, 130))
    return big.resize((512, 256), Image.LANCZOS)


def organ():
    paint, wood, brass, bulbs = Mesh(), Mesh(), Mesh(), Mesh()
    red, dark, cream = (0.36, 0.03, 0.035), (0.05, 0.025, 0.015), (0.8, 0.72, 0.5)
    # The case, with the painted panel in its front.
    wood.box((0, 0.98, 0), (1.5, 0.96, 0.62), red)
    paint.box((0, 0.8, 0.315), (1.36, 0.5, 0.02), front_uv=[(0, 1), (1, 1), (1, 0), (0, 0)])
    for y in (0.5, 1.09, 1.48):
        wood.box((0, y, 0), (1.62, 0.05, 0.74), cream)
    # The pipes, long at the sides and short in the middle.
    for i in range(15):
        x = (i - 7) * 0.092
        long = 0.42 + 0.34 * (abs(i - 7) / 7) ** 1.4
        brass.round((x, 1.505, 0.2), (0, 1, 0), long, (0.036, 0.036), 14)
        brass.round((x, 1.5, 0.2), (0, 1, 0), 0.05, (0.012, 0.037), 10, ends=False)
        wood.box((x, 1.62, 0.236), (0.03, 0.035, 0.008), dark)
    wood.box((0, 1.86, -0.06), (1.5, 0.72, 0.3), red)
    # A roof in stripes, bent like a bow, and a post at each corner.
    steps = 14
    for i in range(steps):
        a, b = ((i + k) / steps * 2 - 1 for k in (0, 1))
        up = lambda t: 2.62 - 0.22 * t * t
        color = (0.75, 0.05, 0.05) if i % 2 else (0.9, 0.86, 0.76)
        x0, x1, y0, y1 = a * 0.98, b * 0.98, up(a), up(b)
        for lift, flip in ((0.0, False), (-0.02, True)):
            sheet = [(x0, y0 + lift, 0.62), (x1, y1 + lift, 0.62), (x1, y1 + lift, -0.45), (x0, y0 + lift, -0.45)]
            wood.face(sheet[::-1] if flip else sheet, None, color)
        for z, turn in ((0.62, False), (-0.45, True)):
            edge = [(x0, y0 - 0.14, z), (x1, y1 - 0.14, z), (x1, y1, z), (x0, y0, z)]
            wood.face(edge[::-1] if turn else edge, None, color)
            wood.face(edge if turn else edge[::-1], None, color)
        if i:
            bulbs.round((x0, y0 - 0.17, 0.62), (0, 1, 0), 0.045, (0.022, 0.022), 8)
    for x in (-0.86, 0.86):
        for z in (-0.38, 0.55):
            brass.round((x, 0.48, z), (0, 1, 0), 1.96, (0.017, 0.017), 8)
    # Wheels with spokes, and the crank.
    for x in (-0.68, 0.68):
        for z in (-0.24, 0.24):
            side = math.copysign(1, x)
            wheel = np.array([x + side * 0.1, 0.24, z])
            for i in range(20):
                a, b = (2 * math.pi * (i + k) / 20 for k in (0, 1))
                ring = lambda t, r, off: wheel + (off, math.sin(t) * r, math.cos(t) * r)
                for r, flip in ((0.24, False), (0.205, True)):
                    tread = [ring(a, r, 0.025), ring(b, r, 0.025), ring(b, r, -0.025), ring(a, r, -0.025)]
                    wood.face(tread if flip else tread[::-1], None, dark)
                for off, flip in ((0.025, False), (-0.025, True)):
                    rim = [ring(a, 0.205, off), ring(b, 0.205, off), ring(b, 0.24, off), ring(a, 0.24, off)]
                    wood.face(rim if flip else rim[::-1], None, dark)
            for i in range(8):
                t = 2 * math.pi * i / 8
                wood.round(wheel, (0, math.sin(t), math.cos(t)), 0.21, (0.012, 0.01), 6, cream, ends=False)
            brass.round(wheel - (0.035, 0, 0), (1, 0, 0), 0.07, (0.035, 0.035), 10)
        wood.box((x, 0.36, 0), (0.06, 0.24, 0.6), dark)
    brass.round((0.75, 1.0, -0.05), (1, 0, 0), 0.16, (0.014, 0.014), 8)
    brass.round((0.9, 1.0, -0.05), (0, -0.6, 0.8), 0.2, (0.012, 0.012), 8)
    wood.round((0.9, 0.88, 0.11), (1, 0, 0), 0.12, (0.02, 0.024), 10, cream)
    return paint, wood, brass, bulbs


def model_file(name):
    materials = [
        {"name": "paint", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.45}},
        {"name": "wood", "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.5}},
        {"name": "brass", "pbrMetallicRoughness": {"baseColorFactor": [0.9, 0.66, 0.28, 1], "metallicFactor": 0.85, "roughnessFactor": 0.3}},
        {"name": "bulbs", "pbrMetallicRoughness": {"baseColorFactor": [1, 0.9, 0.7, 1], "metallicFactor": 0, "roughnessFactor": 0.4}, "emissiveFactor": [1, 0.72, 0.38], "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 150}}},
    ]
    blob, views, accessors, primitives = b"", [], [], []

    def view(data):
        nonlocal blob
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data + b"\0" * (-len(data) % 4)
        return len(views) - 1

    def numbers(values, kind, form, extra=None):
        array = np.array(values, "<f4" if kind == 5126 else "<u2")
        accessors.append({"bufferView": view(array.tobytes()), "componentType": kind, "count": len(array), "type": form, **(extra or {})})
        return len(accessors) - 1

    for i, mesh in enumerate(organ()):
        at = np.array(mesh.at, "<f4")
        box = {"min": at.min(0).tolist(), "max": at.max(0).tolist()}
        attributes = {
            "POSITION": numbers(at, 5126, "VEC3", box),
            "NORMAL": numbers(mesh.normal, 5126, "VEC3"),
        }
        if i == 0:
            attributes["TEXCOORD_0"] = numbers(mesh.uv, 5126, "VEC2")
        if i == 1:
            attributes["COLOR_0"] = numbers(mesh.color, 5126, "VEC3")
        primitives.append({"attributes": attributes, "indices": numbers(mesh.order, 5123, "SCALAR"), "material": i})
    picture = io.BytesIO()
    painted_front().quantize(64).save(picture, "PNG", optimize=True)
    text = {
        "asset": {"version": "2.0", "generator": "make.py"},
        "extensionsUsed": ["KHR_materials_emissive_strength"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "organ", "mesh": 0}],
        "meshes": [{"primitives": primitives}],
        "materials": materials,
        "textures": [{"source": 0}],
        "images": [{"bufferView": view(picture.getvalue()), "mimeType": "image/png"}],
        "accessors": accessors,
        "bufferViews": views,
    }
    text["buffers"] = [{"byteLength": len(blob)}]
    text = json.dumps(text, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
    whole += struct.pack("<I4s", len(text), b"JSON") + text
    whole += struct.pack("<I4s", len(blob), b"BIN\0") + blob
    open(name, "wb").write(whole)


def poster(name):
    big = Image.new("RGB", (1024, 1536), (243, 230, 198))
    d = ImageDraw.Draw(big)
    red, teal, gold = (168, 34, 32), (14, 78, 86), (214, 158, 48)
    d.rectangle((36, 36, 988, 1500), outline=red, width=20)
    d.rectangle((70, 70, 954, 1466), outline=gold, width=6)
    font = lambda size: ImageFont.truetype("DejaVuSerif-Bold.ttf", size)
    d.text((512, 230), "THE STREET", font=font(112), fill=teal, anchor="mm")
    d.text((512, 370), "ORGAN", font=font(196), fill=red, anchor="mm")
    for i in range(15):
        x, long = 512 + (i - 7) * 52, 230 + 230 * (abs(i - 7) / 7) ** 1.4
        d.rounded_rectangle((x - 21, 1010 - long, x + 21, 1010), 20, fill=gold, outline=teal, width=5)
        d.rectangle((x - 13, 940, x + 13, 958), fill=teal)
    d.rectangle((110, 1010, 914, 1060), fill=red)
    d.text((512, 1190), "PLAYS ALL DAY", font=font(88), fill=teal, anchor="mm")
    d.text((512, 1350), "drop in a dollar\nand ring the bell", font=font(58), fill=red, anchor="mm", align="center")
    big.resize((512, 768), Image.LANCZOS).quantize(48).save(name, "PNG", optimize=True)


# The sounds.


def pipe(hz, long_s, loud):
    """One pipe: a few overtones, a breath as it speaks, and a slow tremble."""
    t = np.arange(int(long_s * RATE)) / RATE
    hz_now = hz * (1 + 0.0035 * np.sin(2 * math.pi * 5.6 * t))
    phase = 2 * math.pi * np.cumsum(hz_now) / RATE
    tone = sum(a * np.sin(phase * k) for k, a in ((1, 1), (2, 0.42), (3, 0.3), (4, 0.14), (6, 0.06)) if hz * k < RATE / 2.3)
    rng = np.random.default_rng(int(hz))
    tone = tone + rng.normal(0, 0.25, len(t)) * np.exp(-t * 60)
    shape = np.minimum(1, t / 0.02) * np.minimum(1, np.maximum(0, long_s - t) / 0.03)
    return loud * tone * shape


def save(name, sound):
    sound = np.tanh(sound / np.abs(sound).max() * 1.1) * 0.8
    raw = io.BytesIO()
    with wave.open(raw, "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((sound * 32767).astype("<i2").tobytes())
    if name.endswith(".wav"):
        open(name, "wb").write(raw.getvalue())
        return
    command = ["ffmpeg", "-y", "-loglevel", "error", "-i", "-", "-map_metadata", "-1"]
    command += ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "2", name]
    subprocess.run(command, input=raw.getvalue(), check=True)


def tune(name):
    """A waltz of sixteen bars that ends where it begins."""
    beat = 60 / 168
    hz = lambda note: 440 * 2 ** ((note - 69) / 12)
    # Bar by bar: the bass, its chord, and the melody in (note, beats).
    c, f, g, a = (48, (64, 67, 72)), (41, (65, 69, 72)), (43, (62, 65, 71)), (45, (64, 69, 72))
    bars = [
        (c, [(76, 2), (79, 1)]), (c, [(84, 2), (79, 1)]), (f, [(81, 1), (84, 1), (81, 1)]), (c, [(79, 3)]),
        (g, [(77, 2), (74, 1)]), (g, [(71, 1), (74, 1), (77, 1)]), (c, [(76, 1), (79, 1), (76, 1)]), (c, [(72, 3)]),
        (a, [(76, 2), (81, 1)]), (a, [(84, 2), (83, 1)]), (f, [(81, 1), (77, 1), (81, 1)]), (f, [(84, 3)]),
        (c, [(79, 1), (76, 1), (79, 1)]), (g, [(77, 1), (74, 1), (71, 1)]), (c, [(72, 1), (76, 1), (79, 1)]), (g, [(74, 2), (74, 1)]),
    ]
    whole = np.zeros(int(len(bars) * 3 * beat * RATE))

    def put(start, sound):
        at = np.arange(int(start * RATE), int(start * RATE) + len(sound)) % len(whole)
        whole[at] += sound

    for i, ((bass, chord), melody) in enumerate(bars):
        start = i * 3 * beat
        put(start, pipe(hz(bass), beat * 0.9, 0.55))
        for k in (1, 2):
            for note in chord:
                put(start + k * beat, pipe(hz(note), beat * 0.45, 0.14))
        at = start
        for note, beats in melody:
            put(at, pipe(hz(note), beats * beat * 0.94, 0.5))
            put(at, pipe(hz(note + 12), beats * beat * 0.9, 0.12))
            at += beats * beat
    save(name, whole)


def bell(name):
    t = np.arange(int(1.6 * RATE)) / RATE
    parts = ((1, 1, 3), (2.0, 0.6, 4), (2.76, 0.5, 6), (5.4, 0.25, 9), (8.1, 0.12, 14))
    sound = sum(a * np.sin(2 * math.pi * 1180 * k * t) * np.exp(-t * d) for k, a, d in parts)
    save(name, sound * np.minimum(1, t / 0.002) * np.minimum(1, (1.6 - t) / 0.05))


if __name__ == "__main__":
    model_file("organ.glb")
    poster("poster.png")
    tune("waltz.ogg")
    bell("bell.wav")
