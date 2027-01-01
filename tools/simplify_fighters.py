"""Makes the light fighter models for the quality levels Low and Medium: same skeleton, one mesh, about a third of the triangles.

python tools/simplify_fighters.py <libmeshopt.so> <warriors folder> <target folder> [share of triangles]
The library is the simplifier of github.com/zeux/meshoptimizer (MIT licence), built with:
g++ -O2 -shared -fPIC simplifier.cpp vcacheoptimizer.cpp vfetchoptimizer.cpp allocator.cpp -o libmeshopt.so"""
import ctypes
import json
import struct
import sys
from pathlib import Path

import numpy as np

LARGEST_ERROR_METRES = 0.012
ERROR_IN_METRES, REMOVE_TINY_PARTS = 1 << 2, 1 << 3
NUMBER_KINDS = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
NUMBERS_PER_ENTRY = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def read_model(path):
    content = path.read_bytes()
    length = struct.unpack("<I", content[12:16])[0]
    return json.loads(content[20:20 + length]), content[28 + length:]


def read_accessor(model, numbers, index):
    accessor = model["accessors"][index]
    view = model["bufferViews"][accessor["bufferView"]]
    width = NUMBERS_PER_ENTRY[accessor["type"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    return np.frombuffer(numbers, NUMBER_KINDS[accessor["componentType"]], accessor["count"] * width, start).reshape(-1, width)


def joined_mesh(model, numbers):
    """All parts as one mesh with one point per place, so hard edges no longer hold the simplifier back."""
    parts, corners, first = [], [], 0
    for mesh in model["meshes"]:
        for part in mesh["primitives"]:
            places, normals, joints, weights = (read_accessor(model, numbers, part["attributes"][name]) for name in ("POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"))
            parts.append((places, normals, joints, weights))
            corners.append(read_accessor(model, numbers, part["indices"]).astype(np.uint32).ravel() + first)
            first += len(places)
    places, normals, joints, weights = (np.concatenate(columns) for columns in zip(*parts))
    _, chosen, point_of = np.unique(np.round(places * 10_000).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    sums = np.zeros((len(chosen), 3))
    np.add.at(sums, point_of.ravel(), normals)
    lengths = np.linalg.norm(sums, axis=1, keepdims=True)
    normals = np.where(lengths > 1e-3, sums / np.maximum(lengths, 1e-9), normals[chosen])
    triangles = point_of.ravel()[np.concatenate(corners)].reshape(-1, 3)
    is_real = (triangles[:, 0] != triangles[:, 1]) & (triangles[:, 1] != triangles[:, 2]) & (triangles[:, 0] != triangles[:, 2])
    return places[chosen].astype("<f4"), normals.astype("<f4"), joints[chosen], weights[chosen], triangles[is_real].astype(np.uint32)


def simplified(library, places, triangles, share):
    corners = np.ascontiguousarray(triangles.ravel(), np.uint32)
    places = np.ascontiguousarray(places, np.float32)
    result, error = np.zeros(len(corners), np.uint32), ctypes.c_float()
    count = library.meshopt_simplify(result.ctypes, corners.ctypes, len(corners), places.ctypes, len(places), 12, int(len(triangles) * share) * 3,
                                     ctypes.c_float(LARGEST_ERROR_METRES), ERROR_IN_METRES | REMOVE_TINY_PARTS, ctypes.byref(error))
    ordered = np.zeros(count, np.uint32)
    library.meshopt_optimizeVertexCache(ordered.ctypes, result.ctypes, count, len(places))
    return ordered, error.value


def write_model(path, model, numbers, columns, corners):
    places, normals, joints, weights = columns
    used, corners = np.unique(corners, return_inverse=True)
    first_use = np.full(len(used), len(corners))
    np.minimum.at(first_use, corners, np.arange(len(corners)))
    order = np.argsort(first_use)
    new_place = np.empty_like(order)
    new_place[order] = np.arange(len(order))
    used, corners = used[order], new_place[corners]
    even_weights = np.round(weights[used] * 255).astype(np.int32)
    even_weights[np.arange(len(used)), even_weights.argmax(axis=1)] += 255 - even_weights.sum(axis=1)
    skin = model["skins"][0]
    views, accessors, content = [], [], b""

    def add(entries, kind, number_kind, **extra):
        nonlocal content
        bytes_to_add = entries.tobytes()
        views.append({"buffer": 0, "byteOffset": len(content), "byteLength": len(bytes_to_add)})
        content += bytes_to_add + b"\0" * (-len(bytes_to_add) % 4)
        accessors.append({"bufferView": len(views) - 1, "componentType": number_kind, "count": len(entries), "type": kind, **extra})
        return len(accessors) - 1

    small_places = places[used]
    attributes = {
        "POSITION": add(small_places, "VEC3", 5126, min=small_places.min(0).tolist(), max=small_places.max(0).tolist()),
        "NORMAL": add(normals[used], "VEC3", 5126),
        "JOINTS_0": add(joints[used].astype("u1"), "VEC4", 5121),
        "WEIGHTS_0": add(even_weights.astype("u1"), "VEC4", 5121, normalized=True),
    }
    assert len(used) < 65_536
    indices = add(corners.astype("<u2").reshape(-1, 1), "SCALAR", 5123)
    skin["inverseBindMatrices"] = add(read_accessor(model, numbers, skin["inverseBindMatrices"]).astype("<f4"), "MAT4", 5126)
    model.pop("materials", None)
    model["meshes"] = [{"name": path.stem, "primitives": [{"attributes": attributes, "indices": indices}]}]
    is_first = True
    for node in model["nodes"]:
        if "mesh" in node:
            if is_first:
                node["mesh"] = 0
            else:
                del node["mesh"], node["skin"]
            is_first = False
    model["accessors"], model["bufferViews"], model["buffers"] = accessors, views, [{"byteLength": len(content)}]
    words = json.dumps(model, separators=(",", ":")).encode()
    words += b" " * (-len(words) % 4)
    total = 12 + 8 + len(words) + 8 + len(content)
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, total) + struct.pack("<I4s", len(words), b"JSON") + words + struct.pack("<I4s", len(content), b"BIN\0") + content)
    return len(used)


if __name__ == "__main__":
    library, source, target = ctypes.CDLL(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    share = float(sys.argv[4]) if len(sys.argv) > 4 else 0.3
    library.meshopt_simplify.restype = ctypes.c_size_t
    library.meshopt_simplify.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_float, ctypes.c_uint, ctypes.c_void_p]
    library.meshopt_optimizeVertexCache.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t]
    target.mkdir(parents=True, exist_ok=True)
    for path in sorted(source.glob("*.glb")):
        model, numbers = read_model(path)
        *columns, triangles = joined_mesh(model, numbers)
        corners, error = simplified(library, columns[0], triangles, share)
        points = write_model(target / path.name, model, numbers, columns, corners)
        print(f"{path.stem}: {len(triangles)} -> {len(corners) // 3} triangles, {points} points, off by {error * 1000:.1f} mm, {(target / path.name).stat().st_size // 1024} KB")
