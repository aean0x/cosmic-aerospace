"""Render PNG variants of the scalable Aero icon theme (in-process librsvg + cairo, parallel)."""
import ctypes, os, sys, time
from multiprocessing import Pool

SIZES = tuple(int(x) for x in os.environ.get("AERO_ICON_SIZES", "16,22,24,32,48").split(","))

class GError(ctypes.Structure):
    _fields_ = [("domain", ctypes.c_uint32), ("code", ctypes.c_int), ("message", ctypes.c_char_p)]

class Rect(ctypes.Structure):
    _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double), ("width", ctypes.c_double), ("height", ctypes.c_double)]

S = {}

def _lib(env, soname):
    return ctypes.CDLL(os.environ.get(env) or soname)

def init():
    rsvg = _lib("AERO_LIBRSVG", "librsvg-2.so.2")
    cairo = _lib("AERO_CAIRO", "libcairo.so.2")
    gio = _lib("AERO_GIO", "libgio-2.0.so.0")
    gobj = _lib("AERO_GOBJECT", "libgobject-2.0.so.0")
    gio.g_file_new_for_path.restype = ctypes.c_void_p
    gio.g_file_new_for_path.argtypes = [ctypes.c_char_p]
    rsvg.rsvg_handle_new_from_gfile_sync.restype = ctypes.c_void_p
    rsvg.rsvg_handle_new_from_gfile_sync.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_void_p, ctypes.POINTER(ctypes.POINTER(GError))]
    cairo.cairo_image_surface_create.restype = ctypes.c_void_p
    cairo.cairo_image_surface_create.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int]
    cairo.cairo_create.restype = ctypes.c_void_p
    cairo.cairo_create.argtypes = [ctypes.c_void_p]
    rsvg.rsvg_handle_render_document.restype = ctypes.c_int
    rsvg.rsvg_handle_render_document.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(Rect), ctypes.POINTER(ctypes.POINTER(GError))]
    cairo.cairo_surface_write_to_png.restype = ctypes.c_int
    cairo.cairo_surface_write_to_png.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
    cairo.cairo_destroy.argtypes = [ctypes.c_void_p]
    cairo.cairo_surface_destroy.argtypes = [ctypes.c_void_p]
    gobj.g_object_unref.argtypes = [ctypes.c_void_p]
    S.update(rsvg=rsvg, cairo=cairo, gio=gio, gobj=gobj)

def render(job):
    src, outs = job
    err = ctypes.POINTER(GError)()
    gf = S["gio"].g_file_new_for_path(os.path.realpath(src).encode())
    h = S["rsvg"].rsvg_handle_new_from_gfile_sync(gf, 0, None, ctypes.byref(err))
    S["gobj"].g_object_unref(gf)
    if not h:
        return src
    for s, dst in outs:
        surf = S["cairo"].cairo_image_surface_create(0, s, s)
        cr = S["cairo"].cairo_create(surf)
        S["rsvg"].rsvg_handle_render_document(h, cr, ctypes.byref(Rect(0, 0, s, s)), ctypes.byref(err))
        S["cairo"].cairo_surface_write_to_png(surf, dst.encode())
        S["cairo"].cairo_destroy(cr)
        S["cairo"].cairo_surface_destroy(surf)
    S["gobj"].g_object_unref(h)
    return None

def jobs(theme):
    scalable = os.path.join(theme, "scalable")
    out = []
    for cat in sorted(os.listdir(scalable)):
        cdir = os.path.join(scalable, cat)
        if not os.path.isdir(cdir):
            continue
        for s in SIZES:
            os.makedirs(os.path.join(theme, cat, str(s)), exist_ok=True)
        for n in sorted(os.listdir(cdir)):
            src = os.path.join(cdir, n)
            if not n.endswith(".svg") or not os.path.isfile(src):
                continue
            base = n[:-4]
            outs = []
            for s in SIZES:
                dst = os.path.join(theme, cat, str(s), base + ".png")
                if not os.path.lexists(dst):
                    outs.append((s, dst))
            if outs:
                out.append((src, outs))
    return out

if __name__ == "__main__":
    theme = sys.argv[1]
    workers = int(os.environ.get("NIX_BUILD_CORES") or os.cpu_count() or 1)
    t = time.time()
    js = jobs(theme)
    with Pool(max(1, workers), initializer=init) as pool:
        res = pool.map(render, js, chunksize=8)
    fails = [r for r in res if r]
    print(f"aero icon png variants: sources={len(js)} failed={len(fails)} workers={workers} {time.time() - t:.2f}s", flush=True)
    for f in fails[:10]:
        print("  failed:", f, file=sys.stderr)
