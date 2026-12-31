"""Cycles pictures with a sun, a weak fill and the sky of `tools/ship/render.py`."""
import math
import os

import bpy
import numpy as np
from mathutils import Matrix, Vector

import render  # tools/ship/render.py


def studio(size="1600x900", samples=48):
    """Render settings, sky and the two suns; returns them."""
    import argparse
    scene = bpy.context.scene
    render.setup(scene, argparse.Namespace(size=size, samples=samples))
    render.sky_world(scene)
    scene.render.use_persistent_data = False
    scene.render.threads_mode = "FIXED"
    scene.render.threads = max((os.cpu_count() or 4) // 3, 2)
    lights = []
    for name, energy, colour, angle in (("Sun", 4.2, (1.0, 0.96, 0.9), 0.5), ("Fill", 0.45, (0.6, 0.72, 1.0), 8.0)):
        data = bpy.data.lights.new(name, "SUN")
        data.energy, data.color, data.angle = energy, colour, math.radians(angle)
        o = bpy.data.objects.new(name, data)
        scene.collection.objects.link(o)
        lights.append(o)
    return lights


def aim(lights, sun_direction, view_direction, up=(0, 0, 1)):
    sun, fill = lights
    s, d, u = Vector(sun_direction).normalized(), Vector(view_direction).normalized(), Vector(up).normalized()
    sun.rotation_euler = s.to_track_quat("Z", "Y").to_euler()
    fill.rotation_euler = (-s * 0.6 + d * 0.5 - u * 0.5).normalized().to_track_quat("Z", "Y").to_euler()


def shoot(lights, points, direction, sun_direction, fov, path, margin=1.07, up=(0, 0, 1)):
    """Look from `direction` so that `points` (n x 3 array) fill the picture."""
    scene = bpy.context.scene
    d = Vector(direction).normalized()
    f = -d
    r = f.cross(Vector(up)).normalized()
    u = r.cross(f)
    R, U, F = (np.array(v) for v in (r, u, f))
    b, h = scene.render.resolution_x, scene.render.resolution_y
    tv = math.tan(math.radians(fov) / 2)
    th = tv * b / h
    centre = (points.min(axis=0) + points.max(axis=0)) / 2
    for _ in range(6):  # centre the picture on what is seen
        q = points - centre
        dist = max((np.abs(q @ R) / th - q @ F).max(), (np.abs(q @ U) / tv - q @ F).max()) * margin
        depth = dist + q @ F
        x, y = (q @ R) / depth / th, (q @ U) / depth / tv
        centre = centre + R * ((x.max() + x.min()) / 2 * th * dist) + U * ((y.max() + y.min()) / 2 * tv * dist)
    camera = scene.camera or bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    if scene.camera is None:
        scene.collection.objects.link(camera)
        scene.camera = camera
    camera.data.sensor_fit = "VERTICAL"
    camera.data.type = "PERSP"
    camera.data.angle_y = math.radians(fov)
    camera.data.clip_end = 20000
    camera.location = Vector(centre) + d * float(dist)
    camera.rotation_euler = Matrix((r, u, -f)).transposed().to_euler()
    aim(lights, sun_direction, d, u)
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    print("IMAGE", path, flush=True)


def around(target, radius):
    """Points that frame a ball, for close-ups."""
    return np.array([np.array(target) + np.array((x, y, z)) * radius * 0.6 for x in (-1, 1) for y in (-1, 1)
                     for z in (-1, 1)])
