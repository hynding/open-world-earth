#!/usr/bin/env python3
"""Makes robot.vrm, a clockwork robot of tin for players to be.

It is the smallest example of a character: a VRM 1.0 file with the bones that
every character needs and with each part tied to one bone. Everything in it is
made here from arithmetic, so nobody else has a claim to any of it. Run it in
this folder; it needs nothing but Python.
"""

import json
import math
import struct

# Where each bone is, in metres: X to the robot's left, Y up, and it looks along
# +Z with its arms stretched out, which is the rule of VRM 1.0.
BONES = {
    "hips": (None, (0, 0.86, 0)),
    "spine": ("hips", (0, 0.98, 0)),
    "chest": ("spine", (0, 1.16, 0)),
    "neck": ("chest", (0, 1.44, 0)),
    "head": ("neck", (0, 1.5, 0)),
}
for side, x in (("left", 1), ("right", -1)):
    BONES |= {
        side + "UpperArm": ("chest", (x * 0.25, 1.36, 0)),
        side + "LowerArm": (side + "UpperArm", (x * 0.5, 1.36, 0)),
        side + "Hand": (side + "LowerArm", (x * 0.74, 1.36, 0)),
        side + "UpperLeg": ("hips", (x * 0.11, 0.82, 0)),
        side + "LowerLeg": (side + "UpperLeg", (x * 0.11, 0.46, 0)),
        side + "Foot": (side + "LowerLeg", (x * 0.11, 0.09, 0)),
    }
NAMES = list(BONES)

# What it is made of: linear red, green and blue, how much of a metal it is, how
# rough, and whether it glows.
MATERIALS = {
    "paint": ((0.03, 0.27, 0.3), 0.3, 0.35, None),
    "brass": ((0.62, 0.4, 0.12), 0.9, 0.35, None),
    "iron": ((0.12, 0.12, 0.13), 0.8, 0.55, None),
    "cream": ((0.75, 0.66, 0.46), 0.1, 0.5, None),
    "lamp": ((1.0, 0.75, 0.25), 0.0, 0.4, (2.5, 1.5, 0.35)),
}


def minus(a, b):
    return tuple(p - q for p, q in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    long = math.sqrt(sum(p * p for p in a)) or 1.0
    return tuple(p / long for p in a)


class Parts:
    """The triangles of each material, every corner tied to one bone."""

    def __init__(self):
        self.of = {name: ([], [], [], []) for name in MATERIALS}

    def face(self, material, bone, corners, normals=None):
        """A flat polygon, its corners anticlockwise as seen from outside."""
        at, normal, joint, order = self.of[material]
        flat = unit(cross(minus(corners[1], corners[0]), minus(corners[2], corners[0])))
        first = len(at)
        at += corners
        normal += normals or [flat] * len(corners)
        joint += [NAMES.index(bone)] * len(corners)
        for i in range(1, len(corners) - 1):
            order += [first, first + i, first + i + 1]

    def turned(self, material, bone, foot, axis, rings, sides=20):
        """A round solid along an axis: rings of how far along and how wide."""
        u = unit(cross(axis, (1, 0, 0) if abs(axis[0]) < 0.9 else (0, 0, 1)))
        v = cross(axis, u)
        out = []
        for i in range(sides + 1):
            c, s = math.cos(2 * math.pi * i / sides), math.sin(2 * math.pi * i / sides)
            out.append(tuple(p * c + q * s for p, q in zip(u, v)))
        put = lambda o, along, wide: tuple(
            f + a * along + p * wide for f, a, p in zip(foot, axis, o)
        )
        for (a, wide), (b, next_wide) in zip(rings, rings[1:]):
            lean = (wide - next_wide) / max(math.hypot(b - a, wide - next_wide), 1e-6)
            flat = math.sqrt(max(0.0, 1 - lean * lean))
            tilt = lambda o: unit(tuple(p * flat + q * lean for p, q in zip(o, axis)))
            for o, n in zip(out, out[1:]):
                corners = [put(o, a, wide), put(n, a, wide), put(n, b, next_wide), put(o, b, next_wide)]
                normals = [tilt(o), tilt(n), tilt(n), tilt(o)]
                self.face(material, bone, corners, normals)
        (a, wide), (b, last) = rings[0], rings[-1]
        if wide > 0:
            self.face(material, bone, [put(o, a, wide) for o in reversed(out[1:])])
        if last > 0:
            self.face(material, bone, [put(o, b, last) for o in out[1:]])

    def box(self, material, bone, middle, size, edge=0.012):
        """A box whose edges are cut off, which is what light catches."""
        x, y, z = middle
        w, h, d = (s / 2 for s in size)
        ring = lambda w, d, up, cut: [
            (x - w, up, z + d - cut), (x - w + cut, up, z + d), (x + w - cut, up, z + d),
            (x + w, up, z + d - cut), (x + w, up, z - d + cut), (x + w - cut, up, z - d),
            (x - w + cut, up, z - d), (x - w, up, z - d + cut),
        ]
        levels = [
            ring(w - edge, d - edge, y - h, edge), ring(w, d, y - h + edge, edge),
            ring(w, d, y + h - edge, edge), ring(w - edge, d - edge, y + h, edge),
        ]
        for low, high in zip(levels, levels[1:]):
            for i in range(8):
                j = (i + 1) % 8
                self.face(material, bone, [low[i], low[j], high[j], high[i]])
        self.face(material, bone, levels[0][::-1])
        self.face(material, bone, levels[3])

    def ball(self, material, bone, middle, wide, rows=8, sides=16):
        rings = [
            (-math.cos(math.pi * i / rows) * wide, math.sin(math.pi * i / rows) * wide)
            for i in range(rows + 1)
        ]
        rings[0], rings[-1] = (-wide, 0), (wide, 0)
        self.turned(material, bone, middle, (0, 1, 0), rings, sides)


def robot():
    it = Parts()
    up, ahead = (0, 1, 0), (0, 0, 1)
    # The body: a boiler with a dial, a grille and the key that winds it up.
    it.turned("iron", "hips", (0, 0.78, 0), up, [(0, 0.1), (0.03, 0.17), (0.12, 0.17), (0.15, 0.13)])
    it.turned("iron", "spine", (0, 0.93, 0), up, [(0, 0.12), (0.06, 0.13), (0.12, 0.12)])
    it.box("paint", "chest", (0, 1.22, 0), (0.42, 0.4, 0.28), 0.03)
    for y in (1.045, 1.395):
        it.box("brass", "chest", (0, y, 0), (0.44, 0.025, 0.3), 0.006)
    it.turned("brass", "chest", (0.09, 1.27, 0.135), ahead, [(0, 0.062), (0.014, 0.062), (0.018, 0.05)])
    it.turned("cream", "chest", (0.09, 1.27, 0.15), ahead, [(0, 0.05), (0.006, 0.05)])
    it.box("iron", "chest", (0.1, 1.285, 0.158), (0.008, 0.045, 0.006), 0.001)
    for i in range(4):
        it.box("iron", "chest", (-0.09, 1.2 + i * 0.035, 0.141), (0.12, 0.014, 0.01), 0.002)
    for i, material in enumerate(("lamp", "brass", "lamp")):
        it.ball(material, "chest", (0.05 + i * 0.045, 1.12, 0.14), 0.014, 6, 10)
    for x in (-0.18, 0.18):
        for y in (1.08, 1.36):
            it.ball("brass", "chest", (x, y, 0.138), 0.01, 4, 8)
    it.turned("brass", "chest", (0, 1.22, -0.13), (0, 0, -1), [(0, 0.03), (0.02, 0.018), (0.09, 0.018)], 12)
    for x in (-0.055, 0.055):
        it.turned("brass", "chest", (x, 1.22, -0.235), (0, 0, -1), [(0, 0.05), (0.014, 0.05)], 16)
    # The head, with lamps for eyes and an aerial.
    it.turned("iron", "neck", (0, 1.42, 0), up, [(0, 0.07), (0.025, 0.055), (0.05, 0.07), (0.075, 0.055), (0.09, 0.06)])
    it.box("paint", "head", (0, 1.625, 0), (0.27, 0.23, 0.25), 0.03)
    it.box("brass", "head", (0, 1.525, 0), (0.28, 0.02, 0.26), 0.005)
    for x in (-0.062, 0.062):
        it.turned("brass", "head", (x, 1.65, 0.12), ahead, [(0, 0.043), (0.022, 0.043), (0.026, 0.033)])
        it.ball("lamp", "head", (x, 1.65, 0.136), 0.032)
        ear = math.copysign(1, x)
        it.turned("brass", "head", (ear * 0.132, 1.625, 0), (ear, 0, 0), [(0, 0.05), (0.015, 0.05), (0.03, 0.025)])
    it.box("cream", "head", (0, 1.565, 0.124), (0.13, 0.03, 0.012), 0.003)
    for i in range(5):
        it.box("iron", "head", ((i - 2) * 0.024, 1.565, 0.131), (0.005, 0.03, 0.004), 0.001)
    it.turned("iron", "head", (0, 1.735, 0), up, [(0, 0.05), (0.02, 0.012), (0.11, 0.006)], 12)
    it.ball("lamp", "head", (0, 1.86, 0), 0.022)
    # The limbs: a ball at each joint and a tube between.
    for side, x in (("left", 1), ("right", -1)):
        out = (x, 0, 0)
        arm, fore, hand = (side + name for name in ("UpperArm", "LowerArm", "Hand"))
        it.ball("brass", arm, (x * 0.25, 1.36, 0), 0.062)
        it.turned("iron", arm, (x * 0.28, 1.36, 0), out, [(0, 0.036), (0.2, 0.036)], 14)
        for i in range(3):
            it.turned("brass", arm, (x * (0.33 + i * 0.05), 1.36, 0), out, [(0, 0.042), (0.016, 0.042)], 14)
        it.ball("brass", fore, (x * 0.5, 1.36, 0), 0.047)
        it.turned("paint", fore, (x * 0.53, 1.36, 0), out, [(0, 0.038), (0.05, 0.052), (0.17, 0.058), (0.18, 0.045)], 16)
        it.ball("iron", hand, (x * 0.745, 1.36, 0), 0.036)
        it.box("iron", hand, (x * 0.79, 1.36, 0), (0.05, 0.035, 0.08), 0.008)
        for z in (-0.028, 0, 0.028):
            it.box("brass", hand, (x * 0.85, 1.36, z), (0.08, 0.02, 0.02), 0.004)
        it.box("brass", hand, (x * 0.79, 1.35, 0.055), (0.022, 0.02, 0.05), 0.004)
        thigh, shin, foot = (side + name for name in ("UpperLeg", "LowerLeg", "Foot"))
        down = (0, -1, 0)
        it.ball("brass", thigh, (x * 0.11, 0.81, 0), 0.07)
        it.turned("iron", thigh, (x * 0.11, 0.78, 0), down, [(0, 0.045), (0.3, 0.045)], 14)
        for i in range(4):
            it.turned("brass", thigh, (x * 0.11, 0.71 - i * 0.055, 0), down, [(0, 0.052), (0.016, 0.052)], 14)
        it.ball("brass", shin, (x * 0.11, 0.46, 0), 0.056)
        it.turned("paint", shin, (x * 0.11, 0.43, 0), down, [(0, 0.045), (0.06, 0.062), (0.27, 0.075), (0.29, 0.06)], 18)
        it.ball("iron", foot, (x * 0.11, 0.1, 0), 0.05)
        it.box("paint", foot, (x * 0.11, 0.055, 0.045), (0.13, 0.07, 0.26), 0.02)
        it.box("iron", foot, (x * 0.11, 0.012, 0.045), (0.14, 0.024, 0.27), 0.006)
    return it


def shared(at, normal, joint, order):
    """The same triangles, with corners that are alike kept once."""
    known, kept = {}, []
    for corner in zip(at, normal, joint):
        corner = tuple(tuple(round(p, 5) + 0.0 for p in part) for part in corner[:2]) + corner[2:]
        kept.append(known.setdefault(corner, len(known)))
    at, normal, joint = zip(*known)
    order = [kept[i] for i in order]
    solid = [t for t in zip(order[::3], order[1::3], order[2::3]) if len(set(t)) == 3]
    return at, normal, joint, [i for t in solid for i in t]


def vrm(parts):
    data, views, accessors = b"", [], []

    def put(rows, code, shape, number, target=None, ends=False):
        nonlocal data
        width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4, "MAT4": 16}[shape]
        flat = [value for row in rows for value in (row if width > 1 else (row,))]
        data += b"\0" * (-len(data) % 4)
        bytes_ = struct.pack("<%d%s" % (len(flat), code), *flat)
        view = {"buffer": 0, "byteOffset": len(data), "byteLength": len(bytes_)}
        views.append(view | ({"target": target} if target else {}))
        data += bytes_
        about = {"bufferView": len(views) - 1, "componentType": number, "count": len(rows), "type": shape}
        if ends:
            about["min"] = [min(row[i] for row in rows) for i in range(3)]
            about["max"] = [max(row[i] for row in rows) for i in range(3)]
        accessors.append(about)
        return len(accessors) - 1

    primitives, materials = [], []
    for name, part in parts.of.items():
        at, normal, joint, order = shared(*part)
        color, metal, rough, glow = MATERIALS[name]
        about = {
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [*color, 1],
                "metallicFactor": metal,
                "roughnessFactor": rough,
            },
        }
        if glow:
            most = max(glow)
            about["emissiveFactor"] = [part / most for part in glow]
            about["extensions"] = {"KHR_materials_emissive_strength": {"emissiveStrength": most}}
        materials.append(about)
        rows = [struct.unpack("<3f", struct.pack("<3f", *corner)) for corner in at]
        attributes = {
            "POSITION": put(rows, "f", "VEC3", 5126, 34962, True),
            "NORMAL": put(normal, "f", "VEC3", 5126, 34962),
            "JOINTS_0": put([(j, 0, 0, 0) for j in joint], "B", "VEC4", 5121, 34962),
            "WEIGHTS_0": put([(255, 0, 0, 0)] * len(joint), "B", "VEC4", 5121, 34962),
        }
        accessors[-1]["normalized"] = True
        primitives.append({
            "attributes": attributes,
            "indices": put(order, "H", "SCALAR", 5123, 34963),
            "material": len(materials) - 1,
        })
    nodes = []
    for name, (on, at) in BONES.items():
        here = minus(at, BONES[on][1]) if on else at
        node = {"name": name, "translation": [round(p, 6) for p in here]}
        on_it = [NAMES.index(other) for other, (parent, _) in BONES.items() if parent == name]
        nodes.append(node | ({"children": on_it} if on_it else {}))
    back = [(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1) for _, (x, y, z) in BONES.values()]
    nodes.append({"name": "robot", "mesh": 0, "skin": 0})
    about = {
        "asset": {"version": "2.0", "generator": "make.py of the tin robot"},
        "extensionsUsed": ["VRMC_vrm", "KHR_materials_emissive_strength"],
        "scene": 0,
        "scenes": [{"nodes": [0, len(nodes) - 1]}],
        "nodes": nodes,
        "meshes": [{"primitives": primitives}],
        "skins": [{
            "joints": list(range(len(NAMES))),
            "skeleton": 0,
            "inverseBindMatrices": put(back, "f", "MAT4", 5126),
        }],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(data)}],
        "extensions": {"VRMC_vrm": {
            "specVersion": "1.0",
            "meta": {
                "name": "Tin robot",
                "version": "1",
                "authors": ["the makers of the game"],
                "licenseUrl": "https://vrm.dev/licenses/1.0/",
                "avatarPermission": "everyone",
                "commercialUsage": "corporation",
                "creditNotation": "unnecessary",
                "allowRedistribution": True,
                "modification": "allowModificationRedistribution",
            },
            "humanoid": {"humanBones": {name: {"node": i} for i, name in enumerate(NAMES)}},
        }},
    }
    text = json.dumps(about, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    data += b"\0" * (-len(data) % 4)
    chunks = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + data
    return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks


if __name__ == "__main__":
    with open("robot.vrm", "wb") as file:
        file.write(vrm(robot()))
