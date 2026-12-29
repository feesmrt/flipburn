"""Writes a .glb without the Blender exporter: same input, same bytes.

All values arrive in glTF coordinates already (+Y up, metres).
"""
import json
import struct
import zlib

import numpy as np

FLOAT, UBYTE, USHORT, UINT = 5126, 5121, 5123, 5125


def png(rgb):
    """8 bit RGB (row 0 on top) as PNG."""
    h, w, _ = rgb.shape
    # filter "difference to the row above": much smaller than unfiltered
    rows = rgb.astype(np.int16)
    rows[1:] -= rgb[:-1].astype(np.int16)
    raw = np.empty((h, 1 + w * 3), dtype=np.uint8)
    raw[:, 0] = 2
    raw[:, 1:] = (rows & 255).astype(np.uint8).reshape(h, -1)

    def chunk(kind, data):
        """One PNG chunk with length and CRC."""
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw.tobytes(), 9)) + chunk(b"IEND", b""))


class Glb:
    """Collects the glTF document and its binary blob. The add methods return indices."""
    def __init__(self):
        self.blob = bytearray()
        self.doc = {"asset": {"version": "2.0", "generator": "flipburn tools/station/export.py"}, "scene": 0,
                    "scenes": [{"nodes": []}], "nodes": [], "meshes": [], "materials": [], "accessors": [],
                    "bufferViews": []}

    def view(self, data, target=None):
        """Append data as a 4 byte aligned buffer view."""
        while len(self.blob) % 4:
            self.blob.append(0)
        v = {"buffer": 0, "byteOffset": len(self.blob), "byteLength": len(data)}
        if target:
            v["target"] = target
        self.blob += data
        self.doc["bufferViews"].append(v)
        return len(self.doc["bufferViews"]) - 1

    def accessor(self, array, component, kind, target=34962, bounds=False, normalized=False):
        """Accessor over a new buffer view; `bounds` adds min and max."""
        a = {"bufferView": self.view(array.tobytes(), target), "componentType": component, "count": len(array),
             "type": kind}
        if bounds:
            a["min"] = [float(x) for x in array.min(axis=0)]
            a["max"] = [float(x) for x in array.max(axis=0)]
        if normalized:
            a["normalized"] = True
        self.doc["accessors"].append(a)
        return len(self.doc["accessors"]) - 1

    def texture(self, name, rgb):
        """Embed an image as PNG and return the texture index."""
        self.doc.setdefault("samplers", [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}])
        images = self.doc.setdefault("images", [])
        images.append({"name": name, "mimeType": "image/png", "bufferView": self.view(png(rgb))})
        textures = self.doc.setdefault("textures", [])
        textures.append({"sampler": 0, "source": len(images) - 1, "name": name})
        return len(textures) - 1

    def material(self, material):
        """Add a glTF material dictionary."""
        self.doc["materials"].append(material)
        return len(self.doc["materials"]) - 1

    def primitive(self, material, position, normal, uv=None, tangent=None, color=None, index=None):
        """One primitive from per vertex arrays and triangle indices."""
        attributes = {"POSITION": self.accessor(position.astype(np.float32), FLOAT, "VEC3", bounds=True),
                      "NORMAL": self.accessor(normal.astype(np.float32), FLOAT, "VEC3")}
        if uv is not None:
            attributes["TEXCOORD_0"] = self.accessor(uv.astype(np.float32), FLOAT, "VEC2")
        if tangent is not None:
            attributes["TANGENT"] = self.accessor(tangent.astype(np.float32), FLOAT, "VEC4")
        if color is not None:
            attributes["COLOR_0"] = self.accessor(color.astype(np.uint8), UBYTE, "VEC4", normalized=True)
        if len(position) < 65535:
            idx = self.accessor(index.astype(np.uint16), USHORT, "SCALAR", 34963)
        else:
            idx = self.accessor(index.astype(np.uint32), UINT, "SCALAR", 34963)
        return {"attributes": attributes, "indices": idx, "material": material}

    def mesh(self, name, primitives):
        """Add a mesh of several primitives."""
        self.doc["meshes"].append({"name": name, "primitives": primitives})
        return len(self.doc["meshes"]) - 1

    def node(self, name, parent=None, mesh=None, translation=None, rotation=None):
        """Add a node below `parent`, or as a scene root."""
        n = {"name": name}
        if mesh is not None:
            n["mesh"] = mesh
        if translation is not None:
            n["translation"] = [float(x) for x in translation]
        if rotation is not None:
            n["rotation"] = [float(x) for x in rotation]
        self.doc["nodes"].append(n)
        i = len(self.doc["nodes"]) - 1
        if parent is None:
            self.doc["scenes"][0]["nodes"].append(i)
        else:
            self.doc["nodes"][parent].setdefault("children", []).append(i)
        return i

    def write(self, path):
        """Write the binary glTF file."""
        while len(self.blob) % 4:
            self.blob.append(0)
        self.doc["buffers"] = [{"byteLength": len(self.blob)}]
        if any("extensions" in m for m in self.doc["materials"]):
            self.doc["extensionsUsed"] = ["KHR_materials_emissive_strength"]
        text = json.dumps(self.doc, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(path, "wb") as f:
            f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(self.blob)))
            f.write(struct.pack("<II", len(text), 0x4E4F534A) + text)
            f.write(struct.pack("<II", len(self.blob), 0x004E4942) + bytes(self.blob))
