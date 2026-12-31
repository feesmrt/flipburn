"""The ships of the fleet by name, built as a Blender source scene."""
import importlib
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy

import common  # noqa: F401  brings in the ship kit

SHIPS = ("swift", "albatross", "heron")
ASSETS = os.path.normpath(os.path.join(HERE, "..", "..", "crates", "game", "assets"))


def clear():
    """An empty scene."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    for c in list(bpy.data.collections):
        bpy.data.collections.remove(c)


def module(name):
    return importlib.import_module(name)


def build(name, bake=False):
    """(ship module, finished `common.Ship`) of the ship called `name`."""
    m = module(name)
    s = m.build()
    s.finish(bake)
    return m, s


def arguments():
    """The words after `--` on Blender's command line."""
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
